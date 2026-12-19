//! Declarative contract. No job string is ever interpreted as a path or a command.
use super::{
    edit::{self, Knob, Rules},
    measurement::Metric,
};
use crate::diagnostic::{Diagnostic, Result};
use crate::document::{
    provided,
    value::{Object, Real},
};
use crate::language::Influence;
use serde::{
    Deserialize, Serialize,
    de::{MapAccess, SeqAccess, Visitor},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use theo_io::valid_id;
use theo_render::CameraSpec;

pub const MAX_BYTES: usize = 768 * 1024;
pub const MAX_STEPS: usize = 512;
pub const MAX_KNOBS: usize = 16;
pub const MAX_GOALS: usize = 32;
pub const MAX_VIEWS: usize = 7;
pub const MAX_TOKENS: usize = 2_000_000;
pub const MAX_MS: u64 = 3_600_000;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Budget {
    pub changes: usize,
    pub tokens: usize,
    pub ms: u64,
    pub stall: usize,
}
impl Default for Budget {
    fn default() -> Self {
        Self {
            changes: 48,
            tokens: 16384,
            ms: 30000,
            stall: 16,
        }
    }
}
impl Budget {
    pub fn includes(&self, old: &Self) -> bool {
        self.changes >= old.changes
            && self.tokens >= old.tokens
            && self.ms >= old.ms
            && self.stall >= old.stall
    }
    fn check(&self) -> Result<()> {
        if self.changes > MAX_STEPS
            || self.tokens > MAX_TOKENS
            || self.ms > MAX_MS
            || !(1..=MAX_STEPS).contains(&self.stall)
        {
            return Err(bad("budget", "budget outside supported limits").detail(
                "max",
                json!({"changes":MAX_STEPS,"tokens":MAX_TOKENS,"ms":MAX_MS,"stall":MAX_STEPS}),
            ));
        }
        Ok(())
    }
}

fn default_target() -> [Real; 3] {
    [Real(0.); 3]
}
fn default_size() -> [u32; 2] {
    [128; 2]
}
#[derive(Deserialize, Serialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct View {
    pub height: Real,
    #[serde(default = "default_target")]
    pub target: [Real; 3],
    #[serde(default = "default_size")]
    pub size: [u32; 2],
}

#[derive(Deserialize, Serialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct GoalSpec {
    pub metric: String,
    #[serde(
        default,
        deserialize_with = "provided",
        skip_serializing_if = "Option::is_none"
    )]
    pub part: Option<String>,
    #[serde(
        default,
        deserialize_with = "provided",
        skip_serializing_if = "Option::is_none"
    )]
    pub other: Option<String>,
    #[serde(
        default,
        deserialize_with = "provided",
        skip_serializing_if = "Option::is_none"
    )]
    pub view: Option<String>,
    #[serde(
        default,
        deserialize_with = "provided",
        skip_serializing_if = "Option::is_none"
    )]
    pub rect: Option<[u32; 4]>,
    #[serde(
        default,
        deserialize_with = "provided",
        skip_serializing_if = "Option::is_none"
    )]
    pub target: Option<Real>,
    #[serde(
        default,
        deserialize_with = "provided",
        skip_serializing_if = "Option::is_none"
    )]
    pub tol: Option<Real>,
    #[serde(
        default,
        deserialize_with = "provided",
        skip_serializing_if = "Option::is_none"
    )]
    pub min: Option<Real>,
    #[serde(
        default,
        deserialize_with = "provided",
        skip_serializing_if = "Option::is_none"
    )]
    pub max: Option<Real>,
    #[serde(
        default,
        deserialize_with = "via",
        skip_serializing_if = "Option::is_none"
    )]
    pub via: Option<Vec<String>>,
}

#[derive(Debug)]
pub struct Goal {
    pub spec: GoalSpec,
    pub metric: Metric,
    pub via: Vec<usize>,
    lo: f64,
    hi: f64,
}

impl Goal {
    /// Signed distance to the allowed interval. Zero alone means satisfied.
    pub fn residual(&self, value: f64) -> f64 {
        value.clamp(self.lo, self.hi) - value
    }
    pub fn aim(&self, value: f64) -> f64 {
        self.spec
            .target
            .map_or_else(|| value.clamp(self.lo, self.hi), |r| r.0)
    }
    pub fn description(&self, i: usize, actual: Option<f64>, knobs: &[Knob]) -> Value {
        let mut v = json!(self.spec);
        v["goal"] = json!(i);
        v["via"] = json!(self.via.iter().map(|&j| &knobs[j].name).collect::<Vec<_>>());
        if let Some(y) = actual {
            v["got"] = json!(y);
            v["delta"] = json!(self.residual(y));
        }
        v
    }

    fn from(
        g: GoalSpec,
        knobs: &[Knob],
        views: &BTreeMap<String, View>,
        flow: &Influence,
    ) -> Result<Self> {
        let fail = |why: &str| bad("goals", why);
        let metric =
            Metric::parse(&g.metric).ok_or_else(|| fail("unknown metric, see theo spec goals"))?;
        let (lo, hi) = match (g.target, g.tol, g.min, g.max) {
            (Some(Real(x)), tol, None, None) => {
                let t = tol.unwrap_or_default().0;
                if t < 0. || !((x - t).is_finite() && (x + t).is_finite()) {
                    return Err(fail("invalid tolerance"));
                }
                (x - t, x + t)
            }
            (None, None, min, max) if min.is_some() || max.is_some() => (
                min.map_or(f64::NEG_INFINITY, |r| r.0),
                max.map_or(f64::INFINITY, |r| r.0),
            ),
            _ => return Err(fail("use target with optional tol, or min and/or max")),
        };
        if lo > hi || [lo, hi].iter().any(|n| n.is_finite() && n.abs() > 1e100) {
            return Err(fail("invalid goal interval"));
        }
        if g.part.iter().chain(&g.other).any(|s| !valid_id(s)) {
            return Err(fail("invalid part name"));
        }
        if metric.pair() != g.other.is_some()
            || (metric.pair() && (g.part.is_none() || g.part == g.other))
        {
            return Err(fail("gap and offset require two distinct parts"));
        }
        if metric.whole() && g.part.is_some() {
            return Err(fail("scene metric does not allow part"));
        }
        if metric.image() != g.view.is_some() {
            return Err(fail("only image metrics require a view"));
        }
        if let Some(name) = g.view.as_ref() {
            let view = views.get(name).ok_or_else(|| fail("unknown view"))?;
            if let Some([x, y, w, h]) = g.rect {
                if !metric.region()
                    || w == 0
                    || h == 0
                    || x.saturating_add(w) > view.size[0]
                    || y.saturating_add(h) > view.size[1]
                {
                    return Err(fail(
                        "expected a nonempty in-frame rectangle for pixels or coverage",
                    ));
                }
            }
        } else if g.rect.is_some() {
            return Err(fail("a rectangle needs a view"));
        }
        let mut via = vec![];
        if let Some(names) = &g.via {
            if names.len() > MAX_KNOBS {
                return Err(fail("too many via entries"));
            }
            for name in names {
                let i = knobs.iter().position(|k| k.name == *name).ok_or_else(|| {
                    fail("via contains a binding outside edit").detail("name", name.as_str())
                })?;
                if via.contains(&i) {
                    return Err(fail("repeated entry in via"));
                }
                via.push(i);
            }
        } else {
            let part = if metric.image() {
                None
            } else {
                g.part.as_deref()
            };
            via.extend((0..knobs.len()).filter(|&j| {
                flow.affects(part, j)
                    || g.other.as_deref().is_some_and(|p| flow.affects(Some(p), j))
            }));
        }
        Ok(Self {
            spec: g,
            metric,
            via,
            lo,
            hi,
        })
    }
}

fn unique<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>, const N: usize>(
    d: D,
) -> std::result::Result<BTreeMap<String, T>, D::Error> {
    struct Fields<T, const N: usize>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>, const N: usize> Visitor<'de> for Fields<T, N> {
        type Value = BTreeMap<String, T>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "at most {N} unique names")
        }
        fn visit_map<A: MapAccess<'de>>(
            self,
            mut map: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            let mut out = BTreeMap::new();
            while let Some(k) = map.next_key::<String>()? {
                if !(1..=64).contains(&k.len()) || out.len() >= N || out.contains_key(&k) {
                    return Err(serde::de::Error::custom(
                        "name missing, too long, duplicate or beyond limit",
                    ));
                }
                out.insert(k, map.next_value()?);
            }
            Ok(out)
        }
    }
    d.deserialize_map(Fields::<T, N>(std::marker::PhantomData))
}
/// Bound the collection while decoding. A byte limit alone still allows
/// millions of tiny strings to be allocated in a malformed journal.
pub(super) fn bounded<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>, const N: usize>(
    d: D,
) -> std::result::Result<Vec<T>, D::Error> {
    struct List<T, const N: usize>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>, const N: usize> Visitor<'de> for List<T, N> {
        type Value = Vec<T>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "at most {N} items")
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> std::result::Result<Vec<T>, A::Error> {
            let mut out = vec![];
            while let Some(value) = seq.next_element()? {
                if out.len() == N {
                    return Err(serde::de::Error::invalid_length(N + 1, &self));
                }
                out.push(value);
            }
            Ok(out)
        }
    }
    d.deserialize_seq(List::<T, N>(std::marker::PhantomData))
}
fn via<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<Vec<String>>, D::Error> {
    bounded::<_, _, MAX_KNOBS>(d).map(Some)
}
fn goals<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Vec<Object<GoalSpec>>, D::Error> {
    bounded::<_, _, MAX_GOALS>(d)
}
fn edits<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Rules, D::Error> {
    unique::<_, _, MAX_KNOBS>(d)
}
fn named_views<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<BTreeMap<String, View>, D::Error> {
    Ok(unique::<_, Object<View>, MAX_VIEWS>(d)?
        .into_iter()
        .map(|(k, v)| (k, v.0))
        .collect())
}
fn triangle_limit() -> usize {
    theo_geom::MAX_TRIANGLES
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Request {
    v: u32,
    #[serde(default, deserialize_with = "provided")]
    model: Option<String>,
    #[serde(default, deserialize_with = "edits")]
    edit: Rules,
    #[serde(deserialize_with = "goals")]
    goals: Vec<Object<GoalSpec>>,
    #[serde(default, deserialize_with = "named_views")]
    views: BTreeMap<String, View>,
    #[serde(default)]
    budget: Object<Budget>,
    #[serde(default = "triangle_limit")]
    max_tris: usize,
}

#[derive(Debug)]
pub struct Job {
    pub source: String,
    pub flow: Influence,
    pub knobs: Vec<Knob>,
    pub goals: Vec<Goal>,
    pub views: BTreeMap<String, View>,
    pub budget: Budget,
    pub max_tris: usize,
    pub identity: String,
}

pub fn bad(path: &str, why: &str) -> Diagnostic {
    Diagnostic::new("job", json!({"path":path}), why)
}
pub fn decode<'a, T: Deserialize<'a>>(text: &'a str, code: &str) -> Result<T> {
    let syntax = |path: String, e: &serde_json::Error| {
        Diagnostic::new(
            code,
            json!({"path":path,"line":e.line(),"col":e.column()}),
            e.to_string().chars().take(240).collect::<String>(),
        )
    };
    let mut d = serde_json::Deserializer::from_str(text);
    let parsed = serde_path_to_error::deserialize(&mut d)
        .map_err(|e| syntax(e.path().to_string(), e.inner()))?;
    d.end().map_err(|e| syntax(".".into(), &e))?;
    Ok(parsed)
}

impl Job {
    pub fn parse(text: &str, external: Option<String>) -> Result<Self> {
        if text.len() > MAX_BYTES {
            return Err(Diagnostic::limit("job bytes", MAX_BYTES));
        }
        let Object(mut job): Object<Request> = decode(text, "job")?;
        if job.v != 1 {
            return Err(bad("v", "expected agent protocol version 1"));
        }
        if job.model.is_some() == external.is_some() {
            return Err(bad("model", "use either the model string or -f FILE"));
        }
        if let Some(s) = external {
            job.model = Some(s);
        }
        let model = job.model.as_ref().unwrap();
        if model.len() > 512 * 1024 {
            return Err(Diagnostic::limit("model bytes", 512 * 1024));
        }
        if !(1..=MAX_GOALS).contains(&job.goals.len()) {
            return Err(bad("goals", "expected 1..32 goals"));
        }
        if !(1..=theo_geom::MAX_TRIANGLES).contains(&job.max_tris) {
            return Err(bad("max_tris", "expected 1..1000000"));
        }
        job.budget.0.check()?;
        let used = job
            .goals
            .iter()
            .filter_map(|g| g.0.view.as_ref())
            .collect::<BTreeSet<_>>();
        for (name, v) in &job.views {
            if CameraSpec::view(name).is_err() || !used.contains(name) {
                return Err(bad("views", "expected a canonical view used by a goal")
                    .detail("view", name.as_str()));
            }
            if v.height.0 <= 0. || v.size.iter().any(|n| !(1..=512).contains(n)) {
                return Err(bad(
                    "views",
                    "expected positive height in metres and dimensions 1..512",
                )
                .detail("view", name.as_str()));
            }
        }
        let knobs = edit::parse(model, &job.edit)?;
        let flow = Influence::parse(model, knobs.iter().map(|k| k.name.as_str()))?;
        let mut canonical = json!(job);
        canonical.as_object_mut().unwrap().remove("budget");
        let identity = canonical.to_string();
        let goals = job
            .goals
            .into_iter()
            .enumerate()
            .map(|(i, g)| {
                Goal::from(g.0, &knobs, &job.views, &flow).map_err(|e| e.detail("goal", i))
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            source: job.model.unwrap(),
            flow,
            knobs,
            goals,
            views: job.views,
            budget: job.budget.0,
            max_tris: job.max_tris,
            identity,
        })
    }
}
