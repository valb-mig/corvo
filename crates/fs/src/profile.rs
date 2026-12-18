use std::io;
use std::path::{Path, PathBuf};

pub const VAR: &str = "CORVO_CONFIG_DIR";

const SEEDS: [&str; 2] = ["workspaces.json", "settings.json"];

pub(crate) fn dir() -> io::Result<PathBuf> {
    match std::env::var_os(VAR).filter(|dir| !dir.is_empty()) {
        Some(dir) => Ok(PathBuf::from(dir)),
        None => Ok(base()?.join("corvo")),
    }
}

pub fn debug() -> io::Result<PathBuf> {
    let debug = base()?.join("corvo-debug");
    seed(&dir()?, &debug)?;
    Ok(debug)
}

pub fn seed(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for name in SEEDS {
        let target = to.join(name);
        if target.exists() {
            continue;
        }
        match std::fs::copy(from.join(name), &target) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
            _ => {}
        }
    }
    Ok(())
}

fn base() -> io::Result<PathBuf> {
    match std::env::var_os("XDG_CONFIG_HOME").filter(|dir| !dir.is_empty()) {
        Some(dir) => Ok(PathBuf::from(dir)),
        None => std::env::home_dir()
            .map(|home| home.join(".config"))
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no home directory")),
    }
}
