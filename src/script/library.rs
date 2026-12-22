//! Load only explicitly supplied, local data files. A .ths chooses names,
//! never filenames. Interactive sessions keep one immutable snapshot.
mod command;
mod entry;
pub(crate) use command::{Args, run};
pub(super) use entry::{parameter, substitute};

use super::{
    catalog::{Source, head},
    compile::Templates,
    error,
    words::*,
};
use crate::{Diagnostic, Result};
use entry::Entry;
use serde_json::{Value, json};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const HEADER: &str = "theolib 1";
const MAX_ENTRIES: usize = 1024;
const MAX_LIBRARIES: usize = 32;

#[derive(Default, Clone)]
pub(super) struct Library {
    entries: BTreeMap<String, Entry>,
}

fn at(mut e: Diagnostic, line: usize) -> Diagnostic {
    if e.field("line").is_null() {
        e = e.detail("line", line)
    }
    e
}
impl Library {
    fn insert(&mut self, name: String, entry: Entry, allow_same: bool) -> Result<()> {
        if let Some(old) = self.entries.get(&name) {
            if allow_same && *old == entry {
                return Ok(());
            }
            return Err(error(format!(
                "conflicting model {name}, use a namespace like kit=FILE.thlib"
            ))
            .detail("model", name));
        }
        if self.entries.len() >= MAX_ENTRIES {
            return Err(Diagnostic::limit("library_models", MAX_ENTRIES));
        }
        self.entries.insert(name, entry);
        Ok(())
    }
    /// The same reader collects definitions from an already validated area.
    /// In exchange files there are no placements, includes, arbitrary scripts,
    /// scene commands, relative resources or paths.
    fn parse(text: &str, capture: Option<&Templates>) -> Result<Self> {
        let mut world_seed = 1;
        let mut unit = Unit::default();
        let mut found_header = capture.is_some();
        let mut library = Library::default();
        let mut active: Option<(String, Entry, usize)> = None;
        let mut last_line = 1;
        for (index, raw) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            last_line = index + 1;
            let (cmd, tail) = head(line);
            if raw.len() > 131072 {
                return Err(Diagnostic::limit("line_bytes", 131072).detail("line", last_line));
            }
            if !found_header {
                if line != HEADER {
                    return Err(error("expected theolib 1").detail("line", last_line));
                }
                found_header = true;
                continue;
            }
            if let Some((_, entry, _)) = &mut active {
                if cmd != "end" {
                    entry.line(line).map_err(|e| at(e, last_line))?;
                    continue;
                }
                if !tail.is_empty() {
                    return Err(error("unexpected text after end").detail("line", last_line));
                }
                let (name, mut entry, start) = active.take().unwrap();
                entry.complete().map_err(|e| at(e, start))?;
                if let Some(templates) = capture {
                    entry.capture_palette(templates.palette(&name, entry.variants()?));
                }
                library
                    .insert(name, entry, false)
                    .map_err(|e| at(e, start))?;
            } else if matches!(cmd, "model" | "asset") {
                let (name, entry) =
                    Entry::from_header(cmd, tail, world_seed, unit, capture.is_some())
                        .map_err(|e| at(e, last_line))?;
                if entry.asset() {
                    library
                        .insert(name, entry, false)
                        .map_err(|e| at(e, last_line))?;
                } else {
                    active = Some((name, entry, last_line))
                }
            } else if capture.is_some() {
                if cmd == "unit" {
                    unit = Unit::parse(tail)?;
                }
                if cmd == "world" {
                    let mut w = Words::parse(tail, unit)?;
                    world_seed = w
                        .pop("seed")
                        .unwrap_or("1")
                        .parse()
                        .map_err(|_| error("invalid world seed"))?;
                }
            } else {
                return Err(
                    error("only model and asset definitions belong in a library")
                        .detail("line", last_line),
                );
            }
        }
        if let Some((name, _, start)) = active {
            return Err(error("missing end in library")
                .detail("line", start)
                .detail("model", name));
        }
        if library.entries.is_empty() {
            return Err(error("expected at least one model or asset").detail("line", last_line));
        }
        Ok(library)
    }

    pub(super) fn load(specs: &[String]) -> Result<Self> {
        Self::default().mount(specs, 0, 0)
    }
    fn file(path: &Path, n: usize) -> Result<(Self, usize)> {
        if !path.is_file() {
            return Err(error("expected a local library file").detail("library", n));
        }
        let data = crate::read_limited(std::fs::File::open(path)?)?;
        Ok((
            Self::parse(&data, None).map_err(|e| e.detail("library", n))?,
            data.len(),
        ))
    }
    fn mount(mut self, specs: &[String], previous: usize, mut total: usize) -> Result<Self> {
        if specs.len() + previous > MAX_LIBRARIES {
            return Err(Diagnostic::limit("libraries", MAX_LIBRARIES));
        }
        for (i, spec) in specs.iter().enumerate() {
            let n = i + previous;
            let (alias, path) = match spec.split_once('=') {
                Some((a, p)) if ident(a).is_ok() => (format!("{a}:"), p),
                _ => (String::new(), spec.as_str()),
            };
            let (lib, bytes) = Self::file(Path::new(path), n + 1)?;
            total += bytes;
            if total > crate::MAX_BYTES {
                return Err(Diagnostic::limit("library_bytes", crate::MAX_BYTES));
            }
            for (name, entry) in lib.entries {
                self.insert(format!("{alias}{name}"), entry, true)
                    .map_err(|e| e.detail("library", n + 1))?;
            }
        }
        Ok(self)
    }

    pub(super) fn expand<'a>(&self, source: Source<'a>) -> Result<Source<'a>> {
        let text = source.text.trim_start_matches('\u{feff}');
        if !text.lines().any(|s| head(s).0 == "use") {
            return Ok(source);
        }
        let mut out = String::new();
        let mut origins = vec![];
        let mut inside = false;
        let mut unit = Unit::default();
        for (i, s) in text.lines().enumerate() {
            let n = source.line(i);
            let start = out.len();
            let (cmd, tail) = head(s);
            match cmd {
                "use" => {
                    if inside {
                        return Err(error("use belongs outside model blocks").detail("line", n));
                    }
                    if s.len() > 131072 {
                        return Err(Diagnostic::limit("line_bytes", 131072).detail("line", n));
                    }
                    let (key, args) = head(tail);
                    let entry = self.entries.get(key).ok_or_else(|| {
                        error(format!(
                            "unknown library model {:.97}, supply --library FILE.thlib",
                            key
                        ))
                        .detail("line", n)
                    })?;
                    let name = key.rsplit(':').next().unwrap();
                    entry
                        .instantiate(name, args, unit, &mut out)
                        .map_err(|e| at(e, n).detail("entry", key))?;
                }
                _ => {
                    if cmd == "model" {
                        inside = true
                    }
                    if cmd == "end" {
                        inside = false
                    }
                    if cmd == "unit" && !inside {
                        unit = Unit::parse(tail).map_err(|e| at(e, n))?;
                    }
                    out.push_str(s);
                    out.push('\n');
                }
            }
            if out.len() > crate::MAX_BYTES {
                return Err(
                    Diagnostic::limit("expanded_script_bytes", crate::MAX_BYTES).detail("line", n)
                );
            }
            origins.extend(std::iter::repeat_n(n as u32, out[start..].lines().count()));
        }
        Ok(Source {
            text: Cow::Owned(out),
            origins,
            linked: true,
            quality: source.quality,
        })
    }

    fn select(&mut self, only: &[String]) -> Result<()> {
        if only.is_empty() {
            return Ok(());
        }
        let mut wanted = BTreeSet::new();
        for name in only {
            if !self.entries.contains_key(name) {
                return Err(error(format!("no such model {:.97}", name)));
            }
            wanted.insert(name.as_str());
        }
        self.entries
            .retain(|name, _| wanted.contains(name.as_str()));
        Ok(())
    }
}

pub(super) fn probe() -> Result<()> {
    let lib = Library::parse(
        "theolib 1\nmodel Test\nparam radius .25\norb Gold 0,0,0 $radius,.3,.2\nend",
        None,
    )?;
    let source = lib.expand(super::catalog::expand(
        "world Probe\nuse Test p.radius=.4 at=0,0,0",
    )?)?;
    let _ = super::compile::compile(&source, false, None, false)?;
    Ok(())
}
