//! Optional benchmarking tool, never linked into the modeler.
mod language;
mod process;
mod session;
mod tokens;
mod verify;

use serde::{Deserialize, Serialize};
use std::error::Error;
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Case {
    group: String,
    id: String,
    task: String,
    theo: String,
    expanded: Option<String>,
    bob: String,
    blender: String,
}

const CASES: &str = include_str!("../cases.json");
const VARIANTS: &str = include_str!("../variants.json");
const WAGON: &str = include_str!("../wagon.json");

const USAGE: &str = "theo-measure tokens [--variants|--wagon]
theo-measure count < UTF8_FILE
theo-measure count-batch < JSON_ARRAY_OF_STRINGS
theo-measure compare DIR ID... (ID-theo.glb and ID-blender.glb)
theo-measure context PATH_TO_THEO
theo-measure language|surfaces PATH_TO_THEO
theo-measure verify|session PATH_TO_THEO [--variants|--wagon]
theo-measure process PATH_TO_THEO [--blender] [--smoke] [--wagon]";

fn compare_files(dir: &Path, ids: &[&str]) -> Result<serde_json::Value> {
    let tmp = tempfile::tempdir()?;
    let mut keys = vec![];
    for id in ids {
        if id.is_empty()
            || id.len() > 128
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        {
            return Err("invalid export pair name".into());
        }
        for side in ["theo", "blender"] {
            let file = format!("{id}-{side}.glb");
            std::fs::copy(dir.join(&file), tmp.path().join(&file))?;
        }
        keys.push(id.to_string());
    }
    verify::compare_exports(tmp.path(), &keys)
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let words: Vec<_> = args.iter().map(String::as_str).collect();
    let (args, fixture) = match words.as_slice() {
        [args @ .., "--variants"] => (args, VARIANTS),
        [args @ .., "--wagon"] => (args, WAGON),
        args => (args, CASES),
    };
    let cases: Vec<Case> = serde_json::from_str(fixture)?;
    let result = match args {
        ["--help" | "-h"] => {
            println!("{USAGE}");
            return Ok(());
        }
        ["tokens"] => tokens::measure(&cases),
        ["count"] if fixture == CASES => {
            tokens::size(&std::io::read_to_string(std::io::stdin().lock())?)
        }
        ["count-batch"] if fixture == CASES => {
            let inputs: Vec<String> = serde_json::from_reader(std::io::stdin().lock())?;
            serde_json::Value::Array(inputs.iter().map(|s| tokens::size(s)).collect())
        }
        ["compare", dir, ids @ ..] if fixture == CASES && !ids.is_empty() => {
            compare_files(Path::new(dir), ids)?
        }
        ["context", bin] if fixture == CASES => tokens::context(Path::new(bin))?,
        ["language", bin] if fixture == CASES => language::evaluate(Path::new(bin))?,
        ["surfaces", bin] if fixture == CASES => language::surfaces(Path::new(bin))?,
        ["session", bin] => session::replay(&cases, Path::new(bin))?,
        ["verify", bin] => verify::verify(&cases, Path::new(bin))?,
        ["process", bin, flags @ ..]
            if fixture != VARIANTS
                && flags.iter().all(|f| matches!(*f, "--blender" | "--smoke")) =>
        {
            process::measure(
                &cases,
                Path::new(bin),
                flags.contains(&"--blender"),
                if flags.contains(&"--smoke") { 1 } else { 21 },
            )?
        }
        _ => return Err(USAGE.into()),
    };
    println!("{}", serde_json::to_string_pretty(&result)?);
    if result.get("passed").is_some() && result["passed"] != result["total"] {
        return Err("geometry comparison failed".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn compact_wagon_is_the_measured_program() {
        let cases: Vec<Case> = serde_json::from_str(WAGON).unwrap();
        assert_eq!(cases.len(), 1);
        assert_eq!(
            cases[0].theo,
            include_str!("../../../examples/handwagen-kurz.theo").trim_end()
        );
        assert!(cases[0].expanded.is_some());
    }

    #[test]
    fn token_accounting_matches_archived_transcripts() {
        for (src, archive) in [
            (WAGON, include_str!("../../../benchmarks/wagon-tokens.json")),
            (CASES, include_str!("../../../benchmarks/tokens.json")),
            (
                VARIANTS,
                include_str!("../../../benchmarks/variant-tokens.json"),
            ),
        ] {
            let cases: Vec<Case> = serde_json::from_str(src).unwrap();
            let expected: serde_json::Value = serde_json::from_str(archive).unwrap();
            let actual = tokens::measure(&cases);
            assert_eq!(
                actual["groups"]["all"]["script"],
                expected["groups"]["all"]["script"]
            );
            assert!(
                actual == expected,
                "recheck the token snapshot and the underlying geometry"
            );
        }
    }

    #[test]
    fn manifests_are_disjoint_and_the_original_is_balanced() {
        let mut ids = BTreeSet::new();
        for (src, n) in [(CASES, 16), (VARIANTS, 8)] {
            let cases: Vec<Case> = serde_json::from_str(src).unwrap();
            assert_eq!(cases.len(), n);
            let mut groups = BTreeSet::new();
            for c in &cases {
                assert!(ids.insert(c.id.clone()));
                assert!(c.id.bytes().all(|b| b.is_ascii_lowercase()));
                assert_eq!(c.expanded.is_some(), c.group == "assembly");
                groups.insert(&c.group);
            }
            for group in groups {
                assert_eq!(cases.iter().filter(|c| &c.group == group).count(), 4);
            }
        }
    }
}
