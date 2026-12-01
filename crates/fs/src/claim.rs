use std::fs::{File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

use corvo_domain::Uuid;

// The workspaces open in some corvo. Each corvo is a process of its own, and two with the same
// workspace open would write its chats under the same names and load the same agent session twice;
// so a workspace opens in one corvo at a time, held by a lock on a file of its own.
pub struct Claims {
    dir: PathBuf,
}

// A workspace held by this corvo until the claim is dropped. The system lets the lock go when the
// process ends, however it ends, so a corvo that crashed holds nothing.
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

    // The workspace held for this corvo, or None while another holds it. The lock is on the open
    // file, not the process: a second claim from this same corvo is refused too.
    pub fn claim(&self, id: Uuid) -> io::Result<Option<Claim>> {
        std::fs::create_dir_all(&self.dir)?;
        let file = open(&self.path(id))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Claim { _file: file })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(err)) => Err(err),
        }
    }

    // Whether some corvo holds the workspace now: this one, while it has it open, or another.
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
