use std::path::PathBuf;

use crate::{Commit, FileStat};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branch {
    pub name: String,
    pub remote: bool,
    pub hash: String,
    pub head: bool,
    pub upstream: Option<String>,
    pub gone: bool,
    pub ahead: usize,
    pub behind: usize,
    pub base: Option<Apart>,
    pub worktree: Option<PathBuf>,
    pub merged: bool,
    pub when: i64,
    pub subject: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Apart {
    pub ahead: usize,
    pub behind: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub name: String,
    pub hash: String,
    pub when: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Refs {
    pub local: Vec<Branch>,
    pub remote: Vec<Branch>,
    pub tags: Vec<Tag>,
    pub main: Option<String>,
}

impl Refs {
    pub fn branch(&self, name: &str) -> Option<&Branch> {
        self.local
            .iter()
            .chain(&self.remote)
            .find(|branch| branch.name == name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comparison {
    pub base: String,
    pub head: String,
    pub commits: Vec<Commit>,
    pub files: Vec<FileStat>,
    pub behind: usize,
    pub conflicts: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stash {
    pub index: usize,
    pub hash: String,
    pub message: String,
    pub branch: String,
    pub when: i64,
}

impl Stash {
    pub fn name(&self) -> String {
        format!("stash@{{{}}}", self.index)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worktree {
    pub path: PathBuf,
    pub head: Option<String>,
    pub branch: Option<String>,
    pub main: bool,
    pub locked: bool,
    pub prunable: bool,
}

impl Worktree {
    pub fn name(&self) -> String {
        self.path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.path.display().to_string())
    }
}
