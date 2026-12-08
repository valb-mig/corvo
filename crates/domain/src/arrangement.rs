use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::Node;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arrangement {
    pub root: Option<PathBuf>,
    pub open: Vec<Node>,
    pub dives: Vec<(PathBuf, Vec<String>)>,
    pub spread: Vec<PathBuf>,
    pub hidden: Vec<(Mark, String)>,
    pub nudges: BTreeMap<String, (f32, f32)>,
    pub groups: Vec<Group>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Mark {
    Node(PathBuf),
    Symbol(PathBuf, Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    id: u64,
    name: String,
    members: Vec<String>,
    collapsed: bool,
    hidden: bool,
}

impl Group {
    pub fn new(id: u64, name: impl Into<String>, members: Vec<String>) -> Self {
        Self {
            id,
            name: name.into(),
            members,
            collapsed: false,
            hidden: false,
        }
    }

    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }

    pub fn hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn members(&self) -> &[String] {
        &self.members
    }

    pub fn holds(&self, key: &str) -> bool {
        self.members.iter().any(|member| member == key)
    }

    pub fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    pub(crate) fn rename(&mut self, name: String) {
        self.name = name;
    }

    pub(crate) fn fold(&mut self, collapsed: bool) {
        self.collapsed = collapsed;
    }

    pub(crate) fn veil(&mut self, hidden: bool) {
        self.hidden = hidden;
    }

    pub(crate) fn drop_member(&mut self, key: &str) {
        self.members.retain(|member| member != key);
    }
}
