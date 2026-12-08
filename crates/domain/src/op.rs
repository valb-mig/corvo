use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reset {
    Soft,
    Mixed,
    Hard,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    Stage(Vec<String>),
    Unstage(Vec<String>),
    Discard {
        tracked: Vec<String>,
        untracked: Vec<String>,
    },
    Apply {
        patch: String,
        cached: bool,
        reverse: bool,
    },
    Commit {
        message: String,
        amend: bool,
    },
    Fetch,
    Pull,
    Push {
        upstream: Option<String>,
    },
    Checkout(String),
    Branch {
        name: String,
        from: String,
        checkout: bool,
    },
    Rename {
        from: String,
        to: String,
    },
    DeleteBranch {
        name: String,
        force: bool,
    },
    Merge(String),
    Rebase(String),
    CherryPick(String),
    Revert(String),
    ResetTo {
        rev: String,
        how: Reset,
    },
    Tag {
        name: String,
        at: String,
    },
    DeleteTag(String),
    Stash {
        message: String,
        untracked: bool,
        keep_index: bool,
    },
    StashApply(usize),
    StashPop(usize),
    StashDrop(usize),
    StashBranch {
        name: String,
        index: usize,
    },
    AddWorktree {
        path: PathBuf,
        branch: String,
        from: Option<String>,
    },
    RemoveWorktree {
        path: PathBuf,
        force: bool,
    },
    PruneWorktrees,
    Continue,
    Skip,
    Abort,
    TakeSide {
        path: String,
        ours: bool,
    },
}

impl Op {
    pub fn loses_work(&self) -> bool {
        matches!(
            self,
            Op::Discard { .. }
                | Op::Apply {
                    cached: false,
                    reverse: true,
                    ..
                }
                | Op::ResetTo {
                    how: Reset::Hard,
                    ..
                }
                | Op::StashDrop(_)
                | Op::DeleteBranch { force: true, .. }
                | Op::RemoveWorktree { force: true, .. }
                | Op::Abort
        )
    }

    pub fn is_remote(&self) -> bool {
        matches!(self, Op::Fetch | Op::Pull | Op::Push { .. })
    }
}
