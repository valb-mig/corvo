use std::collections::HashMap;
use std::io;
use std::path::Path;

use crate::port::Fs;
use crate::server::Registry;
use crate::{Node, Share, census, frameworks, scan, stack};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profile {
    missing: bool,
    stamps: Vec<Stamp>,
    frameworks: Vec<&'static str>,
    shares: Vec<Share>,
    whole: bool,
}

impl Profile {
    pub fn is_missing(&self) -> bool {
        self.missing
    }

    pub fn stamps(&self) -> &[Stamp] {
        &self.stamps
    }

    pub fn framework(&self) -> Option<&'static str> {
        self.frameworks.first().copied()
    }

    pub fn shares(&self) -> &[Share] {
        &self.shares
    }

    pub fn files(&self) -> usize {
        self.shares.iter().map(Share::files).sum()
    }

    pub fn is_whole(&self) -> bool {
        self.whole
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    dir: Option<String>,
    stack: String,
}

impl Stamp {
    pub fn dir(&self) -> Option<&str> {
        self.dir.as_deref()
    }

    pub fn stack(&self) -> &str {
        &self.stack
    }
}

const FOLDERS: usize = 16;

pub fn profile(fs: &dyn Fs, root: &Path, registry: &Registry) -> Profile {
    let children = match fs.list(root) {
        Ok(children) => children,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            return Profile {
                missing: true,
                ..Profile::default()
            };
        }
        Err(_) => Vec::new(),
    };
    let census = census(fs, root);
    Profile {
        missing: false,
        stamps: stamps(fs, &children, registry),
        frameworks: frameworks(fs, root),
        shares: census.shares,
        whole: census.whole,
    }
}

fn stamps(fs: &dyn Fs, children: &[Node], registry: &Registry) -> Vec<Stamp> {
    if let Some(stack) = stack(children, registry) {
        return vec![Stamp {
            dir: None,
            stack: stack.to_owned(),
        }];
    }
    let mut dirs: Vec<&Node> = children
        .iter()
        .filter(|node| {
            node.is_dir() && !node.name().starts_with('.') && !scan::SKIP.contains(&node.name())
        })
        .collect();
    dirs.sort_by(|a, b| a.name().cmp(b.name()));
    dirs.into_iter()
        .take(FOLDERS)
        .filter_map(|dir| {
            let inside = fs.list(dir.path()).ok()?;
            let stack = stack(&inside, registry)?;
            Some(Stamp {
                dir: Some(dir.name().to_owned()),
                stack: stack.to_owned(),
            })
        })
        .collect()
}

pub fn mix<'a>(profiles: impl IntoIterator<Item = &'a Profile>) -> Vec<Share> {
    let mut counts: HashMap<&'static str, usize> = HashMap::new();
    for share in profiles.into_iter().flat_map(Profile::shares) {
        *counts.entry(share.name()).or_default() += share.files();
    }
    let mut shares: Vec<Share> = counts
        .into_iter()
        .map(|(name, files)| Share::new(name, files))
        .collect();
    shares.sort_by(|a, b| b.files().cmp(&a.files()).then(a.name().cmp(b.name())));
    shares
}
