use std::io;

use uuid::Uuid;

use crate::Workspace;

// What is kept of the workspaces: every one of them, and the one picked last on their list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    pub items: Vec<Workspace>,
    pub last: Option<Uuid>,
}

pub trait Store {
    fn load(&self) -> io::Result<Saved>;
    fn save(&self, items: &[Workspace], last: Option<Uuid>) -> io::Result<()>;

    // Reads what is kept, changes it and keeps it again, with no other corvo writing in between:
    // every corvo open shares the list, and one that saved what it read a while ago would undo
    // what another saved since. The change says whether it changed anything; nothing is written
    // when it didn't. Gives back what is kept now. A store no other process sees needs no lock.
    fn update(&self, change: &mut dyn FnMut(&mut Saved) -> bool) -> io::Result<Saved> {
        let mut saved = self.load()?;
        if change(&mut saved) {
            self.save(&saved.items, saved.last)?;
        }
        Ok(saved)
    }
}
