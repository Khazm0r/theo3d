//! Optional transport. The renderer and the rest of the world builder see
//! precisely the same scene as in the compatible, uncompressed path.
use crate::{Diagnostic, Result};
use serde_json::{Value, json};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use theo_io::meshopt::{MAX_BYTES, pack, unpack};

#[derive(Debug, clap::Args)]
pub(crate) struct Args {
    /// A canonical .glb produced by Theo.
    file: PathBuf,
    /// New GLB file. Never replaces existing files.
    #[arg(short, long)]
    out: PathBuf,
    /// Restore the original GLB and verify its embedded checksum.
    #[arg(long)]
    decode: bool,
}

pub(crate) fn run(args: &Args) -> Result<(Value, u8)> {
    if !args
        .out
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("glb"))
    {
        return Err(Diagnostic::new(
            "format",
            json!({"need":"glb"}),
            "expected a .glb output",
        ));
    }
    let mut raw = Vec::new();
    std::fs::File::open(&args.file)?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut raw)?;
    if raw.len() > MAX_BYTES {
        return Err(Diagnostic::limit("glb_bytes", MAX_BYTES));
    }
    let output = if args.decode {
        unpack(&raw)?
    } else {
        let packed = pack(&raw)?;
        if unpack(&packed)? != raw {
            return Err(Diagnostic::new(
                "meshopt",
                json!({}),
                "GLB byte check failed",
            ));
        }
        packed
    };
    let folder = args
        .out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut tmp = tempfile::Builder::new()
        .prefix(".theo-")
        .tempfile_in(folder)?;
    tmp.write_all(&output)?;
    tmp.persist_noclobber(&args.out).map_err(|e| e.error)?;
    Ok((
        json!({"ok":true,"mode":if args.decode{"decode"}else{"encode"},"input_bytes":raw.len(),"output_bytes":output.len(),"verified":true}),
        0,
    ))
}

pub(crate) fn write<T>(
    out: impl Write,
    packed: bool,
    export: impl FnOnce(&mut dyn Write) -> Result<T>,
) -> Result<T> {
    let mut out = BufWriter::new(out);
    let result = if packed {
        let mut data = Vec::new();
        let reply = export(&mut data)?;
        out.write_all(&pack(&data)?)?;
        reply
    } else {
        export(&mut out)?
    };
    out.flush()?;
    Ok(result)
}
