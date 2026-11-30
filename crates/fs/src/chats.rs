use std::io;
use std::path::{Path, PathBuf};

use corvo_domain::port::ChatStore;
use corvo_domain::{
    Chat, Diff, Draft, End, Entry, Message, Part, Reply, Status, Step, StepKind, Uuid,
};
use serde::{Deserialize, Serialize};

// One file per chat, in a folder per workspace, and beside it a folder with the images sent in
// it. A question the agent was waiting on is not kept:
// the agent that asked it is gone with the app.
#[derive(Deserialize, Serialize)]
struct File {
    id: u64,
    title: String,
    agent: String,
    project: PathBuf,
    #[serde(default)]
    archived: bool,
    created: u64,
    updated: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    session: Option<String>,
    entries: Vec<Kept>,
}

// What the dev was writing in a chat, in a file of its own beside the chat's: `3.draft.json`.
#[derive(Deserialize, Serialize)]
struct KeptDraft {
    text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    images: Vec<PathBuf>,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Kept {
    You {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        images: Vec<PathBuf>,
    },
    Reply {
        agent: String,
        parts: Vec<KeptPart>,
        started: u64,
        #[serde(default)]
        secs: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        end: Option<KeptEnd>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        unasked: bool,
    },
    Switch {
        agent: String,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum KeptPart {
    Text {
        text: String,
    },
    Step {
        id: String,
        kind: String,
        title: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<String>,
        status: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        diffs: Vec<KeptDiff>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        output: String,
    },
}

#[derive(Deserialize, Serialize)]
struct KeptDiff {
    path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    old: Option<String>,
    new: String,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum KeptEnd {
    Done,
    Stopped,
    Failed { why: String },
}

impl From<&Chat> for File {
    fn from(chat: &Chat) -> Self {
        Self {
            id: chat.id(),
            title: chat.title().to_owned(),
            agent: chat.agent().to_owned(),
            project: chat.project().to_path_buf(),
            archived: chat.is_archived(),
            created: chat.created(),
            updated: chat.updated(),
            session: chat.session().map(str::to_owned),
            entries: chat.entries().iter().map(Kept::from).collect(),
        }
    }
}

impl From<File> for Chat {
    fn from(file: File) -> Self {
        Chat::kept(
            file.id,
            file.title,
            file.agent,
            file.project,
            file.archived,
            file.created,
            file.updated,
            file.entries.into_iter().map(Entry::from).collect(),
            file.session,
        )
    }
}

impl From<&Entry> for Kept {
    fn from(entry: &Entry) -> Self {
        match entry {
            Entry::You(message) => Kept::You {
                text: message.text.clone(),
                images: message.images.clone(),
            },
            Entry::Switch(agent) => Kept::Switch {
                agent: agent.clone(),
            },
            Entry::Reply(reply) => Kept::Reply {
                agent: reply.agent().to_owned(),
                parts: reply.parts().iter().map(KeptPart::from).collect(),
                started: reply.started(),
                secs: reply.secs(),
                end: reply.end().map(|end| match end {
                    End::Done => KeptEnd::Done,
                    End::Stopped => KeptEnd::Stopped,
                    End::Failed(why) => KeptEnd::Failed { why: why.clone() },
                }),
                unasked: reply.is_unasked(),
            },
        }
    }
}

impl From<Kept> for Entry {
    fn from(kept: Kept) -> Self {
        match kept {
            Kept::You { text, images } => Entry::You(Message::new(text, images)),
            Kept::Switch { agent } => Entry::Switch(agent),
            Kept::Reply {
                agent,
                parts,
                started,
                secs,
                end,
                unasked,
            } => Entry::Reply(Reply::kept(
                agent,
                parts.into_iter().map(Part::from).collect(),
                started,
                end.map(|end| match end {
                    KeptEnd::Done => End::Done,
                    KeptEnd::Stopped => End::Stopped,
                    KeptEnd::Failed { why } => End::Failed(why),
                }),
                secs,
                unasked,
            )),
        }
    }
}

impl From<&Part> for KeptPart {
    fn from(part: &Part) -> Self {
        match part {
            Part::Text(text) => KeptPart::Text { text: text.clone() },
            Part::Step(step) => KeptPart::Step {
                id: step.id().to_owned(),
                kind: kind_name(step.kind()).to_owned(),
                title: step.title().to_owned(),
                target: step.target().map(str::to_owned),
                status: status_name(step.status()).to_owned(),
                diffs: step
                    .diffs()
                    .iter()
                    .map(|diff| KeptDiff {
                        path: diff.path.clone(),
                        old: diff.old.clone(),
                        new: diff.new.clone(),
                    })
                    .collect(),
                output: step.output().to_owned(),
            },
        }
    }
}

impl From<KeptPart> for Part {
    fn from(part: KeptPart) -> Self {
        match part {
            KeptPart::Text { text } => Part::Text(text),
            KeptPart::Step {
                id,
                kind,
                title,
                target,
                status,
                diffs,
                output,
            } => {
                let mut step = Step::new(id, kind_of(&kind), title);
                step.set_target(target);
                step.set_status(status_of(&status));
                step.set_diffs(
                    diffs
                        .into_iter()
                        .map(|diff| Diff {
                            path: diff.path,
                            old: diff.old,
                            new: diff.new,
                        })
                        .collect(),
                );
                step.set_output(output);
                Part::Step(step)
            }
        }
    }
}

fn kind_name(kind: StepKind) -> &'static str {
    match kind {
        StepKind::Read => "read",
        StepKind::Edit => "edit",
        StepKind::Delete => "delete",
        StepKind::Move => "move",
        StepKind::Search => "search",
        StepKind::Run => "run",
        StepKind::Think => "think",
        StepKind::Fetch => "fetch",
        StepKind::Other => "other",
    }
}

fn kind_of(name: &str) -> StepKind {
    match name {
        "read" => StepKind::Read,
        "edit" => StepKind::Edit,
        "delete" => StepKind::Delete,
        "move" => StepKind::Move,
        "search" => StepKind::Search,
        "run" => StepKind::Run,
        "think" => StepKind::Think,
        "fetch" => StepKind::Fetch,
        _ => StepKind::Other,
    }
}

fn status_name(status: Status) -> &'static str {
    match status {
        Status::Pending => "pending",
        Status::Running => "running",
        Status::Done => "done",
        Status::Failed => "failed",
    }
}

fn status_of(name: &str) -> Status {
    match name {
        "pending" => Status::Pending,
        "running" => Status::Running,
        "done" => Status::Done,
        _ => Status::Failed,
    }
}

pub struct JsonChats {
    dir: PathBuf,
}

impl JsonChats {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn config() -> io::Result<Self> {
        Ok(Self::new(crate::store::config_dir()?.join("chats")))
    }

    // How many chats a workspace keeps, by their files, none read.
    pub fn count(&self, workspace: Uuid) -> io::Result<usize> {
        let entries = match std::fs::read_dir(self.folder(workspace)) {
            Ok(entries) => entries,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(0),
            Err(err) => return Err(err),
        };
        let mut count = 0;
        for entry in entries {
            if is_chat(&entry?.path()) {
                count += 1;
            }
        }
        Ok(count)
    }

    // The chats of a removed workspace go with it.
    pub fn forget(&self, workspace: Uuid) -> io::Result<()> {
        gone(std::fs::remove_dir_all(self.folder(workspace)))
    }

    fn folder(&self, workspace: Uuid) -> PathBuf {
        self.dir.join(workspace.to_string())
    }

    fn path(&self, workspace: Uuid, id: u64) -> PathBuf {
        self.folder(workspace).join(format!("{id}.json"))
    }

    fn draft(&self, workspace: Uuid, id: u64) -> PathBuf {
        self.folder(workspace).join(format!("{id}.draft.json"))
    }

    fn images(&self, workspace: Uuid, id: u64) -> PathBuf {
        self.folder(workspace).join(id.to_string())
    }
}

impl ChatStore for JsonChats {
    // A file that no longer reads is left where it is, out of the list.
    fn load(&self, workspace: Uuid) -> io::Result<Vec<Chat>> {
        let dir = self.folder(workspace);
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err) => return Err(err),
        };
        let mut chats = Vec::new();
        for entry in entries {
            let path = entry?.path();
            if !is_chat(&path) {
                continue;
            }
            if let Ok(mut chat) = read(&path) {
                // A draft that no longer reads is only lost words.
                if let Ok(draft) = read_draft(&self.draft(workspace, chat.id())) {
                    chat.set_draft(draft);
                }
                chats.push(chat);
            }
        }
        Ok(chats)
    }

    fn save(&self, workspace: Uuid, chat: &Chat) -> io::Result<()> {
        let path = self.path(workspace, chat.id());
        let text = serde_json::to_string_pretty(&File::from(chat)).map_err(io::Error::other)?;
        std::fs::create_dir_all(self.folder(workspace))?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, path)
    }

    fn remove(&self, workspace: Uuid, id: u64) -> io::Result<()> {
        gone(std::fs::remove_file(self.path(workspace, id)))?;
        gone(std::fs::remove_file(self.draft(workspace, id)))?;
        gone(std::fs::remove_dir_all(self.images(workspace, id)))
    }

    // Numbered in the order they come: 1.png, 2.jpg…
    fn keep_image(&self, workspace: Uuid, id: u64, bytes: &[u8], ext: &str) -> io::Result<PathBuf> {
        let dir = self.images(workspace, id);
        std::fs::create_dir_all(&dir)?;
        let next = std::fs::read_dir(&dir)?
            .filter_map(|entry| {
                let name = entry.ok()?.file_name();
                let stem = Path::new(&name).file_stem()?.to_str()?.to_owned();
                stem.parse::<u64>().ok()
            })
            .max()
            .unwrap_or(0)
            + 1;
        let path = dir.join(format!("{next}.{}", ext.to_lowercase()));
        let tmp = dir.join(format!("{next}.tmp"));
        std::fs::write(&tmp, bytes)?;
        std::fs::rename(tmp, &path)?;
        Ok(path)
    }

    fn save_draft(&self, workspace: Uuid, id: u64, draft: &Draft) -> io::Result<()> {
        let path = self.draft(workspace, id);
        if draft.is_empty() {
            return gone(std::fs::remove_file(path));
        }
        let kept = KeptDraft {
            text: draft.text.clone(),
            images: draft.images.clone(),
        };
        let text = serde_json::to_string_pretty(&kept).map_err(io::Error::other)?;
        std::fs::create_dir_all(self.folder(workspace))?;
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(tmp, path)
    }

    // Only an image kept for this chat, in its own folder, ever goes.
    fn remove_image(&self, workspace: Uuid, id: u64, path: &Path) -> io::Result<()> {
        if path.parent() != Some(self.images(workspace, id).as_path()) {
            return Ok(());
        }
        gone(std::fs::remove_file(path))
    }
}

// A chat's own file, `3.json`, not its draft beside it.
fn is_chat(path: &Path) -> bool {
    let draft = path
        .file_name()
        .is_some_and(|name| name.to_string_lossy().ends_with(".draft.json"));
    !draft && path.extension().is_some_and(|ext| ext == "json")
}

// A chat's draft, as kept beside it.
fn read_draft(path: &Path) -> io::Result<Draft> {
    let text = std::fs::read_to_string(path)?;
    let kept: KeptDraft = serde_json::from_str(&text).map_err(io::Error::other)?;
    Ok(Draft {
        text: kept.text,
        images: kept.images,
    })
}

// What is already gone needs no removing.
fn gone(done: io::Result<()>) -> io::Result<()> {
    match done {
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

fn read(path: &Path) -> io::Result<Chat> {
    let text = std::fs::read_to_string(path)?;
    let file: File = serde_json::from_str(&text).map_err(|err| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{}: {err}", path.display()),
        )
    })?;
    Ok(file.into())
}
