use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Chat {
    id: u64,
    title: String,
    agent: String,
    project: PathBuf,
    archived: bool,
    created: u64,
    updated: u64,
    entries: Vec<Entry>,
    session: Option<String>,
    draft: Draft,
    queued: Vec<Message>,
    parent: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    pub text: String,
    pub images: Vec<PathBuf>,
}

impl Draft {
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty() && self.images.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    You(Message),
    Reply(Reply),
    Switch(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Message {
    pub text: String,
    pub images: Vec<PathBuf>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    agent: String,
    parts: Vec<Part>,
    started: u64,
    end: Option<End>,
    secs: u64,
    unasked: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Text(String),
    Step(Step),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Run<'a> {
    Text(usize, &'a str),
    Steps(usize, Vec<&'a Step>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    Done,
    Stopped,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    id: String,
    kind: StepKind,
    title: String,
    target: Option<String>,
    status: Status,
    diffs: Vec<Diff>,
    output: String,
    ask: Option<Ask>,
    background: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind {
    Read,
    Edit,
    Delete,
    Move,
    Search,
    Run,
    Think,
    Fetch,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pending,
    Running,
    Done,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diff {
    pub path: PathBuf,
    pub old: Option<String>,
    pub new: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub id: u64,
    pub options: Vec<Answer>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub id: String,
    pub name: String,
    pub allow: bool,
}

const TITLE: usize = 40;

const IMAGES: [(&str, &str); 5] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
];

pub fn image_mime(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_lowercase();
    IMAGES
        .iter()
        .find(|(known, _)| *known == ext)
        .map(|(_, mime)| *mime)
}

impl Message {
    pub fn new(text: impl Into<String>, images: Vec<PathBuf>) -> Self {
        Self {
            text: text.into(),
            images,
        }
    }

    pub fn plain(&self) -> String {
        if self.images.is_empty() {
            return self.text.clone();
        }
        let mut out = self.text.clone();
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str("Images attached, read them from disk:");
        for image in &self.images {
            out.push_str(&format!("\n- {}", image.display()));
        }
        out
    }
}

impl Chat {
    pub fn new(id: u64, agent: impl Into<String>, project: impl Into<PathBuf>, now: u64) -> Self {
        Self {
            id,
            title: "New chat".to_owned(),
            agent: agent.into(),
            project: project.into(),
            archived: false,
            created: now,
            updated: now,
            entries: Vec::new(),
            session: None,
            draft: Draft::default(),
            queued: Vec::new(),
            parent: None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn kept(
        id: u64,
        title: String,
        agent: String,
        project: PathBuf,
        archived: bool,
        created: u64,
        updated: u64,
        entries: Vec<Entry>,
        session: Option<String>,
    ) -> Self {
        Self {
            id,
            title,
            agent,
            project,
            archived,
            created,
            updated,
            entries,
            session,
            draft: Draft::default(),
            queued: Vec::new(),
            parent: None,
        }
    }

    pub fn under(mut self, parent: Option<u64>) -> Self {
        self.parent = parent;
        self
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn parent(&self) -> Option<u64> {
        self.parent
    }

    pub fn draft(&self) -> &Draft {
        &self.draft
    }

    pub fn set_draft(&mut self, draft: Draft) {
        self.draft = draft;
    }

    pub fn queue(&mut self, message: Message) {
        self.queued.push(message);
    }

    pub fn queued(&self) -> &[Message] {
        &self.queued
    }

    pub fn take_queued(&mut self) -> Option<Message> {
        if self.queued.is_empty() {
            return None;
        }
        let queued = std::mem::take(&mut self.queued);
        let text = queued
            .iter()
            .map(|message| message.text.trim())
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        let images = queued
            .into_iter()
            .flat_map(|message| message.images)
            .collect();
        Some(Message::new(text, images))
    }

    pub fn unqueue_last(&mut self) -> Option<Message> {
        self.queued.pop()
    }

    pub fn remove_queued(&mut self, ix: usize) -> Option<Message> {
        (ix < self.queued.len()).then(|| self.queued.remove(ix))
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn agent(&self) -> &str {
        &self.agent
    }

    pub fn project(&self) -> &Path {
        &self.project
    }

    pub fn is_archived(&self) -> bool {
        self.archived
    }

    pub fn is_side(&self) -> bool {
        self.parent.is_some()
    }

    pub fn created(&self) -> u64 {
        self.created
    }

    pub fn updated(&self) -> u64 {
        self.updated
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn session(&self) -> Option<&str> {
        self.session.as_deref()
    }

    pub fn set_session(&mut self, session: Option<String>) {
        self.session = session;
    }

    pub fn rename(&mut self, title: &str) {
        let title = title.trim();
        if !title.is_empty() {
            self.title = title.to_owned();
        }
    }

    pub fn archive(&mut self, archived: bool) {
        self.archived = archived;
    }

    pub fn turns(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| matches!(entry, Entry::You(_)))
            .count()
    }

    pub fn ask(&mut self, text: &str, now: u64) {
        self.ask_with(text, Vec::new(), now);
    }

    pub fn ask_with(&mut self, text: &str, images: Vec<PathBuf>, now: u64) {
        if self.turns() == 0 {
            self.title = match (text.trim().is_empty(), images.len()) {
                (false, _) => title(text),
                (true, 1) => "Image".to_owned(),
                (true, _) => "Images".to_owned(),
            };
        }
        self.entries
            .push(Entry::You(Message::new(text.trim(), images)));
        self.entries
            .push(Entry::Reply(Reply::new(self.agent.clone(), now)));
        self.updated = now;
    }

    pub fn switch(&mut self, agent: &str) {
        if self.agent == agent {
            return;
        }
        self.agent = agent.to_owned();
        self.session = None;
        if self.turns() == 0 {
            return;
        }
        if matches!(self.entries.last(), Some(Entry::Switch(_))) {
            self.entries.pop();
        }
        self.entries.push(Entry::Switch(agent.to_owned()));
    }

    pub fn last_reply(&self) -> Option<&Reply> {
        self.entries.iter().rev().find_map(|entry| match entry {
            Entry::Reply(reply) => Some(reply),
            _ => None,
        })
    }

    pub fn last_ask(&self) -> Option<&Message> {
        self.entries.iter().rev().find_map(|entry| match entry {
            Entry::You(message) => Some(message),
            _ => None,
        })
    }

    pub fn resume(&mut self, now: u64) {
        if self.is_working() {
            return;
        }
        let mut reply = Reply::new(self.agent.clone(), now);
        reply.unasked = true;
        self.entries.push(Entry::Reply(reply));
        self.updated = now;
    }

    pub fn step(&self, id: &str) -> Option<&Step> {
        self.entries.iter().rev().find_map(|entry| match entry {
            Entry::Reply(reply) => reply.steps().find(|step| step.id == id),
            _ => None,
        })
    }

    pub fn step_mut(&mut self, id: &str) -> Option<&mut Step> {
        self.entries.iter_mut().rev().find_map(|entry| match entry {
            Entry::Reply(reply) => reply.step_mut(id),
            _ => None,
        })
    }

    pub fn background(&self) -> impl Iterator<Item = &Step> {
        self.entries
            .iter()
            .filter_map(|entry| match entry {
                Entry::Reply(reply) => Some(reply),
                _ => None,
            })
            .flat_map(Reply::steps)
            .filter(|step| step.in_background())
    }

    pub fn forget_background(&mut self) {
        for entry in &mut self.entries {
            if let Entry::Reply(reply) = entry {
                for part in &mut reply.parts {
                    if let Part::Step(step) = part {
                        step.background = false;
                    }
                }
            }
        }
    }

    pub fn reply_mut(&mut self) -> Option<&mut Reply> {
        match self.entries.last_mut() {
            Some(Entry::Reply(reply)) if reply.end.is_none() => Some(reply),
            _ => None,
        }
    }

    pub fn is_working(&self) -> bool {
        matches!(self.entries.last(), Some(Entry::Reply(reply)) if reply.end.is_none())
    }

    pub fn is_waiting(&self) -> bool {
        self.last_reply()
            .is_some_and(|reply| reply.end.is_none() && reply.asking().is_some())
    }

    pub fn end(&mut self, end: End, now: u64) {
        if self
            .reply_mut()
            .is_some_and(|reply| reply.unasked && reply.runs().is_empty())
        {
            self.entries.pop();
            return;
        }
        if let Some(reply) = self.reply_mut() {
            reply.secs = now.saturating_sub(reply.started);
            reply.end = Some(end);
            for part in &mut reply.parts {
                if let Part::Step(step) = part {
                    step.ask = None;
                }
            }
        }
        self.updated = now;
    }

    pub fn settle(&mut self) {
        self.forget_background();
        if let Some(reply) = self.reply_mut() {
            reply.end = Some(End::Stopped);
            for part in &mut reply.parts {
                if let Part::Step(step) = part {
                    step.ask = None;
                    if matches!(step.status, Status::Pending | Status::Running) {
                        step.status = Status::Failed;
                    }
                }
            }
        }
    }

    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        query.is_empty() || self.title.to_lowercase().contains(&query) || self.hit(&query).is_some()
    }

    pub fn snippet(&self, query: &str) -> Option<(String, usize)> {
        let query = query.trim().to_lowercase();
        if query.is_empty() || self.title.to_lowercase().contains(&query) {
            return None;
        }
        let text = self.hit(&query)?;
        let lower = text.to_lowercase();
        let at = lower.find(&query)?;
        let start = lower[..at]
            .char_indices()
            .rev()
            .nth(15)
            .map_or(0, |(ix, _)| ix);
        let lead = if start > 0 { "…" } else { "" };
        let piece: String = text
            .get(start..)?
            .chars()
            .take(80)
            .map(|c| if c.is_whitespace() { ' ' } else { c })
            .collect();
        let offset = lead.chars().count() + lower[start..at].chars().count();
        Some((format!("{lead}{piece}"), offset))
    }

    fn hit(&self, query: &str) -> Option<&str> {
        self.entries.iter().find_map(|entry| match entry {
            Entry::You(message) if message.text.to_lowercase().contains(query) => {
                Some(message.text.as_str())
            }
            Entry::Reply(reply) => reply.parts.iter().find_map(|part| match part {
                Part::Text(text) if text.to_lowercase().contains(query) => Some(text.as_str()),
                _ => None,
            }),
            _ => None,
        })
    }

    pub fn transcript(&self) -> String {
        let mut out = String::new();
        for entry in &self.entries {
            match entry {
                Entry::You(message) => out.push_str(&format!("Dev: {}\n\n", message.plain())),
                Entry::Reply(reply) => {
                    let mut said = String::new();
                    for part in &reply.parts {
                        match part {
                            Part::Text(text) => said.push_str(text),
                            Part::Step(step) => said.push_str(&format!("\n[{}]\n", step.title)),
                        }
                    }
                    let said = said.trim();
                    if !said.is_empty() {
                        out.push_str(&format!("{}: {said}\n\n", reply.agent));
                    }
                }
                Entry::Switch(agent) => out.push_str(&format!("(switched to {agent})\n\n")),
            }
        }
        out
    }
}

impl Reply {
    pub fn new(agent: String, started: u64) -> Self {
        Self {
            agent,
            parts: Vec::new(),
            started,
            end: None,
            secs: 0,
            unasked: false,
        }
    }

    pub fn kept(
        agent: String,
        parts: Vec<Part>,
        started: u64,
        end: Option<End>,
        secs: u64,
        unasked: bool,
    ) -> Self {
        Self {
            agent,
            parts,
            started,
            end,
            secs,
            unasked,
        }
    }

    pub fn agent(&self) -> &str {
        &self.agent
    }

    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    pub fn started(&self) -> u64 {
        self.started
    }

    pub fn end(&self) -> Option<&End> {
        self.end.as_ref()
    }

    pub fn secs(&self) -> u64 {
        self.secs
    }

    pub fn is_unasked(&self) -> bool {
        self.unasked
    }

    pub fn text(&self) -> String {
        self.parts
            .iter()
            .filter_map(|part| match part {
                Part::Text(text) if !text.trim().is_empty() => Some(text.trim()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    pub fn say(&mut self, text: &str) {
        match self.parts.last_mut() {
            Some(Part::Text(last)) => last.push_str(text),
            _ => self.parts.push(Part::Text(text.to_owned())),
        }
    }

    pub fn step(&mut self, step: Step) {
        match self.step_mut(&step.id) {
            Some(known) => *known = step,
            None => self.parts.push(Part::Step(step)),
        }
    }

    pub fn step_mut(&mut self, id: &str) -> Option<&mut Step> {
        self.parts.iter_mut().find_map(|part| match part {
            Part::Step(step) if step.id == id => Some(step),
            _ => None,
        })
    }

    pub fn steps(&self) -> impl Iterator<Item = &Step> {
        self.parts.iter().filter_map(|part| match part {
            Part::Step(step) => Some(step),
            _ => None,
        })
    }

    pub fn runs(&self) -> Vec<Run<'_>> {
        let mut runs = Vec::new();
        for (ix, part) in self.parts.iter().enumerate() {
            match part {
                Part::Text(text) if text.trim().is_empty() => {}
                Part::Text(text) => runs.push(Run::Text(ix, text)),
                Part::Step(step) => match runs.last_mut() {
                    Some(Run::Steps(_, steps)) => steps.push(step),
                    _ => runs.push(Run::Steps(ix, vec![step])),
                },
            }
        }
        runs
    }

    pub fn asking(&self) -> Option<&Step> {
        self.steps().find(|step| step.ask.is_some())
    }

    pub fn current(&self) -> Option<&Step> {
        self.steps()
            .filter(|step| matches!(step.status, Status::Pending | Status::Running))
            .last()
            .or_else(|| self.steps().last())
    }

    pub fn changed(&self) -> usize {
        let mut files = BTreeSet::new();
        for step in self.steps() {
            if !matches!(
                step.kind,
                StepKind::Edit | StepKind::Delete | StepKind::Move
            ) {
                continue;
            }
            if step.status == Status::Failed {
                continue;
            }
            for diff in &step.diffs {
                files.insert(diff.path.display().to_string());
            }
            if step.diffs.is_empty()
                && let Some(target) = &step.target
            {
                files.insert(target.clone());
            }
        }
        files.len()
    }

    pub fn summary(&self) -> String {
        match &self.end {
            Some(End::Stopped) => "Stopped".to_owned(),
            Some(End::Failed(why)) => format!("Failed: {why}"),
            _ => match self.changed() {
                0 => "No files changed".to_owned(),
                1 => "1 file changed".to_owned(),
                n => format!("{n} files changed"),
            },
        }
    }
}

impl Step {
    pub fn new(id: impl Into<String>, kind: StepKind, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            kind,
            title: title.into(),
            target: None,
            status: Status::Pending,
            diffs: Vec::new(),
            output: String::new(),
            ask: None,
            background: false,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn kind(&self) -> StepKind {
        self.kind
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn target(&self) -> Option<&str> {
        self.target.as_deref()
    }

    pub fn status(&self) -> Status {
        self.status
    }

    pub fn diffs(&self) -> &[Diff] {
        &self.diffs
    }

    pub fn output(&self) -> &str {
        &self.output
    }

    pub fn ask(&self) -> Option<&Ask> {
        self.ask.as_ref()
    }

    pub fn in_background(&self) -> bool {
        self.background && self.status == Status::Done
    }

    pub fn set_kind(&mut self, kind: StepKind) {
        self.kind = kind;
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    pub fn set_target(&mut self, target: Option<String>) {
        self.target = target;
    }

    pub fn set_status(&mut self, status: Status) {
        self.status = status;
    }

    pub fn set_diffs(&mut self, diffs: Vec<Diff>) {
        self.diffs = diffs;
    }

    pub fn set_output(&mut self, output: impl Into<String>) {
        self.output = output.into();
    }

    pub fn set_ask(&mut self, ask: Option<Ask>) {
        self.ask = ask;
    }

    pub fn set_background(&mut self, background: bool) {
        self.background = background;
    }

    pub fn lines(&self) -> (usize, usize) {
        self.diffs.iter().fold((0, 0), |(add, del), diff| {
            let old = diff.old.as_deref().map_or(0, |old| old.lines().count());
            let new = diff.new.lines().count();
            let same = common(diff.old.as_deref().unwrap_or(""), &diff.new);
            (add + new - same, del + old - same)
        })
    }
}

fn common(old: &str, new: &str) -> usize {
    let old: Vec<&str> = old.lines().collect();
    let new: Vec<&str> = new.lines().collect();
    let head = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let tail = old[head..]
        .iter()
        .rev()
        .zip(new[head..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    head + tail
}

pub fn tally(steps: &[&Step]) -> Vec<String> {
    let mut kinds: Vec<StepKind> = Vec::new();
    for step in steps {
        if !kinds.contains(&step.kind) {
            kinds.push(step.kind);
        }
    }
    kinds
        .into_iter()
        .enumerate()
        .map(|(ix, kind)| {
            let of: Vec<&Step> = steps
                .iter()
                .copied()
                .filter(|step| step.kind == kind)
                .collect();
            let n = match kind {
                StepKind::Read | StepKind::Edit | StepKind::Delete | StepKind::Move => files(&of),
                _ => of.len(),
            };
            let clause = match kind {
                StepKind::Search if n == 1 => "searched once".to_owned(),
                StepKind::Search => format!("searched {n} times"),
                StepKind::Think if n == 1 => "thought".to_owned(),
                StepKind::Think => format!("thought {n} times"),
                _ => {
                    let (verb, one, many) = match kind {
                        StepKind::Run => ("ran", "command", "commands"),
                        StepKind::Read => ("read", "file", "files"),
                        StepKind::Edit => ("edited", "file", "files"),
                        StepKind::Delete => ("deleted", "file", "files"),
                        StepKind::Move => ("moved", "file", "files"),
                        StepKind::Fetch => ("fetched", "page", "pages"),
                        _ => ("used", "tool", "tools"),
                    };
                    format!("{verb} {n} {}", if n == 1 { one } else { many })
                }
            };
            if ix > 0 {
                return clause;
            }
            let mut chars = clause.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().chain(chars).collect())
                .unwrap_or_default()
        })
        .collect()
}

fn files(steps: &[&Step]) -> usize {
    let mut files = BTreeSet::new();
    let mut unnamed = 0;
    for step in steps {
        for diff in &step.diffs {
            files.insert(diff.path.display().to_string());
        }
        if !step.diffs.is_empty() {
            continue;
        }
        match &step.target {
            Some(target) => {
                files.insert(target.clone());
            }
            None => unnamed += 1,
        }
    }
    files.len() + unnamed
}

fn title(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= TITLE {
        return text;
    }
    let cut: String = text.chars().take(TITLE).collect();
    format!("{}…", cut.trim_end())
}

pub fn ago(then: u64, now: u64) -> String {
    let secs = now.saturating_sub(then);
    match secs {
        0..60 => "now".to_owned(),
        60..3600 => format!("{}m", secs / 60),
        3600..86_400 => format!("{}h", secs / 3600),
        86_400..604_800 => format!("{}d", secs / 86_400),
        _ => format!("{}w", secs / 604_800),
    }
}
