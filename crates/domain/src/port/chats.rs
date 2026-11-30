use std::io;
use std::path::{Path, PathBuf};

use uuid::Uuid;

use crate::{Chat, Draft};

// Where the chats of each workspace are kept, one by one.
pub trait ChatStore {
    fn load(&self, workspace: Uuid) -> io::Result<Vec<Chat>>;
    fn save(&self, workspace: Uuid, chat: &Chat) -> io::Result<()>;
    // Goes with the images kept for it.
    fn remove(&self, workspace: Uuid, id: u64) -> io::Result<()>;
    // An image the dev sent in the chat, kept beside it under a name of its own; where it is.
    fn keep_image(&self, workspace: Uuid, id: u64, bytes: &[u8], ext: &str) -> io::Result<PathBuf>;
    // What the dev was writing in a chat, kept on its own beside it, so the chat's own file is not
    // written again on each word; an empty one goes. The chats come back with theirs.
    fn save_draft(&self, workspace: Uuid, id: u64, draft: &Draft) -> io::Result<()>;
    // An image kept for a chat and not wanted any more, as one taken out of a draft.
    fn remove_image(&self, workspace: Uuid, id: u64, path: &Path) -> io::Result<()>;
}
