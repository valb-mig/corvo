use std::io;
use std::path::{Path, PathBuf};

use uuid::Uuid;

use crate::port::ChatStore;
use crate::{Chat, Draft};

pub struct Chats {
    workspace: Uuid,
    store: Box<dyn ChatStore>,
    items: Vec<Chat>,
    active: Option<u64>,
}

impl Chats {
    pub fn load(workspace: Uuid, store: Box<dyn ChatStore>) -> io::Result<Self> {
        let mut items = store.load(workspace)?;
        for chat in &mut items {
            chat.settle();
        }
        let mut chats = Self {
            workspace,
            store,
            items,
            active: None,
        };
        let first = chats
            .list()
            .find(|chat| !chat.is_archived() && !chat.is_side())
            .map(Chat::id);
        chats.active = first;
        Ok(chats)
    }

    pub fn empty(workspace: Uuid, store: Box<dyn ChatStore>) -> Self {
        Self {
            workspace,
            store,
            items: Vec::new(),
            active: None,
        }
    }

    pub fn list(&self) -> impl Iterator<Item = &Chat> {
        let mut items: Vec<&Chat> = self.items.iter().collect();
        items.sort_by_key(|chat| std::cmp::Reverse((chat.updated(), chat.id())));
        items.into_iter()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn get(&self, id: u64) -> Option<&Chat> {
        self.items.iter().find(|chat| chat.id() == id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Chat> {
        self.items.iter_mut().find(|chat| chat.id() == id)
    }

    pub fn active(&self) -> Option<&Chat> {
        self.active.and_then(|id| self.get(id))
    }

    pub fn active_mut(&mut self) -> Option<&mut Chat> {
        let id = self.active?;
        self.get_mut(id)
    }

    pub fn active_id(&self) -> Option<u64> {
        self.active
    }

    pub fn pick(&mut self, id: u64) {
        if self.get(id).is_some() {
            self.active = Some(id);
        }
    }

    pub fn create(&mut self, agent: &str, project: &Path, now: u64) -> u64 {
        self.items
            .retain(|chat| chat.turns() > 0 || Some(chat.id()) != self.active);
        let id = self.next_id();
        self.items.push(Chat::new(id, agent, project, now));
        self.active = Some(id);
        id
    }

    pub fn aside(&mut self, parent: u64, now: u64) -> Option<u64> {
        let from = self.get(parent)?;
        let chat = Chat::new(self.next_id(), from.agent(), from.project(), now).under(Some(parent));
        let id = chat.id();
        self.items.push(chat);
        Some(id)
    }

    pub fn rename(&mut self, id: u64, title: &str) -> io::Result<()> {
        if let Some(chat) = self.get_mut(id) {
            chat.rename(title);
        }
        self.save(id)
    }

    pub fn archive(&mut self, id: u64, archived: bool) -> io::Result<()> {
        if let Some(chat) = self.get_mut(id) {
            chat.archive(archived);
        }
        if archived && self.active == Some(id) {
            self.move_on(id);
        }
        self.save(id)
    }

    pub fn delete(&mut self, id: u64) -> io::Result<()> {
        self.items.retain(|chat| chat.id() != id);
        if self.active == Some(id) {
            self.move_on(id);
        }
        self.store.remove(self.workspace, id)
    }

    pub fn keep_image(&self, id: u64, bytes: &[u8], ext: &str) -> io::Result<PathBuf> {
        self.store.keep_image(self.workspace, id, bytes, ext)
    }

    pub fn set_draft(&mut self, id: u64, draft: Draft) -> io::Result<()> {
        let workspace = self.workspace;
        let Some(chat) = self.items.iter_mut().find(|chat| chat.id() == id) else {
            return Ok(());
        };
        if *chat.draft() == draft {
            return Ok(());
        }
        chat.set_draft(draft);
        if chat.turns() == 0 {
            return Ok(());
        }
        self.store.save_draft(workspace, id, chat.draft())
    }

    pub fn remove_image(&self, id: u64, path: &Path) -> io::Result<()> {
        self.store.remove_image(self.workspace, id, path)
    }

    pub fn save(&self, id: u64) -> io::Result<()> {
        match self.get(id) {
            Some(chat) if chat.turns() > 0 => self.store.save(self.workspace, chat),
            _ => Ok(()),
        }
    }

    fn move_on(&mut self, from: u64) {
        let next = self
            .list()
            .find(|chat| chat.id() != from && !chat.is_archived() && !chat.is_side())
            .map(Chat::id);
        self.active = next;
    }

    fn next_id(&self) -> u64 {
        self.items.iter().map(Chat::id).max().unwrap_or(0) + 1
    }
}
