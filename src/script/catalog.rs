//! Area shorthand lowers to ordinary TheoScript, before the existing checked
//! compiler. No imports, script-side paths, network or platform detection.
mod pieces;
mod places;

use super::{Diagnostic, Result, error, words::*};
use std::borrow::Cow;
use std::collections::BTreeSet;

pub(super) struct Source<'a> {
    pub text: Cow<'a, str>,
    origins: Vec<u32>,
    pub quality: &'static str,
}

impl Source<'_> {
    pub fn line(&self, index: usize) -> usize {
        self.origins.get(index).map_or(index + 1, |n| *n as usize)
    }
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Quality {
    Blockout,
    Standard,
    #[default]
    Hero,
}
impl Quality {
    fn pick<T>(self, a: T, b: T, c: T) -> T {
        match self {
            Self::Blockout => a,
            Self::Standard => b,
            Self::Hero => c,
        }
    }
    fn name(self) -> &'static str {
        self.pick("blockout", "standard", "hero")
    }
    fn parse(name: &str) -> Result<Self> {
        match name {
            "hero" => Ok(Self::Hero),
            "standard" => Ok(Self::Standard),
            "blockout" => Ok(Self::Blockout),
            _ => Err(error("use quality hero, standard or blockout")),
        }
    }
}

#[derive(Default)]
struct Area {
    text: String,
    origins: Vec<u32>,
    line: usize,
    quality: Quality,
    made: BTreeSet<String>,
    palette: bool,
    overrides: BTreeSet<String>,
    camera: bool,
    season: String,
}

fn head(raw: &str) -> (&str, &str) {
    let line = raw.split('#').next().unwrap_or("").trim();
    line.split_once(char::is_whitespace)
        .map_or((line, ""), |(c, t)| (c, t.trim()))
}

fn shorthand(c: &str) -> bool {
    matches!(
        c,
        "quality"
            | "prefab"
            | "biome"
            | "landmark"
            | "settlement"
            | "river"
            | "decorate"
            | "lighting"
    )
}

impl Area {
    fn emit(&mut self, text: &str) -> Result<()> {
        if self.text.len() + text.len() + 1 > crate::MAX_BYTES {
            return Err(Diagnostic::limit("expanded_script_bytes", crate::MAX_BYTES));
        }
        let text = text.trim_end();
        if !text.is_empty() {
            self.origins
                .extend(std::iter::repeat_n(self.line as u32, text.lines().count()));
            self.text.push_str(text);
            self.text.push('\n');
        }
        Ok(())
    }

    fn line(&mut self, raw: &str) -> Result<()> {
        let (cmd, tail) = head(raw);
        if cmd.is_empty() {
            return Ok(());
        }
        if raw.len() > 131072 {
            return Err(Diagnostic::limit("line_bytes", 131072));
        }
        if self.text.is_empty() && cmd != "world" {
            return Err(error("the first instruction must be world NAME"));
        }
        if !shorthand(cmd) {
            if matches!(cmd, "mat" | "material") && !self.palette {
                self.overrides.insert(head(tail).0.into());
            }
            return self.emit(raw);
        }
        if !matches!(cmd, "prefab" | "landmark") && !self.made.insert(cmd.into()) {
            return Err(error(format!("duplicate {cmd} block")));
        }
        let mut w = Words::parse(tail)?;
        if cmd == "quality" {
            if self.palette || self.made.len() > 1 {
                return Err(error("put quality before the first area command"));
            }
            self.quality = Quality::parse(w.next("a quality level")?)?;
            return w.finish();
        }
        if cmd == "lighting" {
            self.lighting(&mut w)?;
            return w.finish();
        }
        if !self.palette {
            self.materials()?;
            self.palette = true;
        }
        match cmd {
            "prefab" => {
                let name = w.name()?;
                let kind = w.name()?;
                let mut options = String::new();
                for k in [
                    "at",
                    "scale",
                    "yaw",
                    "snap",
                    "spacing",
                    "variants",
                    "seed",
                    "atlas",
                    "bake",
                    "lod",
                    "colliders",
                ] {
                    if let Some(v) = w.pop(k) {
                        options.push_str(&format!(" {k}={v}"));
                    }
                }
                self.piece(name, kind, &options)?;
            }
            "biome" => self.biome(&mut w)?,
            "landmark" => self.landmark(&mut w)?,
            "settlement" => self.settlement(&mut w)?,
            "river" => self.river(&mut w)?,
            "decorate" => self.decorate(&mut w)?,
            _ => unreachable!(),
        }
        w.finish()
    }
}

pub(super) fn expand(text: &str) -> Result<Source<'_>> {
    let raw = text.trim_start_matches('\u{feff}');
    if !raw.lines().any(|s| shorthand(head(s).0)) {
        return Ok(Source {
            text: Cow::Borrowed(text),
            origins: vec![],
            quality: "custom",
        });
    }
    let mut scene = Area::default();
    for line in raw.lines() {
        let (c, t) = head(line);
        match c {
            "camera" => scene.camera = true,
            "biome" => {
                scene.season = t
                    .split_ascii_whitespace()
                    .filter(|s| !s.contains('='))
                    .nth(1)
                    .unwrap_or("autumn")
                    .into()
            }
            _ => {}
        }
    }
    let mut inside = false;
    for (i, s) in raw.lines().enumerate() {
        let (cmd, _) = head(s);
        if inside && shorthand(cmd) {
            return Err(error("area commands belong outside model blocks").detail("line", i + 1));
        }
        if cmd == "model" {
            inside = true;
        }
        if cmd == "end" {
            inside = false;
        }
        scene.line = i + 1;
        scene.line(s).map_err(|e| e.detail("line", i + 1))?;
    }
    Ok(Source {
        text: Cow::Owned(scene.text),
        origins: scene.origins,
        quality: scene.quality.name(),
    })
}
