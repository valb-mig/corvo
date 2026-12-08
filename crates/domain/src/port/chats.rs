use std::io;
use std::path::{Path, PathBuf};

use uuid::Uuid;

use crate::{Chat, Draft};

pub trait ChatStore {
    fn load(&self, workspace: Uuid) -> io::Result<Vec<Chat>>;
    fn save(&self, workspace: Uuid, chat: &Chat) -> io::Result<()>;
    fn remove(&self, workspace: Uuid, id: u64) -> io::Result<()>;
    fn keep_image(&self, workspace: Uuid, id: u64, bytes: &[u8], ext: &str) -> io::Result<PathBuf>;
    fn save_draft(&self, workspace: Uuid, id: u64, draft: &Draft) -> io::Result<()>;
    fn remove_image(&self, workspace: Uuid, id: u64, path: &Path) -> io::Result<()>;
}
