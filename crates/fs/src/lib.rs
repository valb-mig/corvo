mod chats;
mod claim;
mod ignored;
mod options;
pub mod profile;
mod search;
mod settings;
mod store;
pub mod trash;

use std::io;
use std::path::Path;

use corvo_domain::Node;
use corvo_domain::port::Fs;
use ignore::WalkBuilder;

pub use chats::JsonChats;
pub use claim::{Claim, Claims};
pub use options::JsonOptions;
pub use search::search;
pub use settings::JsonSettings;
pub use store::JsonStore;

#[derive(Clone, Copy, Debug, Default)]
pub struct LocalFs;

pub fn files(root: &Path, most: usize) -> Vec<std::path::PathBuf> {
    let walk = walk(root).build();
    let mut files: Vec<_> = walk
        .flatten()
        .filter(|entry| entry.file_type().is_some_and(|kind| kind.is_file()))
        .map(|entry| entry.into_path())
        .take(most)
        .collect();
    files.sort();
    files
}

fn walk(root: &Path) -> WalkBuilder {
    let mut walk = WalkBuilder::new(root);
    walk.hidden(false)
        .filter_entry(|entry| entry.file_name() != ".git");
    walk
}

impl Fs for LocalFs {
    fn list(&self, dir: &Path) -> io::Result<Vec<Node>> {
        let mut nodes = self.all(dir)?;
        nodes.retain(|node| !node.is_ignored());
        Ok(nodes)
    }

    fn all(&self, dir: &Path) -> io::Result<Vec<Node>> {
        let rules = ignored::rules(dir);
        let mut nodes = Vec::new();
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            if entry.file_name() == ".git" {
                continue;
            }
            let kind = entry.file_type()?;
            let path = entry.path();
            let ignored = rules.ignores(&path, kind.is_dir());
            let dir = kind.is_dir() || (kind.is_symlink() && path.is_dir());
            let node = if dir {
                Node::dir(path)
            } else {
                Node::file(path)
            };
            nodes.push(node.ignored(ignored));
        }
        Ok(nodes)
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    fn write(&self, path: &Path, text: &str) -> io::Result<()> {
        std::fs::write(path, text)
    }

    fn size(&self, path: &Path) -> io::Result<u64> {
        Ok(std::fs::metadata(path)?.len())
    }

    fn create_file(&self, path: &Path) -> io::Result<()> {
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map(drop)
            .map_err(|err| taken(err, path))
    }

    fn create_dir(&self, path: &Path) -> io::Result<()> {
        std::fs::create_dir(path).map_err(|err| taken(err, path))
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        if to.symlink_metadata().is_ok() {
            return Err(taken(io::ErrorKind::AlreadyExists.into(), to));
        }
        std::fs::rename(from, to)
    }

    fn trash(&self, path: &Path) -> io::Result<()> {
        trash::send(path, &trash::home()?, &trash::now()).map(drop)
    }
}

fn taken(err: io::Error, path: &Path) -> io::Error {
    if err.kind() != io::ErrorKind::AlreadyExists {
        return err;
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    io::Error::new(
        io::ErrorKind::AlreadyExists,
        format!("{name} is already there"),
    )
}
