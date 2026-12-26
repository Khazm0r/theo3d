use super::*;
use crate::script::{self, catalog, compile};
use clap::Subcommand;
use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Debug, clap::Args)]
pub(crate) struct Args {
    #[command(subcommand)]
    action: Action,
}
#[derive(Debug, Subcommand)]
enum Action {
    /// Collect reusable models and materials from a checked area. Always write a new snapshot.
    Save {
        file: PathBuf,
        #[arg(short, long)]
        out: PathBuf,
        /// Supply previously saved libraries for 'use' instructions (repeatable).
        #[arg(long)]
        library: Vec<String>,
        /// Extend this earlier snapshot and make its models available to the area.
        #[arg(long)]
        base: Option<PathBuf>,
        /// Explicitly update matching names in the NEW snapshot only.
        #[arg(long, requires = "base")]
        replace: bool,
        /// Collect only these model IDs. The base, if specified, is retained.
        #[arg(long, value_delimiter = ',')]
        only: Vec<String>,
    },
    /// Separate an area into models.thlib and a verified scene.ths using those names.
    Split {
        file: PathBuf,
        #[arg(short, long)]
        out: PathBuf,
        #[arg(long)]
        library: Vec<String>,
    },
    /// Find models and styles without loading their meshes. Add --details for params and material names.
    /// Without a file it lists the built-in styles with their defaults and roles.
    List {
        files: Vec<String>,
        #[arg(long)]
        find: Option<String>,
        #[arg(long)]
        details: bool,
        #[arg(long, default_value_t = 0)]
        offset: usize,
        #[arg(long,default_value_t=32,value_parser=clap::value_parser!(u32).range(1..=128))]
        limit: u32,
    },
    /// Build every selected recipe with its defaults and verify its geometry.
    Check {
        #[arg(required = true)]
        files: Vec<String>,
        #[arg(long, value_delimiter = ',')]
        only: Vec<String>,
    },
    /// Render one style: hall, furniture, cave and every material.
    Sheet {
        /// A built-in style, a .ths file or a .thlib file.
        source: String,
        /// Which one, if the file has several.
        style: Option<String>,
        /// New PNG file.
        #[arg(short, long)]
        out: PathBuf,
        #[arg(long,default_value="auto",value_parser=["cpu","gpu","auto"])]
        device: String,
        /// Fewer are faster without a graphics card.
        #[arg(long,default_value_t=16,value_parser=clap::value_parser!(u32).range(1..=128))]
        samples: u32,
    },
    /// Combine packs or save a subset. Prefix duplicate names using NAME=FILE.thlib.
    Merge {
        #[arg(required = true)]
        files: Vec<String>,
        #[arg(short, long)]
        out: PathBuf,
        #[arg(long, value_delimiter = ',')]
        only: Vec<String>,
    },
}

impl Library {
    fn check(&self) -> Result<()> {
        for (name, entry) in &self.entries {
            let id = name.rsplit(':').next().unwrap();
            let mut probe = String::from("world LibraryCheck\n");
            entry.write(id, true, &mut probe)?;
            probe.push_str(&format!("row {id} {} 0,0,0 2,0,0\n", entry.variants()?));
            let args = script::Args {
                check: true,
                ..Default::default()
            };
            script::execute(
                &args,
                &Library::default(),
                &probe,
                Path::new(""),
                None,
                None,
            )
            .map_err(|e| e.detail("entry", name.as_str()))?;
        }
        for (name, own) in &self.styles {
            sheet::check(own).map_err(|e| e.detail("entry", name.as_str()))?;
        }
        Ok(())
    }

    fn write(&self, out: &Path) -> Result<Value> {
        // Files without styles stay readable for every Theo since 1.3.5.
        let mut data = if self.styles.is_empty() {
            format!("{HEADER}\n")
        } else {
            format!("{STYLED} # Styles need Theo3D 1.4 or newer\n")
        };
        let mut ids = BTreeSet::new();
        for (name, own) in &self.styles {
            let id = name.replace(':', "-");
            if !ids.insert(id.clone()) {
                return Err(error(format!("prefix would create two styles named {id}")));
            }
            own.write(&id, &mut data)?;
        }
        for (name, entry) in &self.entries {
            let id = name.replace(':', "_");
            if !ids.insert(id.clone()) {
                return Err(error(format!("prefix would create two models named {id}")));
            }
            entry.write(&id, false, &mut data)?;
        }
        // The serialized, independent pack must parse before we publish it.
        Self::parse(&data, None)?;
        let parent = out
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut tmp = tempfile::Builder::new()
            .prefix(".theo-lib-")
            .tempfile_in(parent)?;
        tmp.write_all(data.as_bytes())?;
        tmp.as_file().sync_all()?;
        tmp.persist_noclobber(out).map_err(|e| e.error)?;
        let mut value = json!({"ok":true,"v":1,"models":self.entries.len(),"bytes":data.len()});
        if !self.styles.is_empty() {
            value["styles"] = json!(self.styles.len());
        }
        Ok(value)
    }
}

struct Collection {
    models: Library,
    imported: BTreeSet<String>,
    source: String,
    source_bytes: usize,
}

fn collect(file: &Path, packs: &Library) -> Result<Collection> {
    let text = crate::read_source(None, Some(file))?;
    let original = catalog::expand_with(&text, &packs.styles, &|s| packs.expand(s), None)?;
    let styles = original.styles.clone();
    let mut imported = BTreeSet::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let (cmd, tail) = head(line);
        if cmd == "use" {
            let (key, args) = head(tail);
            let name = args
                .split_ascii_whitespace()
                .find_map(|s| s.strip_prefix("as="))
                .unwrap_or_else(|| key.rsplit(':').next().unwrap());
            imported.insert(name.to_owned());
        }
    }
    let expanded = packs.expand(original)?;
    // A file with nothing but styles is no scene that could be built.
    let built = expanded.text.lines().map(head);
    if !styles.is_empty()
        && !built
            .into_iter()
            .any(|(c, _)| matches!(c, "model" | "asset"))
    {
        return Ok(Collection {
            models: Library {
                styles,
                ..Library::default()
            },
            imported,
            source: expanded.text.into_owned(),
            source_bytes: text.len(),
        });
    }
    let opts = script::Args {
        check: true,
        interactive: true,
        // Figures stay in the scene, so their files are not needed here.
        unpack: true,
        ..Default::default()
    };
    let (_, revision) = script::execute_expanded(
        &opts,
        &text,
        &expanded,
        Path::new(""),
        (None, None),
        Instant::now(),
    )?;
    let mut models = Library::parse(&expanded.text, Some(&revision.templates))?;
    for (name, own) in styles {
        models.insert_style(name, own, false)?;
    }
    Ok(Collection {
        models,
        imported,
        source: expanded.text.into_owned(),
        source_bytes: text.len(),
    })
}

fn split(file: &Path, out: &Path, paths: &[String]) -> Result<Value> {
    use std::fmt::Write;
    let stage = crate::stage::Stage::new(out)?;
    let Collection {
        models,
        source,
        source_bytes,
        ..
    } = collect(file, &Library::load(paths)?)?;
    let mut short = String::new();
    let mut inside = false;
    for raw in source.trim_start_matches('\u{feff}').lines() {
        let (cmd, tail) = head(raw);
        if inside {
            if cmd == "end" {
                inside = false
            }
            continue;
        }
        match cmd {
            "" | "mat" | "material" => continue,
            "model" | "asset" => {
                let (id, rest) = head(tail);
                write!(short, "use {id}").unwrap();
                for s in rest.split_ascii_whitespace() {
                    if s.split_once('=')
                        .is_some_and(|(key, _)| entry::PLACEMENT.contains(&key))
                    {
                        write!(short, " {s}").unwrap();
                    }
                }
                short.push('\n');
                inside = cmd == "model";
            }
            _ => writeln!(short, "{}", raw.split('#').next().unwrap().trim()).unwrap(),
        }
    }
    let path = stage.dir().join("models.thlib");
    let mut receipt = models.write(&path)?;
    // Verify the exact data being handed to a teammate, including serialization.
    let lib = Library::file(&path, 1)?.0;
    let restored = lib.expand(catalog::expand_with(
        &short,
        &Styles::new(),
        &|s| lib.expand(s),
        None,
    )?)?;
    let a = compile::compile(
        &catalog::expand(&source, &Styles::new())?,
        false,
        None,
        false,
    )?;
    let b = compile::compile(&restored, false, None, false)?;
    if a.world != b.world || a.studio != b.studio {
        return Err(error("library extraction changed the world or studio"));
    }
    std::fs::write(stage.dir().join("scene.ths"), &short)?;
    receipt["files"] = json!(["models.thlib", "scene.ths"]);
    receipt["source_bytes"] = json!(source_bytes);
    receipt["scene_bytes"] = json!(short.len());
    receipt["smaller"] = json!(short.len() < source_bytes);
    receipt["verified"] = json!(true);
    stage.finish()?;
    Ok(receipt)
}

pub(crate) fn run(args: &Args) -> Result<(Value, u8)> {
    let reply = match &args.action {
        Action::Split { file, out, library } => split(file, out, library)?,
        Action::List {
            files,
            find,
            details,
            offset,
            limit,
        } => {
            if files.is_empty() {
                return Ok((sheet::builtin(find.as_deref().unwrap_or(""), *details)?, 0));
            }
            let library = Library::load(files)?;
            let needle = find.as_deref().unwrap_or("").to_ascii_lowercase();
            let matches = library
                .entries
                .iter()
                .filter(|(name, _)| name.to_ascii_lowercase().contains(&needle));
            let total = matches.clone().count();
            let mut rows = Vec::new();
            for (name, entry) in matches.skip(*offset).take(*limit as usize) {
                rows.push(if *details {
                    let mut row = json!({"name":name,"params":entry.params,"colors":entry.materials.keys().collect::<Vec<_>>(),
                        "variants":entry.variants()?});
                    if entry.unit != Unit::Metre {
                        row["unit"] = json!("cm");
                    }
                    row
                }else{json!(name)});
            }
            let mut value = json!({"ok":true,"v":1,"total":total,"models":rows});
            if !library.styles.is_empty() {
                value["styles"] = sheet::rows(library.styles.iter(), &needle, *details)?;
            }
            value
        }
        Action::Check { files, only } => {
            let mut library = Library::load(files)?;
            library.select(only)?;
            library.check()?;
            json!({"ok":true,"v":1,"checked":library.entries.len() + library.styles.len()})
        }
        Action::Sheet {
            source,
            style,
            out,
            device,
            samples,
        } => sheet::run(source, style.as_deref(), out, device, *samples)?,
        Action::Merge { files, out, only } => {
            let mut library = Library::load(files)?;
            library.select(only)?;
            library.check()?;
            library.write(out)?
        }
        Action::Save {
            file,
            out,
            library,
            base,
            replace,
            only,
        } => {
            let (mut target, bytes) = if let Some(path) = base {
                Library::file(path, 1)?
            } else {
                (Library::default(), 0)
            };
            // Use one immutable snapshot for resolving names and extending the base.
            let packs = target
                .clone()
                .mount(library, usize::from(base.is_some()), bytes)?;
            let collected = collect(file, &packs)?;
            let mut added = collected.models;
            // Do not mistake already used, customized imports for updates
            // to a base. Explicit --only or --replace opts back in.
            if base.is_some() && only.is_empty() && !*replace {
                added
                    .entries
                    .retain(|name, _| !collected.imported.contains(name));
                added
                    .styles
                    .retain(|name, _| !collected.imported.contains(name));
            }
            added.select(only)?;
            let count = added.entries.len() + added.styles.len();
            for (name, entry) in added.entries {
                if *replace {
                    target.entries.remove(&name);
                }
                target.insert(name, entry, true)?;
            }
            for (name, own) in added.styles {
                if *replace {
                    target.styles.remove(&name);
                }
                target.insert_style(name, own, true)?;
            }
            // Validate the isolated recipes too: no camera, other model, or
            // surrounding scene is available when a teammate imports them.
            target.check()?;
            let mut value = target.write(out)?;
            value["collected"] = json!(count);
            value
        }
    };
    Ok((reply, 0))
}
