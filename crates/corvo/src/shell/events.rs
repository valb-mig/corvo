use std::path::Path;

use corvo_domain::{Over, Script};
use corvo_lsp::Note;
use corvo_ui::keys::Save;
use corvo_ui::notice;
use gpui_kit::{Context, Entity, Window};
use lsp_types::Position;

use crate::agents::{self, Agents};
use crate::pane::chats::{self, ChatWindow};
use crate::pane::code::{self, Code};
use crate::pane::dock::{self, Dock};
use crate::pane::files::{self, Files};
use crate::pane::finds::{self, Finds};
use crate::pane::git::{self, GitWindow};
use crate::pane::missing::{self, Missing};
use crate::pane::overview::{self, Overview};
use crate::pane::scripts::{self, Scripts};
use crate::repos::{self, Repos};

use super::Shell;

impl Shell {
    pub(super) fn on_finds(
        &mut self,
        _: &Entity<Finds>,
        event: &finds::Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let finds::Event::Open(path, range) = event;
        self.code.update(cx, |code, cx| {
            code.reveal_range(path, range.clone(), window, cx)
        });
    }

    // Files moved on disk: the home and the file tree read again the folders above them.
    pub(super) fn on_moved(
        &mut self,
        _: Entity<Repos>,
        event: &repos::Event,
        cx: &mut Context<Self>,
    ) {
        let repos::Event(moved) = event;
        self.home.update(cx, |home, cx| home.uncover(moved, cx));
        self.files.update(cx, |files, cx| files.refresh(cx));
        self.finds.update(cx, |finds, cx| finds.rerun(cx));
        self.read_scripts(cx);
        // The files listed for the palettes are walked again when next asked.
        self.index.clear();
        self.home_files = None;
        if self.scene.palette().is_some() {
            if self.over_home(cx) {
                self.walk(cx);
            } else {
                self.walk_home(cx);
            }
        }
    }

    // A script picked in the status bar runs in a terminal of its own, the terminal window
    // coming over the home to show it.
    pub(super) fn on_scripts(
        &mut self,
        _: &Entity<Scripts>,
        event: &scripts::Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            scripts::Event::Run(root, script) => {
                self.scripting = false;
                self.run_script(root, script, window, cx);
            }
        }
    }

    // An install picked under the alert runs in a terminal of its own, the terminal window coming
    // over the home for the dev to follow it and answer what it asks; a page opens in the
    // browser.
    pub(super) fn on_missing(
        &mut self,
        _: &Entity<Missing>,
        event: &missing::Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.lacking = false;
        match event {
            missing::Event::Run(name, line) => {
                self.terminals
                    .update(cx, |terminals, cx| terminals.exec(name, line, window, cx));
                self.show_terminal(window, cx);
            }
            missing::Event::Open(url) => cx.open_url(url),
        }
        cx.notify();
    }

    pub(super) fn run_script(
        &mut self,
        root: &Path,
        script: &Script,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.terminals
            .update(cx, |terminals, cx| terminals.run(script, root, window, cx));
        self.show_terminal(window, cx);
    }

    // An image sent in a chat opens in the code, in the chat window's place.
    pub(super) fn on_chats(
        &mut self,
        _: &Entity<ChatWindow>,
        event: &chats::Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            chats::Event::Open(path) => {
                self.close_chat(window, cx);
                self.code.update(cx, |code, cx| code.open(path, window, cx));
            }
        }
    }

    pub(super) fn on_git(
        &mut self,
        _: &Entity<GitWindow>,
        event: &git::Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            git::Event::Open(path) => {
                if self.scene.is(Over::Git) {
                    self.scene.clear();
                }
                self.code.update(cx, |code, cx| code.open(path, window, cx));
            }
            git::Event::Ask { project, prompt } => {
                let (project, prompt) = (project.clone(), prompt.clone());
                self.agents.update(cx, |agents, cx| {
                    // A chat of another folder is left as it is: the question goes to a new one.
                    // With nothing to ask, the chat only opens there, for the dev to write.
                    if prompt.is_empty()
                        || agents.active().is_none_or(|chat| chat.project() != project)
                    {
                        agents.new_chat(&project, cx);
                    }
                    if prompt.is_empty() {
                        agents.open(&project, cx);
                    } else {
                        agents.send(&prompt, &[], &project, cx);
                    }
                });
                if !self.scene.is(Over::Chat) {
                    self.toggle_chat(window, cx);
                }
            }
            git::Event::Chat(id) => {
                let id = *id;
                self.agents.update(cx, |agents, cx| agents.pick(id, cx));
                if !self.scene.is(Over::Chat) {
                    self.toggle_chat(window, cx);
                }
            }
            git::Event::Terminal(dir) => {
                let dir = dir.clone();
                self.terminals
                    .update(cx, |terminals, cx| terminals.open_in(&dir, window, cx));
                self.show_terminal(window, cx);
            }
        }
    }

    pub(super) fn on_agents(
        &mut self,
        _: &Entity<Agents>,
        note: &agents::Note,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match note {
            // The agent bar takes it back into its field.
            agents::Note::Unqueued { .. } => {}
            agents::Note::Missing { agent, hint } => {
                let label = if hint.contains(' ') && !hint.starts_with("Node") {
                    "Copy command"
                } else {
                    "Copy"
                };
                notice::warn_with_copy(
                    format!("{agent} not found. Install: {hint}"),
                    label,
                    hint.clone(),
                    window,
                    cx,
                );
            }
            agents::Note::Notice(message) => notice::warn(message.clone(), window, cx),
        }
    }

    pub(super) fn on_dock(
        &mut self,
        _: &Entity<Dock>,
        event: &dock::Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            dock::Event::Chat => self.toggle_chat(window, cx),
        }
    }

    pub(super) fn on_files(
        &mut self,
        _: &Entity<Files>,
        event: &files::Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            files::Event::Pick(path) => {
                self.code.update(cx, |code, cx| code.open(path, window, cx));
            }
            files::Event::Jump(path, line, column) => {
                let at = Position::new(*line, *column);
                self.code
                    .update(cx, |code, cx| code.reveal(path, Some(at), window, cx));
            }
            files::Event::Made(path) => {
                self.code.update(cx, |code, cx| code.open(path, window, cx));
            }
            files::Event::Renamed(renamed) => {
                self.code
                    .update(cx, |code, cx| code.moved(&renamed.tabs, window, cx));
            }
            files::Event::Trashed(closed) => {
                self.code
                    .update(cx, |code, cx| code.forget(closed, window, cx));
            }
            files::Event::Terminal(dir) => {
                self.terminals
                    .update(cx, |terminals, cx| terminals.open_in(dir, window, cx));
                self.show_terminal(window, cx);
            }
        }
    }

    pub(super) fn on_home(
        &mut self,
        _: &Entity<Overview>,
        event: &overview::Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            // The file tree and the status bar follow the project of the card clicked.
            overview::Event::Picked(project) => self.pick(project.clone(), window, cx),
            overview::Event::Link => self.browse(window, cx),
            overview::Event::Unlink(path) => self.unlink(path, window, cx),
            overview::Event::Arranged => self.arrange(window, cx),
            overview::Event::Open(path) => {
                self.code.update(cx, |code, cx| code.open(path, window, cx));
            }
            overview::Event::Terminal(dir) => {
                self.terminals
                    .update(cx, |terminals, cx| terminals.open_in(dir, window, cx));
                self.show_terminal(window, cx);
            }
        }
    }

    pub(super) fn on_code(
        &mut self,
        _: &Entity<Code>,
        event: &code::Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            code::Event::Active(path) => {
                let owner = self
                    .spaces
                    .read(cx)
                    .get(self.id)
                    .and_then(|space| space.owner(path))
                    .map(Path::to_path_buf);
                if owner.is_some() && owner.as_deref() != self.bench.read(cx).project() {
                    self.show(owner, window, cx);
                }
                let line = self.code.read(cx).line(path, cx);
                self.files.update(cx, |files, cx| {
                    files.follow(Some(path), line, window, cx);
                    files.reveal(path, window, cx);
                });
            }
            code::Event::Saved(path) => {
                self.files
                    .update(cx, |files, cx| files.saved(path, window, cx));
                self.finds.update(cx, |finds, cx| finds.rerun(cx));
                self.repos.update(cx, |repos, cx| repos.refresh(cx));
            }
            code::Event::Cursor(path, line) => {
                self.files
                    .update(cx, |files, cx| files.cursor(path, *line, cx));
            }
            // The outline has no file left, the file tree opens to pick another, and the keys go
            // back to the window.
            code::Event::Emptied => {
                self.files
                    .update(cx, |files, cx| files.follow(None, None, window, cx));
                self.set_panel(true, cx);
                self.rest(window, cx);
            }
            // The keys go back to the window, not to the editor gone.
            code::Event::Dismissed => self.rest(window, cx),
        }
    }

    pub(super) fn on_note(&mut self, note: Note, window: &mut Window, cx: &mut Context<Self>) {
        match note {
            Note::Diagnostics(path, items) => {
                self.code
                    .update(cx, |code, cx| code.diagnose(&path, items, cx));
            }
            // Listed under the alert of the status bar rather than said over the code.
            Note::Missing { server, hint } => {
                self.missing
                    .update(cx, |missing, cx| missing.add(server, &hint, cx));
                cx.notify();
            }
            Note::Failed { server, message } => {
                notice::error(format!("{server}: {message}"), window, cx);
            }
            Note::Exited { server, root } => {
                self.hub.update(cx, |hub, _| hub.exited(&server, &root));
                notice::warn(format!("{server} stopped"), window, cx);
            }
        }
    }

    pub(super) fn save(&mut self, _: &Save, window: &mut Window, cx: &mut Context<Self>) {
        self.code.update(cx, |code, cx| code.save(window, cx));
    }
}
