use std::fs::{File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

use corvo_domain::Uuid;

pub struct Claims {
    dir: PathBuf,
}

#[derive(Debug)]
pub struct Claim {
    _file: File,
}

impl Claims {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn config() -> io::Result<Self> {
        Ok(Self::new(crate::store::config_dir()?.join("locks")))
    }

    pub fn claim(&self, id: Uuid) -> io::Result<Option<Claim>> {
        std::fs::create_dir_all(&self.dir)?;
        let file = open(&self.path(id))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Claim { _file: file })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(err)) => Err(err),
        }
    }

    pub fn held(&self, id: Uuid) -> bool {
        let path = self.path(id);
        if !path.exists() {
            return false;
        }
        open(&path).is_ok_and(|file| matches!(file.try_lock(), Err(TryLockError::WouldBlock)))
    }

    fn path(&self, id: Uuid) -> PathBuf {
        self.dir.join(format!("{id}.lock"))
    }
}

fn open(path: &Path) -> io::Result<File> {
    File::options()
        .create(true)
        .write(true)
        .truncate(false)
        .open(path)
}
