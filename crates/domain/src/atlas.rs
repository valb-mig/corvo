use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use crate::arrangement::{Arrangement, Group, Mark};
use crate::server::Registry;
use crate::{Node, Symbol, symbol};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Place {
    Node(PathBuf),
    Symbol(PathBuf, Vec<usize>),
}

#[derive(Clone, Debug, Default)]
pub struct Atlas {
    projects: Vec<PathBuf>,
    root: Option<PathBuf>,
    open: BTreeMap<PathBuf, Node>,
    dives: BTreeSet<(PathBuf, Vec<usize>)>,
    spread: BTreeSet<PathBuf>,
    hidden: BTreeMap<Place, (String, Option<Mark>)>,
    nudges: BTreeMap<String, (f32, f32)>,
    groups: Vec<Group>,
    lists: HashMap<PathBuf, Vec<Node>>,
    outlines: HashMap<PathBuf, Vec<Symbol>>,
    version: u64,
}

impl Atlas {
    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn projects(&self) -> &[PathBuf] {
        &self.projects
    }

    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    pub fn chart(&mut self, projects: &[PathBuf]) {
        self.version += 1;
        self.projects = projects.to_vec();
        if self
            .root
            .as_ref()
            .is_some_and(|root| !projects.contains(root))
        {
            self.isolate(None);
        }
        let charted = |path: &Path| projects.iter().any(|project| path.starts_with(project));
        self.open.retain(|path, _| charted(path));
        self.dives.retain(|(file, _)| charted(file));
        self.spread.retain(|dir| charted(dir));
    }

    pub fn isolate(&mut self, root: Option<&Path>) {
        self.version += 1;
        self.root = root.map(Path::to_path_buf);
        self.open.clear();
        self.dives.clear();
        self.spread.clear();
    }

    pub fn open(&mut self, node: Node) {
        self.version += 1;
        self.open.insert(node.path().to_path_buf(), node);
    }

    pub fn close(&mut self, path: &Path) {
        self.version += 1;
        self.open.retain(|open, _| !open.starts_with(path));
        self.dives.retain(|(file, _)| !file.starts_with(path));
        self.spread.retain(|dir| !dir.starts_with(path));
    }

    pub fn is_open(&self, path: &Path) -> bool {
        self.open.contains_key(path)
    }

    pub fn opened(&self) -> impl Iterator<Item = &Node> {
        self.open.values()
    }

    pub fn spread(&mut self, dir: &Path) {
        self.version += 1;
        self.spread.insert(dir.to_path_buf());
    }

    pub fn pile(&mut self, dir: &Path) {
        self.version += 1;
        self.spread.remove(dir);
    }

    pub fn is_spread(&self, dir: &Path) -> bool {
        self.spread.contains(dir)
    }

    pub fn hide(&mut self, place: Place, name: impl Into<String>) {
        self.version += 1;
        let mark = match &place {
            Place::Node(path) => {
                self.close(path);
                Some(Mark::Node(path.clone()))
            }
            Place::Symbol(file, at) => {
                self.surface(file, at);
                self.trail(file, at)
                    .map(|trail| Mark::Symbol(file.clone(), trail))
            }
        };
        self.hidden.insert(place, (name.into(), mark));
    }

    pub fn show(&mut self, place: &Place) {
        self.version += 1;
        self.hidden.remove(place);
    }

    pub fn show_all(&mut self) {
        self.version += 1;
        self.hidden.clear();
        for group in &mut self.groups {
            group.veil(false);
        }
    }

    pub fn is_hidden(&self, place: &Place) -> bool {
        self.hidden.contains_key(place)
    }

    pub fn hidden(&self) -> impl Iterator<Item = (&Place, &str)> {
        self.hidden
            .iter()
            .map(|(place, (name, _))| (place, name.as_str()))
    }

    pub fn hidden_count(&self) -> usize {
        self.hidden.len() + self.groups.iter().filter(|group| group.is_hidden()).count()
    }

    pub fn dive(&mut self, file: &Path, at: &[usize]) {
        self.version += 1;
        self.dives.insert((file.to_path_buf(), at.to_vec()));
    }

    pub fn surface(&mut self, file: &Path, at: &[usize]) {
        self.version += 1;
        self.dives
            .retain(|(open, path)| !(open == file && path.starts_with(at)));
    }

    pub fn is_dived(&self, file: &Path, at: &[usize]) -> bool {
        self.dives.contains(&(file.to_path_buf(), at.to_vec()))
    }

    pub fn dives(&self) -> impl Iterator<Item = (&Path, &[usize])> {
        self.dives
            .iter()
            .map(|(file, at)| (file.as_path(), at.as_slice()))
    }

    pub fn symbols_at(&self, file: &Path, at: &[usize]) -> Option<Vec<&Symbol>> {
        let mut symbols = self.outlines.get(file)?.as_slice();
        let mut chain = Vec::with_capacity(at.len());
        for &ix in at {
            let symbol = symbols.get(ix)?;
            chain.push(symbol);
            symbols = symbol.nested();
        }
        Some(chain)
    }

    pub fn trail(&self, file: &Path, at: &[usize]) -> Option<Vec<String>> {
        symbol::trail(self.outlines.get(file)?, at)
    }

    pub fn find(&self, file: &Path, trail: &[String]) -> Option<Vec<usize>> {
        symbol::find(self.outlines.get(file)?, trail)
    }

    pub fn nudges(&self) -> &BTreeMap<String, (f32, f32)> {
        &self.nudges
    }

    pub fn nudge(&mut self, key: impl Into<String>, by: (f32, f32)) {
        self.version += 1;
        self.nudges.insert(key.into(), by);
    }

    pub fn untangle(&mut self) {
        self.version += 1;
        self.nudges.clear();
    }

    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    pub fn group_of(&self, key: &str) -> Option<&Group> {
        self.groups.iter().find(|group| group.holds(key))
    }

    pub fn group(&mut self, keys: Vec<String>) -> Option<u64> {
        self.version += 1;
        if keys.is_empty() {
            return None;
        }
        for key in &keys {
            self.leave(key);
        }
        let id = self.groups.iter().map(Group::id).max().unwrap_or(0) + 1;
        self.groups
            .push(Group::new(id, format!("Group {id}"), keys));
        Some(id)
    }

    pub fn ungroup(&mut self, id: u64) {
        self.version += 1;
        self.groups.retain(|group| group.id() != id);
    }

    pub fn rename(&mut self, id: u64, name: &str) {
        self.version += 1;
        let name = name.trim();
        if let Some(group) = self.group_mut(id)
            && !name.is_empty()
        {
            group.rename(name.to_owned());
        }
    }

    pub fn fold(&mut self, id: u64, collapsed: bool) {
        self.version += 1;
        if let Some(group) = self.group_mut(id) {
            group.fold(collapsed);
        }
    }

    pub fn hide_group(&mut self, id: u64) {
        self.version += 1;
        if let Some(group) = self.group_mut(id) {
            group.veil(true);
        }
    }

    pub fn show_group(&mut self, id: u64) {
        self.version += 1;
        if let Some(group) = self.group_mut(id) {
            group.veil(false);
        }
    }

    pub fn leave(&mut self, key: &str) {
        self.version += 1;
        for group in &mut self.groups {
            group.drop_member(key);
        }
        self.groups.retain(|group| !group.members().is_empty());
    }

    pub fn is_veiled(&self, key: &str) -> bool {
        self.groups
            .iter()
            .any(|group| group.is_hidden() && group.holds(key))
    }

    pub fn arrangement(&self) -> Arrangement {
        let dives = self
            .dives
            .iter()
            .filter_map(|(file, at)| Some((file.clone(), self.trail(file, at)?)))
            .collect();
        let hidden = self
            .hidden
            .values()
            .filter_map(|(name, mark)| Some((mark.clone()?, name.clone())))
            .collect();
        Arrangement {
            root: self.root.clone(),
            open: self.open.values().cloned().collect(),
            dives,
            spread: self.spread.iter().cloned().collect(),
            hidden,
            nudges: self.nudges.clone(),
            groups: self.groups.clone(),
        }
    }

    pub fn rearrange(&mut self, nudges: BTreeMap<String, (f32, f32)>, groups: Vec<Group>) {
        self.version += 1;
        self.nudges = nudges;
        self.groups = groups;
    }

    fn group_mut(&mut self, id: u64) -> Option<&mut Group> {
        self.groups.iter_mut().find(|group| group.id() == id)
    }

    pub fn fill(&mut self, dir: &Path, mut nodes: Vec<Node>) {
        self.version += 1;
        nodes.sort();
        self.lists.insert(dir.to_path_buf(), nodes);
    }

    pub fn trace(&mut self, file: &Path, symbols: Vec<Symbol>) {
        self.version += 1;
        self.outlines.insert(file.to_path_buf(), symbols);
    }

    pub fn clear(&mut self) {
        self.version += 1;
        self.lists.clear();
        self.outlines.clear();
    }

    pub fn is_loaded(&self, dir: &Path) -> bool {
        self.lists.contains_key(dir)
    }

    pub fn is_traced(&self, file: &Path) -> bool {
        self.outlines.contains_key(file)
    }

    pub fn children(&self, dir: &Path) -> Option<&[Node]> {
        self.lists.get(dir).map(Vec::as_slice)
    }

    pub fn outline(&self, file: &Path) -> Option<&[Symbol]> {
        self.outlines.get(file).map(Vec::as_slice)
    }
}

pub fn stack<'r>(children: &[Node], registry: &'r Registry) -> Option<&'r str> {
    registry.stack(|marker| {
        children
            .iter()
            .any(|node| !node.is_dir() && node.name() == marker)
    })
}
