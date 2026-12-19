//! Write complete bundles off to the side. Never merge with an old export.
use crate::Result;
use std::{fs, io, path::Path};
use tempfile::{Builder, TempDir};

fn fresh(target: &Path) -> Result<()> {
    match fs::symlink_metadata(target) {
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "choose a new output directory",
        )
        .into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}

pub(crate) struct Stage<'a> {
    root: TempDir,
    target: &'a Path,
}
impl<'a> Stage<'a> {
    pub fn new(target: &'a Path) -> Result<Self> {
        fresh(target)?;
        let parent = target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let root = Builder::new().prefix(".theo-").tempdir_in(parent)?;
        Ok(Self { root, target })
    }
    pub fn dir(&self) -> &Path {
        self.root.path()
    }
    pub fn finish(self) -> Result<()> {
        fresh(self.target)?;
        fs::rename(self.dir(), self.target)?;
        let _ = self.root.keep();
        Ok(())
    }
}
