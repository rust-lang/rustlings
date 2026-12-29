use std::{
    fs, io,
    path::{Path, PathBuf},
};

use anyhow::{Context, Error, Result};

fn create_dir_if_not_exists(path: &Path) -> Result<()> {
    if let Err(e) = fs::create_dir(path)
        && e.kind() != io::ErrorKind::AlreadyExists
    {
        return Err(
            Error::from(e).context(format!("Failed to create the directory {}", path.display()))
        );
    }
    Ok(())
}

pub struct DirInitializer(PathBuf);

impl AsRef<Path> for DirInitializer {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl DirInitializer {
    pub fn build<P: Into<PathBuf>>(dir: P) -> Result<Self> {
        let dir = dir.into();
        create_dir_if_not_exists(&dir)?;

        Ok(Self(dir))
    }

    pub fn with_push<P: AsRef<Path>>(
        &mut self,
        path: P,
        f: impl FnOnce(&mut Self) -> Result<()>,
    ) -> Result<()> {
        self.0.push(path);
        let res = f(self);
        self.0.pop();
        res
    }

    pub fn dir(&mut self, dir: &str, f: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        self.with_push(dir, |di| {
            create_dir_if_not_exists(di.as_ref())?;
            f(di)
        })
    }

    pub fn file<C: AsRef<[u8]>>(&mut self, file_name: &str, content: C) -> Result<()> {
        self.with_push(file_name, |di| {
            fs::write(&di, content)
                .with_context(|| format!("Failed to create the file {}", di.0.display()))
        })
    }

    pub fn canonicalize(&mut self) -> Result<PathBuf> {
        fs::canonicalize(&self)
            .with_context(|| format!("Failed to canonicalize the path {}", self.0.display()))
    }
}
