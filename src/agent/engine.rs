//! The only place that can advance the accepted state. A journal contains
//! observations, not trusted model state. Verify it by replay before writing.
use super::{
    edit,
    job::{Budget, Job, MAX_KNOBS},
    measurement::{self, Candidate, Reading},
    search::{self, Decision, History, Point, Proposal},
};
use crate::diagnostic::{Diagnostic, Result};
use crate::language::Cache;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const CACHE_TRIS: usize = 250_000;
const ERROR_BYTES: usize = 320;
const ENVELOPE: usize = 80;
fn events<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Vec<String>, D::Error> {
    super::job::bounded::<_, _, { super::job::MAX_STEPS }>(d)
}
fn stored_budget<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Budget, D::Error> {
    crate::document::value::Object::<Budget>::deserialize(d).map(|o| o.0)
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Journal {
    pub v: u32,
    pub theo: String,
    pub job: String,
    #[serde(deserialize_with = "stored_budget")]
    pub budget: Budget,
    pub initial: String,
    #[serde(deserialize_with = "events")]
    pub events: Vec<String>,
}

fn mismatch(reason: &str) -> Diagnostic {
    Diagnostic::new("resume", json!({}), reason)
}

#[derive(Default, Serialize)]
struct Usage {
    trials: usize,
    changes: usize,
    kept: usize,
    token_bound: usize,
}

pub struct Run {
    pub best: Candidate,
    pub history: History,
    journal: Journal,
    used: Usage,
    stop: &'static str,
    needed: Option<usize>,
    elapsed: Duration,
    measured: Vec<Duration>,
    replayed: usize,
}

fn request(n: usize, parent: usize, base: &Point, q: &Proposal, job: &Job) -> Value {
    json!({"n":n,"parent":parent,"method":q.kind,"set":edit::values(&job.knobs,&q.p,Some(&base.p))})
}

/// Reserve the full worst-case reply *before* evaluating. No accepted or
/// discarded observation can overdraw the budget. A finite JSON f64 has at
/// most 24 bytes here. 40 per observation also covers indices, punctuation
/// and a list of blocked goals. The final newline is included.
fn quote(action: &Value, count: usize) -> usize {
    action.to_string().len() + ENVELOPE + ERROR_BYTES.max(count * 40)
}
fn response(mut event: Value, d: &Decision, old: &Reading, new: &Reading) -> String {
    event["result"] = json!(d.reason);
    if !d.blocked.is_empty() {
        event["blocked"] = json!(d.blocked);
    }
    if let Some(error) = &new.fault {
        event["error"] = if error.to_string().len() <= ERROR_BYTES {
            error.clone()
        } else {
            let mut short = json!({"err":error["err"],"short":true});
            for key in ["at", "end", "line", "col", "part", "node", "goal", "face"] {
                if error[key].is_number() {
                    short[key] = error[key].clone();
                }
            }
            if short.to_string().len() <= ERROR_BYTES {
                short
            } else {
                json!({"err":"invalid","short":true})
            }
        };
    } else {
        event["delta"] = Value::Array(
            new.values
                .iter()
                .enumerate()
                .filter(|&(i, v)| old.values.get(i) != Some(v))
                .map(|(i, x)| json!([i, x]))
                .collect(),
        );
    }
    event.to_string()
}
fn timeout(run: &Run, start: Instant, budget: Budget) -> bool {
    run.used.changes < budget.changes && start.elapsed() >= Duration::from_millis(budget.ms)
}

impl Run {
    pub fn solved(&self) -> bool {
        self.stop == "solved"
    }
    pub fn text(&self, job: &Job) -> Option<String> {
        self.best
            .reading
            .valid()
            .then(|| edit::apply(&job.source, &job.knobs, &self.history.base().p))
    }
    pub fn summary(&self, job: &Job, trace: bool, times: bool) -> Value {
        let best = self.history.base();
        let initial = &self.history.points[0];
        let mut answer = json!({
            "v":1,"ok":self.solved(),"valid":best.reading.valid(),"stop":self.stop,
            "best":self.history.best,"used":self.used,
            "values":edit::values(&job.knobs,&best.p,None),
            "open":best.reading.open(job),
        });
        if let Some(e) = &best.reading.fault {
            answer["error"] = e.clone();
            answer["suspects"] = json!(
                best.reading
                    .suspects
                    .iter()
                    .map(|&j| &job.knobs[j].name)
                    .collect::<Vec<_>>()
            );
            answer["repair_order"] = json!(
                self.history
                    .active(job)
                    .iter()
                    .map(|&j| &job.knobs[j].name)
                    .collect::<Vec<_>>()
            );
        } else {
            answer["got"] = json!(best.reading.values);
        }
        if let Some(n) = self.needed {
            answer["required_bound"] = json!(n);
        }
        if trace {
            answer["initial"] = initial.reading.summary();
            answer["edit"] = edit::locations(&job.knobs);
            answer["trace"] = Value::Array(
                self.journal
                    .events
                    .iter()
                    .map(|s| serde_json::from_str(s).expect("only own compact receipts"))
                    .collect(),
            );
            answer["budget"] = json!(job.budget);
            answer["meter"] = json!("utf8-bytes");
        }
        if times {
            answer["runtime"] = json!({"ms":self.elapsed.as_secs_f64()*1000.,"replayed":self.replayed,
                "cache":self.best.cache.stats()});
            if trace {
                answer["runtime"]["measured_ms"] = json!(
                    self.measured
                        .iter()
                        .map(|t| t.as_secs_f64() * 1000.)
                        .collect::<Vec<_>>()
                );
            }
        }
        answer
    }

    pub fn solve(
        job: &Job,
        resume: Option<Journal>,
        steps: Option<usize>,
        mut save: impl FnMut(&Journal) -> Result<()>,
    ) -> Result<Self> {
        let start = Instant::now();
        let b = job.budget;
        let original = resume.as_ref().map_or(b, |log| log.budget);
        if let Some(log) = &resume {
            if log.v != 1 || log.theo != VERSION || log.job != job.identity {
                return Err(mismatch("engine or materialized job differs"));
            }
            if !b.includes(&original) || original.stall == 0 || log.events.len() > original.changes
            {
                return Err(mismatch("inconsistent or reduced budget"));
            }
        }
        let p = job.knobs.iter().map(|k| k.start).collect::<Vec<_>>();
        let best = measurement::evaluate(job, &p, &Cache::new(CACHE_TRIS));
        let measured = vec![start.elapsed()];
        let initial = best.reading.summary().to_string();
        let history = History::new(Point {
            p,
            reading: best.reading.clone(),
        });
        let journal = Journal {
            v: 1,
            theo: VERSION.to_owned(),
            job: job.identity.clone(),
            budget: b,
            initial,
            events: vec![],
        };
        let prefix = match resume {
            Some(old) => {
                if old.initial != journal.initial {
                    return Err(mismatch("initial measurement differs"));
                }
                old.events
            }
            None => {
                save(&journal)?;
                vec![]
            }
        };
        let mut run = Self {
            best,
            history,
            journal,
            used: Usage::default(),
            stop: "",
            needed: None,
            elapsed: Duration::ZERO,
            measured,
            replayed: prefix.len(),
        };
        run.stop = loop {
            let n = run.used.trials;
            let replaying = n < prefix.len();
            if run.best.reading.solved(job) {
                break "solved";
            }
            if !replaying && steps.is_some_and(|s| n - prefix.len() >= s) {
                break "paused";
            }
            if run.used.changes >= b.changes {
                break "changes";
            }
            if timeout(&run, start, b) {
                break "time";
            }
            if run.used.token_bound >= b.tokens {
                break "tokens";
            }
            if run.history.stalled() >= b.stall {
                break "stalled";
            }
            let axes = run.history.active(job);
            if axes.is_empty() {
                break "locked";
            }
            // Proposal order is independent of budget extensions. An atomic
            // two-field change can never be split to fit one remaining edit.
            let Some(proposal) = search::next(job, &run.history, axes, MAX_KNOBS) else {
                break "exhausted";
            };
            if proposal.cost > b.changes - run.used.changes {
                break "changes";
            }
            let ask = request(n + 1, run.history.best, run.history.base(), &proposal, job);
            let reserve = quote(&ask, job.goals.len());
            if replaying
                && (original.ms == 0
                    || original.changes < run.used.changes + proposal.cost
                    || original.tokens < run.used.token_bound + reserve
                    || run.history.stalled() >= original.stall)
            {
                return Err(
                    mismatch("trial inconsistent with stored budget").detail("trial", n + 1)
                );
            }
            if reserve > b.tokens - run.used.token_bound {
                run.needed = Some(run.used.token_bound + reserve);
                break "tokens";
            }
            if timeout(&run, start, b) {
                break "time";
            }
            let trial = measurement::evaluate(job, &proposal.p, &run.best.cache);
            let verdict = Decision::compare(job, &run.best.reading, &trial.reading);
            run.measured.push(start.elapsed());
            let row = response(ask, &verdict, &run.best.reading, &trial.reading);
            if row.len() + 1 > reserve {
                return Err(Diagnostic::new(
                    "protocol",
                    json!({}),
                    "internal reservation exceeded",
                ));
            }
            if replaying && prefix[n] != row {
                return Err(mismatch("cannot reproduce saved trial").detail("trial", n + 1));
            }
            run.used.trials += 1;
            run.used.changes += proposal.cost;
            run.used.token_bound += row.len() + 1;
            run.history.record(
                Point {
                    p: proposal.p,
                    reading: trial.reading.clone(),
                },
                verdict.keep,
            );
            if verdict.keep {
                run.best = trial;
                run.used.kept += 1;
            }
            run.journal.events.push(row);
            if !replaying {
                save(&run.journal)?;
            }
        };
        if run.used.trials < prefix.len() {
            return Err(
                mismatch("could not replay the complete checkpoint").detail("stop", run.stop)
            );
        }
        run.elapsed = start.elapsed();
        Ok(run)
    }
}
