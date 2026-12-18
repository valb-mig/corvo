use std::io;

use uuid::Uuid;

use crate::Workspace;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    pub items: Vec<Workspace>,
    pub last: Option<Uuid>,
}

pub trait Store {
    fn load(&self) -> io::Result<Saved>;
    fn save(&self, items: &[Workspace], last: Option<Uuid>) -> io::Result<()>;

    fn update(&self, change: &mut dyn FnMut(&mut Saved) -> bool) -> io::Result<Saved> {
        let mut saved = self.load()?;
        if change(&mut saved) {
            self.save(&saved.items, saved.last)?;
        }
        Ok(saved)
    }
}
