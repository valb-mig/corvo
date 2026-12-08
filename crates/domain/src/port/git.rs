use std::io;
use std::path::Path;

use crate::{Commit, Comparison, Detail, FileStat, Holders, Log, Op, Refs, Repo, Stash, Worktree};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Staged,
    Unstaged,
}

pub trait Git: Send + Sync {
    fn repo(&self, dir: &Path) -> io::Result<Option<Repo>>;
    fn base(&self, root: &Path, file: &Path) -> io::Result<Option<String>>;
    fn patch(&self, root: &Path, file: &Path) -> io::Result<String>;
    fn side_patch(&self, root: &Path, file: &Path, side: Side) -> io::Result<String>;

    fn log(&self, root: &Path, log: &Log) -> io::Result<Vec<Commit>>;
    fn detail(&self, root: &Path, rev: &str) -> io::Result<Detail>;
    fn show(&self, root: &Path, rev: &str) -> io::Result<String>;
    fn holders(&self, root: &Path, rev: &str) -> io::Result<Holders>;

    fn refs(&self, root: &Path) -> io::Result<Refs>;
    fn compare(&self, root: &Path, base: &str, head: &str) -> io::Result<Comparison>;
    fn compare_patch(&self, root: &Path, base: &str, head: &str) -> io::Result<String>;

    fn stashes(&self, root: &Path) -> io::Result<Vec<Stash>>;
    fn stash_files(&self, root: &Path, index: usize) -> io::Result<Vec<FileStat>>;
    fn stash_patch(&self, root: &Path, index: usize) -> io::Result<String>;

    fn worktrees(&self, root: &Path) -> io::Result<Vec<Worktree>>;

    fn run(&self, root: &Path, op: &Op) -> io::Result<()>;
}
