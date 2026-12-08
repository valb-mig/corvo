use crate::Change;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RefName {
    Head(String),
    Local(String),
    Remote(String),
    Tag(String),
}

impl RefName {
    pub fn name(&self) -> &str {
        match self {
            RefName::Head(name)
            | RefName::Local(name)
            | RefName::Remote(name)
            | RefName::Tag(name) => name,
        }
    }

    pub fn from_full(full: &str) -> Option<Self> {
        if let Some(name) = full.strip_prefix("refs/heads/") {
            Some(RefName::Local(name.to_owned()))
        } else if let Some(name) = full.strip_prefix("refs/remotes/") {
            (!name.ends_with("/HEAD")).then(|| RefName::Remote(name.to_owned()))
        } else {
            full.strip_prefix("refs/tags/")
                .map(|name| RefName::Tag(name.to_owned()))
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub hash: String,
    pub parents: Vec<String>,
    pub author: String,
    pub email: String,
    pub when: i64,
    pub subject: String,
    pub refs: Vec<RefName>,
    pub note: Option<String>,
}

impl Commit {
    pub fn short(&self) -> &str {
        &self.hash[..self.hash.len().min(7)]
    }

    pub fn is_merge(&self) -> bool {
        self.parents.len() > 1
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    #[default]
    All,
    Rev(String),
    Reflog,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Log {
    pub scope: Scope,
    pub text: String,
    pub skip: usize,
    pub limit: usize,
}

impl Log {
    pub const PAGE: usize = 200;

    pub fn new(scope: Scope, text: impl Into<String>) -> Self {
        Self {
            scope,
            text: text.into(),
            skip: 0,
            limit: Self::PAGE,
        }
    }

    pub fn next_page(&self) -> Self {
        Self {
            skip: self.skip + self.limit,
            ..self.clone()
        }
    }

    pub fn draws_graph(&self) -> bool {
        self.text.trim().is_empty() && self.scope != Scope::Reflog
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileStat {
    pub path: String,
    pub from: Option<String>,
    pub change: Change,
    pub lines: Option<(usize, usize)>,
}

impl FileStat {
    pub fn added(&self) -> usize {
        self.lines.map_or(0, |(added, _)| added)
    }

    pub fn removed(&self) -> usize {
        self.lines.map_or(0, |(_, removed)| removed)
    }
}

pub fn totals(files: &[FileStat]) -> (usize, usize) {
    files
        .iter()
        .fold((0, 0), |(a, r), f| (a + f.added(), r + f.removed()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detail {
    pub commit: Commit,
    pub body: String,
    pub files: Vec<FileStat>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Holders {
    pub local: Vec<String>,
    pub remote: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub lane: usize,
    pub through: Vec<usize>,
    pub into: Vec<usize>,
    pub out: Vec<usize>,
}

impl Row {
    pub fn width(&self) -> usize {
        self.through
            .iter()
            .chain(&self.into)
            .chain(&self.out)
            .chain(std::iter::once(&self.lane))
            .max()
            .map_or(1, |widest| widest + 1)
    }
}

pub fn graph(commits: &[Commit]) -> Vec<Row> {
    let mut lanes: Vec<Option<&str>> = Vec::new();
    let mut rows = Vec::with_capacity(commits.len());
    for commit in commits {
        let hash = commit.hash.as_str();
        let waiting: Vec<usize> = lanes
            .iter()
            .enumerate()
            .filter(|(_, wants)| **wants == Some(hash))
            .map(|(ix, _)| ix)
            .collect();
        let lane = match waiting.first() {
            Some(first) => *first,
            None => free(&mut lanes),
        };
        for ix in &waiting {
            lanes[*ix] = None;
        }
        let through: Vec<usize> = lanes
            .iter()
            .enumerate()
            .filter(|(ix, wants)| wants.is_some() && *ix != lane)
            .map(|(ix, _)| ix)
            .collect();
        let mut out = Vec::new();
        for (nth, parent) in commit.parents.iter().enumerate() {
            let parent = parent.as_str();
            if nth == 0 {
                match lanes.iter().position(|wants| *wants == Some(parent)) {
                    Some(ix) if ix < lane => out.push(ix),
                    _ => {
                        lanes[lane] = Some(parent);
                        out.push(lane);
                    }
                }
            } else {
                match lanes.iter().position(|wants| *wants == Some(parent)) {
                    Some(ix) => out.push(ix),
                    None => {
                        let ix = free(&mut lanes);
                        lanes[ix] = Some(parent);
                        out.push(ix);
                    }
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        while lanes.last().is_some_and(Option::is_none) {
            lanes.pop();
        }
        rows.push(Row {
            lane,
            through,
            into: waiting,
            out,
        });
    }
    rows
}

fn free(lanes: &mut Vec<Option<&str>>) -> usize {
    match lanes.iter().position(Option::is_none) {
        Some(ix) => ix,
        None => {
            lanes.push(None);
            lanes.len() - 1
        }
    }
}
