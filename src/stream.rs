//! Line protocol for small iterative requests. The editable draft and last
//! successful measurements are deliberately independent.
use crate::diagnostic::{Diagnostic, Result};
use crate::language::Cache;
use crate::{
    Cli, MAX_BYTES, build, decode,
    output::{self, Target},
    report::Snapshot,
};
use serde_json::{Value, json};
use std::io::{BufRead, Read, Write};

#[derive(Default)]
struct Session {
    draft: String,
    last_good: Option<Snapshot>,
    image: Option<Value>,
    cache: Option<Cache>,
}

impl Session {
    fn edit(&mut self, change: &str) -> Result<()> {
        let (old, new) = change
            .split_once("=>")
            .filter(|(old, _)| !old.is_empty())
            .ok_or_else(|| Diagnostic::syntax(1, "old=>new"))?;
        let i = self.draft.find(old).ok_or_else(|| {
            Diagnostic::new(
                "not_found",
                json!({}),
                "no literal match in the current draft",
            )
        })?;
        // rfind catches overlapping matches, e.g. aa within aaa.
        if self.draft.rfind(old) != Some(i) {
            return Err(Diagnostic::new(
                "ambiguous",
                json!({}),
                "edit must identify exactly one match",
            ));
        }
        if self.draft.len() - old.len() + new.len() > MAX_BYTES {
            return Err(Diagnostic::limit("bytes", MAX_BYTES));
        }
        self.draft.replace_range(i..i + old.len(), new);
        Ok(())
    }

    fn request(&mut self, line: String, cli: &Cli, target: Option<&Target<'_>>) -> Result<Value> {
        if let Some(key) = line.strip_prefix('?') {
            let last = self.last_good.as_ref().ok_or_else(|| {
                Diagnostic::new("no_result", json!({}), "no successful build yet")
            })?;
            if key == "cache" {
                return self.cache.as_ref().map(Cache::stats).ok_or_else(|| {
                    Diagnostic::new(
                        "metric",
                        json!({"need":"--cache-tris N"}),
                        "session cache is disabled",
                    )
                });
            }
            if key == "image" {
                if let Some(info) = &self.image {
                    return Ok(info.clone());
                }
            }
            return if key.is_empty() {
                Ok(output::with_image(last.full(), self.image.as_ref()))
            } else {
                last.select(key)
            };
        }
        if let Some(change) = line.strip_prefix('^') {
            self.edit(change)?;
        } else {
            self.draft = line;
        }
        let (
            crate::model::Build {
                scene,
                repairs,
                set,
            },
            next,
        ) = build(cli, &self.draft, self.cache.as_ref())?;
        let image = output::export(scene.as_ref(), target)?;
        let stats = Snapshot::of(scene.as_ref(), repairs, set, true);
        let answer = if cli.stats {
            let mut full = stats.full();
            if let Some(scene) = scene.as_ref().filter(|_| set.is_none()) {
                crate::hints::object(scene).add(&mut full);
            }
            output::with_image(full, image.as_ref())
        } else {
            json!(scene.as_ref().map_or(0, |s| s.size().triangles))
        };
        self.last_good = Some(stats);
        self.image = image;
        self.cache = next;
        Ok(answer)
    }
}

/// Flush every response. Even an oversized request consumes just one line
/// and a bounded buffer, leaving the next request at a known boundary.
pub fn run(cli: &Cli, mut input: impl BufRead, mut output: impl Write) -> Result<u8> {
    let target = output::prepare(cli)?;
    if cli
        .cache_tris
        .is_some_and(|n| !(1..=theo_geom::MAX_TRIANGLES).contains(&n))
    {
        return Err(Diagnostic::new(
            "cache",
            json!({"min":1,"max":theo_geom::MAX_TRIANGLES}),
            "invalid cache capacity",
        ));
    }
    let mut session = Session {
        cache: cli.cache_tris.map(Cache::new),
        ..Session::default()
    };
    let mut status = 0;
    loop {
        let mut bytes = vec![];
        let n = input
            .by_ref()
            .take(MAX_BYTES as u64 + 2)
            .read_until(b'\n', &mut bytes)?;
        if n == 0 {
            break;
        }
        if bytes.last() == Some(&b'\n') {
            bytes.pop();
            if bytes.last() == Some(&b'\r') {
                bytes.pop();
            }
        } else if n > MAX_BYTES {
            input.skip_until(b'\n')?;
        }
        let query = bytes.first() == Some(&b'?');
        let result = decode(bytes).and_then(|line| session.request(line, cli, target.as_ref()));
        let answer = match result {
            Ok(value) => {
                if !query {
                    status = 0;
                }
                value
            }
            Err(e) => {
                status = e.status;
                e.render(cli.stats)
            }
        };
        writeln!(output, "{answer}")?;
        output.flush()?;
    }
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn lines(data: &[u8]) -> (u8, Vec<Value>) {
        let mut output = vec![];
        let cli = Cli::try_parse_from(["theo", "-i"]).unwrap();
        let code = run(&cli, data, &mut output).unwrap();
        (
            code,
            String::from_utf8(output)
                .unwrap()
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect(),
        )
    }

    #[test]
    fn shorter_edits_and_recovery_with_crlf_and_unterminated_input() {
        let (status, r) = lines(b"?\r\nb2\r\n^b2=>b0\n?\n^0=>3\n?\n^b3=>c");
        assert_eq!(status, 0);
        assert_eq!(r.len(), 7);
        assert_eq!(r[0]["err"], "no_result");
        assert_eq!(r[1], 12);
        assert_eq!(r[2]["err"], "param");
        assert_eq!(r[3]["parts"][0]["volume"], 8.);
        assert_eq!(r[4], 12);
        assert_eq!(r[5]["parts"][0]["volume"], 27.);
        assert_eq!(r[6], 128);
    }

    #[test]
    fn invalid_edits_do_not_change_the_draft() {
        let (code, r) = lines(b"b111\n^11=>2\n^xyz=>z\n^=>5\n^111=>2\n^2=>0\n?");
        assert_eq!(r[1]["err"], "ambiguous");
        assert_eq!(r[2]["err"], "not_found");
        assert_eq!(r[3]["err"], "syntax");
        assert_eq!(r[4], 12);
        assert_eq!(r[5]["err"], "param");
        assert_eq!(r[6]["parts"][0]["volume"], 8.);
        assert_eq!(code, 2);
    }

    #[test]
    fn oversized_lines_and_bad_encoding_recover() {
        let mut data = vec![b'a'; MAX_BYTES + 400];
        data.extend(b"\n\xff\nb\n");
        let (status, r) = lines(&data);
        assert_eq!(status, 0);
        assert_eq!(r.len(), 3);
        assert_eq!(r[0]["err"], "limit");
        assert_eq!(r[1]["err"], "utf8");
        assert_eq!(r[2], 12);
    }
}
