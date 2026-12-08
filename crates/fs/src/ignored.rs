use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead as _, BufReader};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder};

pub struct Rules {
    chain: Vec<Arc<Folder>>,
}

impl Rules {
    pub fn ignores(&self, path: &Path, is_dir: bool) -> bool {
        let git = self.chain.iter().any(|folder| folder.git.is_some());
        let (mut ignore, mut gitignore, mut exclude) = (None, None, None);
        let mut above_repo = false;
        for folder in &self.chain {
            ignore = ignore.or_else(|| said(folder.ignore.matcher.matched(path, is_dir)));
            if git && !above_repo {
                gitignore =
                    gitignore.or_else(|| said(folder.gitignore.matcher.matched(path, is_dir)));
                if let Some(repo) = &folder.git {
                    exclude = exclude.or_else(|| said(repo.exclude.matcher.matched(path, is_dir)));
                }
            }
            above_repo |= folder.git.is_some();
        }
        let global = || git.then(|| said(global().matched(path, is_dir))).flatten();
        ignore
            .or(gitignore)
            .or(exclude)
            .or_else(global)
            .unwrap_or(false)
    }
}

pub fn rules(dir: &Path) -> Rules {
    let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    let chain = dir.ancestors().map(folder).collect();
    Rules { chain }
}

fn said<T>(found: Match<T>) -> Option<bool> {
    match found {
        Match::None => None,
        Match::Ignore(_) => Some(true),
        Match::Whitelist(_) => Some(false),
    }
}

struct Folder {
    ignore: Kept,
    gitignore: Kept,
    git: Option<Repo>,
}

struct Repo {
    linked: Option<bool>,
    exclude: Kept,
}

struct Kept {
    file: PathBuf,
    stamp: Stamp,
    matcher: Gitignore,
}

type Stamp = Option<(SystemTime, u64)>;

fn stamp(path: &Path) -> Stamp {
    let meta = fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

fn linked(dir: &Path) -> Option<bool> {
    fs::metadata(dir.join(".git"))
        .ok()
        .map(|meta| meta.is_file())
}

impl Kept {
    fn read(root: &Path, file: PathBuf) -> Self {
        let stamp = stamp(&file);
        let matcher = match stamp {
            Some(_) => {
                let mut builder = GitignoreBuilder::new(root);
                let _ = builder.add(&file);
                builder.build().unwrap_or_else(|_| Gitignore::empty())
            }
            None => Gitignore::empty(),
        };
        Self {
            file,
            stamp,
            matcher,
        }
    }

    fn is_fresh(&self) -> bool {
        stamp(&self.file) == self.stamp
    }
}

impl Folder {
    fn read(dir: &Path) -> Self {
        let linked = linked(dir);
        let git = (linked.is_some() || dir.join(".jj").exists()).then(|| Repo {
            linked,
            exclude: Kept::read(dir, common_dir(dir).join("info/exclude")),
        });
        Self {
            ignore: Kept::read(dir, dir.join(".ignore")),
            gitignore: Kept::read(dir, dir.join(".gitignore")),
            git,
        }
    }

    fn is_fresh(&self, dir: &Path) -> bool {
        let linked = linked(dir);
        let git_fresh = match &self.git {
            Some(repo) => {
                repo.linked == linked
                    && (linked.is_some() || dir.join(".jj").exists())
                    && repo.exclude.is_fresh()
            }
            None => linked.is_none() && !dir.join(".jj").exists(),
        };
        git_fresh && self.ignore.is_fresh() && self.gitignore.is_fresh()
    }
}

fn kept() -> &'static Mutex<HashMap<PathBuf, Arc<Folder>>> {
    static KEPT: OnceLock<Mutex<HashMap<PathBuf, Arc<Folder>>>> = OnceLock::new();
    KEPT.get_or_init(Mutex::default)
}

fn folder(dir: &Path) -> Arc<Folder> {
    let known = kept().lock().ok().and_then(|kept| kept.get(dir).cloned());
    if let Some(known) = known
        && known.is_fresh(dir)
    {
        return known;
    }
    let fresh = Arc::new(Folder::read(dir));
    if let Ok(mut kept) = kept().lock() {
        kept.insert(dir.to_path_buf(), fresh.clone());
    }
    fresh
}

fn global() -> &'static Gitignore {
    static GLOBAL: OnceLock<Gitignore> = OnceLock::new();
    GLOBAL.get_or_init(|| Gitignore::global().0)
}

fn common_dir(dir: &Path) -> PathBuf {
    let dot_git = dir.join(".git");
    if !dot_git.is_file() {
        return dot_git;
    }
    let first_line = |path: &Path| {
        let file = File::open(path).ok()?;
        BufReader::new(file).lines().next()?.ok()
    };
    let Some(git_dir) =
        first_line(&dot_git).and_then(|line| line.strip_prefix("gitdir: ").map(PathBuf::from))
    else {
        return dot_git;
    };
    match first_line(&git_dir.join("commondir")) {
        Some(common) if common.starts_with('.') => git_dir.join(common),
        Some(common) => PathBuf::from(common),
        None => dot_git,
    }
}
