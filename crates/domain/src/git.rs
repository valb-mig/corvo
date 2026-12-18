use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use similar::{Algorithm, DiffOp, capture_diff_slices_deadline};

const DEADLINE: Duration = Duration::from_millis(50);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Change {
    Added,
    Modified,
    Deleted,
    Renamed,
    Untracked,
    Conflicted,
}

impl Change {
    pub fn letter(self) -> char {
        match self {
            Change::Added => 'A',
            Change::Modified => 'M',
            Change::Deleted => 'D',
            Change::Renamed => 'R',
            Change::Untracked => 'U',
            Change::Conflicted => '!',
        }
    }

    fn weight(self) -> u8 {
        match self {
            Change::Conflicted => 3,
            Change::Modified | Change::Deleted | Change::Renamed => 2,
            Change::Added | Change::Untracked => 1,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changed {
    pub path: PathBuf,
    pub change: Change,
    pub from: Option<PathBuf>,
    pub stage: Stage,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Stage {
    pub index: Option<Change>,
    pub tree: Option<Change>,
}

impl Stage {
    pub fn staged(self) -> bool {
        self.index.is_some()
    }

    pub fn unstaged(self) -> bool {
        self.tree.is_some()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sync {
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Doing {
    Merge {
        theirs: String,
    },
    Rebase {
        branch: String,
        onto: String,
        step: usize,
        steps: usize,
    },
    CherryPick {
        theirs: String,
    },
    Revert {
        theirs: String,
    },
}

impl Doing {
    pub fn verb(&self) -> &'static str {
        match self {
            Doing::Merge { .. } => "Merging",
            Doing::Rebase { .. } => "Rebasing",
            Doing::CherryPick { .. } => "Cherry-picking",
            Doing::Revert { .. } => "Reverting",
        }
    }

    pub fn can_skip(&self) -> bool {
        matches!(self, Doing::Rebase { .. } | Doing::CherryPick { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    pub path: PathBuf,
    pub shown: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repo {
    root: PathBuf,
    branch: String,
    detached: bool,
    head: Option<String>,
    sync: Sync,
    stashes: usize,
    doing: Option<Doing>,
    changes: Vec<Changed>,
    files: HashMap<PathBuf, Change>,
    dirs: HashMap<PathBuf, Change>,
}

impl Repo {
    pub fn new(
        root: impl Into<PathBuf>,
        branch: impl Into<String>,
        head: Option<String>,
        mut changes: Vec<Changed>,
    ) -> Self {
        let root = root.into();
        changes.sort_by(|a, b| a.path.cmp(&b.path));
        let mut files = HashMap::new();
        let mut dirs: HashMap<PathBuf, Change> = HashMap::new();
        for changed in &changes {
            files.insert(changed.path.clone(), changed.change);
            for dir in changed.path.ancestors().skip(1) {
                if !dir.starts_with(&root) {
                    break;
                }
                let kept = dirs.entry(dir.to_path_buf()).or_insert(changed.change);
                if changed.change.weight() > kept.weight() {
                    *kept = changed.change;
                }
            }
        }
        Self {
            root,
            branch: branch.into(),
            detached: false,
            head,
            sync: Sync::default(),
            stashes: 0,
            doing: None,
            changes,
            files,
            dirs,
        }
    }

    pub fn detached(mut self, detached: bool) -> Self {
        self.detached = detached;
        self
    }

    pub fn with_sync(mut self, sync: Sync) -> Self {
        self.sync = sync;
        self
    }

    pub fn with_stashes(mut self, stashes: usize) -> Self {
        self.stashes = stashes;
        self
    }

    pub fn with_doing(mut self, doing: Option<Doing>) -> Self {
        self.doing = doing;
        self
    }

    pub fn name(&self) -> String {
        self.root
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.root.display().to_string())
    }

    pub fn is_detached(&self) -> bool {
        self.detached
    }

    pub fn sync(&self) -> &Sync {
        &self.sync
    }

    pub fn stashes(&self) -> usize {
        self.stashes
    }

    pub fn doing(&self) -> Option<&Doing> {
        self.doing.as_ref()
    }

    pub fn conflicts(&self) -> impl Iterator<Item = &Changed> {
        self.changes
            .iter()
            .filter(|changed| changed.change == Change::Conflicted)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn branch(&self) -> &str {
        &self.branch
    }

    pub fn head(&self) -> Option<&str> {
        self.head.as_deref()
    }

    pub fn changes(&self) -> &[Changed] {
        &self.changes
    }

    pub fn holds(&self, path: &Path) -> bool {
        path.starts_with(&self.root)
    }

    pub fn change_of(&self, path: &Path) -> Option<Change> {
        self.files
            .get(path)
            .or_else(|| self.dirs.get(path))
            .copied()
    }

    pub fn moved_since(&self, before: &Repo) -> Vec<Moved> {
        let mut moved = Vec::new();
        for changed in &self.changes {
            if before.files.get(&changed.path) == Some(&changed.change) {
                continue;
            }
            moved.push(Moved {
                path: changed.path.clone(),
                shown: changed.change != Change::Deleted,
            });
            if let Some(from) = &changed.from {
                moved.push(Moved {
                    path: from.clone(),
                    shown: false,
                });
            }
        }
        for gone in before
            .changes
            .iter()
            .filter(|c| !self.files.contains_key(&c.path))
        {
            moved.push(Moved {
                path: gone.path.clone(),
                shown: false,
            });
        }
        moved
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Added,
    Modified,
    Deleted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hunk {
    pub mark: Mark,
    pub lines: Range<usize>,
}

pub fn hunks(base: &str, text: &str) -> Vec<Hunk> {
    let old: Vec<&str> = base.lines().collect();
    let new: Vec<&str> = text.lines().collect();
    let mut hunks: Vec<Hunk> = Vec::new();
    let deadline = Some(Instant::now() + DEADLINE);
    for op in capture_diff_slices_deadline(Algorithm::Myers, &old, &new, deadline) {
        let hunk = match op {
            DiffOp::Equal { .. } => continue,
            DiffOp::Delete { new_index, .. } => Hunk {
                mark: Mark::Deleted,
                lines: new_index..new_index,
            },
            DiffOp::Insert {
                new_index, new_len, ..
            } => Hunk {
                mark: Mark::Added,
                lines: new_index..new_index + new_len,
            },
            DiffOp::Replace {
                new_index, new_len, ..
            } => Hunk {
                mark: Mark::Modified,
                lines: new_index..new_index + new_len,
            },
        };
        match hunks.last_mut() {
            Some(last)
                if last.mark == Mark::Deleted
                    && hunk.mark == Mark::Added
                    && last.lines.start == hunk.lines.start =>
            {
                *last = Hunk {
                    mark: Mark::Modified,
                    lines: hunk.lines,
                };
            }
            _ => hunks.push(hunk),
        }
    }
    hunks
}
