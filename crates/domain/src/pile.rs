use std::collections::HashMap;

use crate::{Node, language};

pub const CROWD: usize = 3;
pub const FEW: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pile {
    kind: String,
    files: Vec<Node>,
}

impl Pile {
    pub fn kind(&self) -> &str {
        &self.kind
    }

    pub fn files(&self) -> &[Node] {
        &self.files
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Node(Node),
    Pile(Pile),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Column {
    pub blocks: Vec<Vec<Item>>,
    pub spread: Option<usize>,
}

pub fn column(children: &[Node], changed: impl Fn(&Node) -> bool, spread: bool) -> Column {
    let folders: Vec<Item> = children
        .iter()
        .filter(|node| node.is_dir())
        .cloned()
        .map(Item::Node)
        .collect();
    let (changed, rest): (Vec<&Node>, Vec<&Node>) = children
        .iter()
        .filter(|node| !node.is_dir())
        .partition(|node| changed(node));
    let changed = changed.into_iter().cloned().map(Item::Node).collect();
    let files = children.iter().filter(|node| !node.is_dir()).count();
    let (loose, piles) = if files > CROWD {
        pile(&rest)
    } else {
        (
            rest.iter().map(|node| (*node).clone()).collect(),
            Vec::new(),
        )
    };
    let piled = piles.iter().map(|pile| pile.files.len()).sum::<usize>();
    let (rest, spread) = match (piled, spread) {
        (0, _) => (loose.into_iter().map(Item::Node).collect(), None),
        (_, true) => (
            rest.into_iter().cloned().map(Item::Node).collect(),
            Some(piled),
        ),
        (_, false) => (
            loose
                .into_iter()
                .map(Item::Node)
                .chain(piles.into_iter().map(Item::Pile))
                .collect(),
            None,
        ),
    };
    let blocks = [folders, changed, rest]
        .into_iter()
        .filter(|block: &Vec<Item>| !block.is_empty())
        .collect();
    Column { blocks, spread }
}

fn pile(files: &[&Node]) -> (Vec<Node>, Vec<Pile>) {
    let kinds: Vec<Option<String>> = files.iter().map(|file| kind(file.name())).collect();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for kind in kinds.iter().flatten() {
        *counts.entry(kind).or_default() += 1;
    }
    let mut loose = Vec::new();
    let mut piles: Vec<Pile> = Vec::new();
    for (file, kind) in files.iter().zip(&kinds) {
        let file = (*file).clone();
        match kind.as_deref().filter(|kind| counts[kind] >= FEW) {
            None => loose.push(file),
            Some(kind) => match piles.iter_mut().find(|pile| pile.kind == kind) {
                Some(pile) => pile.files.push(file),
                None => piles.push(Pile {
                    kind: kind.to_owned(),
                    files: vec![file],
                }),
            },
        }
    }
    piles.sort_by(|a, b| {
        b.files
            .len()
            .cmp(&a.files.len())
            .then_with(|| a.kind.cmp(&b.kind))
    });
    (loose, piles)
}

fn kind(name: &str) -> Option<String> {
    if let Some(language) = language(name) {
        return Some(language.to_owned());
    }
    let (stem, ext) = name.rsplit_once('.')?;
    (!stem.is_empty() && !ext.is_empty()).then(|| ext.to_ascii_uppercase())
}
