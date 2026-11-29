use std::path::{Component, Path, PathBuf};

use crate::Doc;

#[derive(Debug, Default)]
pub struct Tabs {
    docs: Vec<Doc>,
    active: Option<usize>,
}

impl Tabs {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn docs(&self) -> &[Doc] {
        &self.docs
    }

    pub fn active(&self) -> Option<&Doc> {
        self.active.and_then(|ix| self.docs.get(ix))
    }

    pub fn active_ix(&self) -> Option<usize> {
        self.active
    }

    pub fn get(&self, path: &Path) -> Option<&Doc> {
        self.find(path).map(|ix| &self.docs[ix])
    }

    pub fn contains(&self, path: &Path) -> bool {
        self.find(path).is_some()
    }

    pub fn open(&mut self, path: &Path) {
        let ix = self.find(path).unwrap_or_else(|| {
            self.docs.push(Doc::new(path));
            self.docs.len() - 1
        });
        self.active = Some(ix);
    }

    pub fn focus(&mut self, path: &Path) {
        if let Some(ix) = self.find(path) {
            self.active = Some(ix);
        }
    }

    pub fn close(&mut self, path: &Path) {
        let Some(ix) = self.find(path) else {
            return;
        };
        self.docs.remove(ix);
        self.active = match self.active {
            _ if self.docs.is_empty() => None,
            Some(active) if active > ix => Some(active - 1),
            Some(active) if active == ix => Some(ix.min(self.docs.len() - 1)),
            active => active,
        };
    }

    pub fn touch(&mut self, path: &Path) {
        if let Some(doc) = self.doc_mut(path) {
            doc.touch();
        }
    }

    pub fn clean(&mut self, path: &Path) {
        if let Some(doc) = self.doc_mut(path) {
            doc.clean();
        }
    }

    // A file or folder moved: the tabs of what it was or held follow it, as dirty as they were.
    // The way each one went, from its path before to the one after.
    pub fn moved(&mut self, from: &Path, to: &Path) -> Vec<(PathBuf, PathBuf)> {
        let mut moves = Vec::new();
        for doc in &mut self.docs {
            let Ok(rest) = doc.path().strip_prefix(from) else {
                continue;
            };
            let path = under(to, rest);
            let old = doc.path().to_path_buf();
            let dirty = doc.is_dirty();
            *doc = Doc::new(path.clone());
            if dirty {
                doc.touch();
            }
            moves.push((old, path));
        }
        moves
    }

    // Closes the tab of a file, or the tabs of every file under a folder; the paths of those
    // closed.
    pub fn close_under(&mut self, path: &Path) -> Vec<PathBuf> {
        let gone: Vec<PathBuf> = self
            .docs
            .iter()
            .map(Doc::path)
            .filter(|doc| doc.starts_with(path))
            .map(Path::to_path_buf)
            .collect();
        for doc in &gone {
            self.close(doc);
        }
        gone
    }

    fn find(&self, path: &Path) -> Option<usize> {
        self.docs.iter().position(|doc| doc.path() == path)
    }

    fn doc_mut(&mut self, path: &Path) -> Option<&mut Doc> {
        self.docs.iter_mut().find(|doc| doc.path() == path)
    }

    // What tells apart the tabs of files of the same name, by tab: as few of the folders right
    // above each file as no other file of its name has, as `git` for `pane/git/mod.rs` beside
    // `pane/mod.rs`; none for a name no other tab has.
    pub fn apart(&self) -> Vec<Option<String>> {
        let folders: Vec<Vec<String>> = self
            .docs
            .iter()
            .map(|doc| {
                let parent = doc.path().parent().unwrap_or(Path::new(""));
                let mut names: Vec<String> = parent
                    .components()
                    .filter_map(|part| match part {
                        Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
                        _ => None,
                    })
                    .collect();
                names.reverse();
                names
            })
            .collect();
        self.docs
            .iter()
            .enumerate()
            .map(|(ix, doc)| {
                let same: Vec<&Vec<String>> = self
                    .docs
                    .iter()
                    .enumerate()
                    .filter(|&(other, them)| other != ix && them.name() == doc.name())
                    .map(|(other, _)| &folders[other])
                    .collect();
                if same.is_empty() {
                    return None;
                }
                let mine = &folders[ix];
                let depth = (1..=mine.len())
                    .find(|&depth| {
                        same.iter()
                            .all(|them| them.get(..depth) != mine.get(..depth))
                    })
                    .unwrap_or(mine.len());
                let mut shown: Vec<&str> = mine[..depth].iter().map(String::as_str).collect();
                shown.reverse();
                Some(shown.join("/"))
            })
            .collect()
    }
}

// A path under `to`, or `to` itself when there is nothing more: joining an empty path would leave
// a slash at its end.
pub(crate) fn under(to: &Path, rest: &Path) -> PathBuf {
    if rest.as_os_str().is_empty() {
        to.to_path_buf()
    } else {
        to.join(rest)
    }
}
