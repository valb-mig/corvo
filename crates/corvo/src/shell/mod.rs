use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use corvo_domain::keymap::Command as Run;
use corvo_domain::server::Registry;
use corvo_domain::{Anatomy, Chats, Share, Status, Uuid, Workbench, Workspaces, agents};
use corvo_fs::{JsonChats, JsonOptions};
use corvo_git::GitCli;
use corvo_lsp::Hub;
use corvo_ui::notice;
use futures::StreamExt as _;
use gpui_kit::assets::IconName as Glyph;
use gpui_kit::component::command::CommandState;
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Subscription, Window,
};

use crate::agents::Agents;
use crate::palette::{Listed, Search};
use crate::pane::chats::ChatWindow;
use crate::pane::code::Code;
use crate::pane::dock::{Dock, Project};
use crate::pane::files::Files;
use crate::pane::finds::Finds;
use crate::pane::git::GitWindow;
use crate::pane::hidden::Hidden;
use crate::pane::missing::Missing;
use crate::pane::overview::Overview;
use crate::pane::scripts::Scripts;
use crate::pane::stack::Stack;
use crate::pane::terminals::Terminals;
use crate::repos::Repos;

mod events;
mod palettes;
mod project;
mod render;
mod windows;

// How often git is read again while the window is in front, for what the agent or a terminal
// changed.
const POLL: Duration = Duration::from_secs(3);

// What the panel of the code shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Files,
    Search,
}

pub struct Shell {
    focus: FocusHandle,
    spaces: Entity<Workspaces>,
    id: Uuid,
    bench: Entity<Workbench>,
    hub: Entity<Hub>,
    // The open files, over the home while shown, with the file tree beside them, the active
    // file's outline nested under its row.
    code: Entity<Code>,
    files: Entity<Files>,
    // The search through the project's files, which takes turns with the file tree in the
    // code's panel.
    finds: Entity<Finds>,
    side: Side,
    home: Entity<Overview>,
    hidden: Entity<Hidden>,
    hiding: bool,
    // The languages of each project looked over, and the panel listing those of the project in
    // front.
    tongues: HashMap<PathBuf, Vec<Share>>,
    // What each project is made of past its languages, read with them.
    anatomies: HashMap<PathBuf, Anatomy>,
    stack: Entity<Stack>,
    stacking: bool,
    // The language servers the code asked for and did not find, listed under the alert at the
    // right end of the status bar, each with a way to install it.
    missing: Entity<Missing>,
    lacking: bool,
    // The chats of the workspace: the agent bar always over the content, and the chat window,
    // which takes turns with the code over the home.
    agents: Entity<Agents>,
    dock: Entity<Dock>,
    chats: Entity<ChatWindow>,
    chatting: bool,
    // The repositories of the linked projects, and the git window, which also takes turns with
    // the code over the home.
    repos: Entity<Repos>,
    git: Entity<GitWindow>,
    gitting: bool,
    // The terminals of the workspace, in a window that takes turns with the others over the home,
    // and the scripts of every project linked, which the status bar runs in them.
    terminals: Entity<Terminals>,
    terming: bool,
    scripts: Entity<Scripts>,
    scripting: bool,
    // The palette of the window in front, what had the keys before it opened, and the files of
    // each project for the code's palette, walked the first time it is asked.
    palette: Entity<CommandState>,
    paletting: bool,
    // The palette open is corvo's own, ctrl-shift-p's, over whatever is in front.
    commanding: bool,
    before: Option<FocusHandle>,
    index: HashMap<PathBuf, Rc<Vec<Listed>>>,
    search: Search,
    // The files of every project linked, for the home's palette, with the projects walked.
    home_files: Option<(Vec<PathBuf>, Rc<Vec<Listed>>)>,
    home_search: Search,
    // The panel floating on the right of the code, with the file tree: opened and closed with
    // ctrl-b or the button of the window's bar.
    panel: bool,
    _subs: Vec<Subscription>,
}

impl Shell {
    pub fn new(
        spaces: Entity<Workspaces>,
        id: Uuid,
        mut bench: Workbench,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // The home comes back as it was left.
        if let Some(space) = spaces.read(cx).get(id) {
            bench.restore(space.projects(), space.home());
        }
        let root = bench.atlas().root().map(Path::to_path_buf);
        let registry = Registry::default();
        let (hub, mut notes) = Hub::new(registry.clone());
        let hub = cx.new(|_| hub);
        let bench = cx.new(|_| bench);
        let repos = cx.new(|_| Repos::new(Arc::new(GitCli)));
        let home = cx.new(|cx| Overview::new(bench.clone(), repos.clone(), cx));
        let code =
            cx.new(|cx| Code::new(bench.clone(), hub.clone(), home.clone(), repos.clone(), cx));
        let files = cx.new(|cx| Files::new(bench.clone(), repos.clone(), window, cx));
        let finds = cx.new(|cx| Finds::new(bench.clone(), code.clone(), window, cx));
        let git = cx.new(|cx| GitWindow::new(repos.clone(), window, cx));
        let hidden = cx.new(|_| Hidden::new(bench.clone(), home.clone()));
        let stack = cx.new(|_| Stack::default());
        let missing = cx.new(|_| Missing::default());

        let (chat_list, trouble) = load_chats(id);
        let (agent_hub, mut agent_events) = corvo_agent::Hub::hiding(agents(), crate::fonts::own());
        let store = Box::new(option_store());
        let agents = cx.new(|_| Agents::new(agent_hub, chat_list, store));
        git.update(cx, |git, cx| git.set_agents(agents.clone(), cx));
        let project = focused(bench.clone(), spaces.clone(), id);
        let name = spaces
            .read(cx)
            .get(id)
            .map(|space| space.name().to_owned())
            .unwrap_or_default();
        // The agent is started while the dev looks around, so the first chat only waits on its
        // session.
        let start = project(cx);
        agents.read(cx).warm(&start);
        let dock = cx.new(|cx| Dock::new(agents.clone(), project.clone(), window, cx));
        let chats = cx.new(|cx| ChatWindow::new(agents.clone(), project.clone(), name.into(), cx));
        let terminals = cx.new(|cx| Terminals::new(project, cx));
        let scripts = cx.new(|_| Scripts::default());
        let palette = cx.new(|cx| CommandState::new(window, cx));
        if let Some(trouble) = trouble {
            notice::error(trouble, window, cx);
        }
        cx.spawn_in(window, async move |this, cx| {
            while let Some(event) = agent_events.next().await {
                // A step done or a reply that ended may have changed files.
                let touched = match &event {
                    corvo_agent::Event::Ended { .. } => true,
                    corvo_agent::Event::Step { patch, .. } => patch.status == Some(Status::Done),
                    _ => false,
                };
                let alive = this.update(cx, |shell, cx| {
                    shell
                        .agents
                        .update(cx, |agents, cx| agents.apply(event, cx));
                    if touched {
                        shell.repos.update(cx, |repos, cx| repos.refresh(cx));
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();

        let subs = vec![
            cx.subscribe_in(&agents, window, Self::on_agents),
            cx.subscribe_in(&dock, window, Self::on_dock),
            cx.subscribe_in(&files, window, Self::on_files),
            cx.subscribe_in(&finds, window, Self::on_finds),
            cx.subscribe_in(&code, window, Self::on_code),
            cx.subscribe_in(&home, window, Self::on_home),
            cx.subscribe_in(&git, window, Self::on_git),
            cx.subscribe_in(&chats, window, Self::on_chats),
            cx.subscribe_in(&scripts, window, Self::on_scripts),
            cx.subscribe_in(&missing, window, Self::on_missing),
            // What had the keys went away, as a field of the git window when its screen changes or
            // a dialog closes: they go back to the window in front, where its own keys reach it.
            cx.on_focus_lost(window, |this, window, cx| this.rest(window, cx)),
            // The terminal window's bar counts its terminals, and so does the status bar.
            cx.observe(&terminals, |_, _, cx| cx.notify()),
            // The chat window's bar counts its chats.
            cx.observe(&chats, |_, _, cx| cx.notify()),
            cx.subscribe(&repos, Self::on_moved),
            // The status bar shows the branch, and the home colors what changed.
            cx.observe(&repos, |this, _, cx| {
                this.home.update(cx, |_, cx| cx.notify());
                cx.notify();
            }),
            // Back in front, git may have moved on.
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    this.repos.update(cx, |repos, cx| repos.refresh(cx));
                }
            }),
            // The status bar counts what the home hides.
            cx.observe(&home, |_, _, cx| cx.notify()),
            // The code comes over the home, or goes; it takes the place of the chat and git
            // windows.
            cx.observe(&code, |this, code, cx| {
                if code.read(cx).is_shown() {
                    if this.chatting {
                        this.chatting = false;
                        this.dock
                            .update(cx, |dock, cx| dock.set_chatting(false, cx));
                    }
                    this.gitting = false;
                    this.terming = false;
                }
                cx.notify();
            }),
        ];

        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL).await;
                let alive = this.update_in(cx, |shell, window, cx| {
                    if !window.is_window_active() {
                        return;
                    }
                    shell.repos.update(cx, |repos, cx| repos.refresh(cx));
                    // A server installed meanwhile, as from its terminal, leaves the alert.
                    shell.recheck(cx);
                    // The patch shown may have changed with the file, its change still the same.
                    if shell.gitting {
                        shell.git.update(cx, |git, cx| git.reread(cx));
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();

        cx.spawn_in(window, async move |this, cx| {
            while let Some(note) = notes.next().await {
                let alive = this.update_in(cx, |shell, window, cx| shell.on_note(note, window, cx));
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();

        // The keys start on the home, so Space held moves its graph; the window's own keys still
        // reach the window around it.
        let focus = cx.focus_handle();
        home.update(cx, |home, cx| home.focus(window, cx));

        let mut shell = Self {
            focus,
            spaces,
            id,
            bench,
            hub,
            code,
            files,
            finds,
            side: Side::Files,
            home,
            hidden,
            hiding: false,
            tongues: HashMap::new(),
            anatomies: HashMap::new(),
            stack,
            stacking: false,
            missing,
            lacking: false,
            agents,
            dock,
            chats,
            chatting: false,
            repos,
            git,
            gitting: false,
            terminals,
            terming: false,
            scripts,
            scripting: false,
            palette,
            paletting: false,
            commanding: false,
            before: None,
            index: HashMap::new(),
            search: Search::default(),
            home_files: None,
            home_search: Search::default(),
            panel: false,
            _subs: subs,
        };
        let first = root.or_else(|| shell.linked(cx).into_iter().next());
        shell.show(first, window, cx);
        shell
    }

    pub fn bench(&self) -> &Entity<Workbench> {
        &self.bench
    }

    // What runs in front of a shell, by terminal: the name of the terminal and of the program.
    pub fn running(&self, cx: &App) -> Vec<(String, String)> {
        self.terminals.read(cx).running()
    }

    fn linked(&self, cx: &App) -> Vec<PathBuf> {
        self.spaces
            .read(cx)
            .get(self.id)
            .map(|space| space.projects().to_vec())
            .unwrap_or_default()
    }
}

// What each agent offered last, kept between runs.
fn option_store() -> JsonOptions {
    JsonOptions::config()
        .unwrap_or_else(|_| JsonOptions::new(std::env::temp_dir().join("corvo-agents.json")))
}

// The chats kept for the workspace; ones that do not read leave it with none, and say why.
fn load_chats(workspace: Uuid) -> (Chats, Option<String>) {
    let store = || {
        JsonChats::config()
            .unwrap_or_else(|_| JsonChats::new(std::env::temp_dir().join("corvo-chats")))
    };
    match Chats::load(workspace, Box::new(store())) {
        Ok(chats) => (chats, None),
        Err(err) => (
            Chats::empty(workspace, Box::new(store())),
            Some(format!("chats: {err}")),
        ),
    }
}

// The folder a new chat works in: the project in front, or the first one of the workspace.
fn focused(bench: Entity<Workbench>, spaces: Entity<Workspaces>, id: Uuid) -> Project {
    Rc::new(move |cx: &App| {
        bench
            .read(cx)
            .project()
            .map(Path::to_path_buf)
            .or_else(|| {
                spaces
                    .read(cx)
                    .get(id)
                    .and_then(|space| space.projects().first().cloned())
            })
            .or_else(std::env::home_dir)
            .unwrap_or_else(std::env::temp_dir)
    })
}

// A project by its folder's name.
pub(crate) fn name_of(project: &Path) -> String {
    project
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| project.display().to_string())
}

// What the shell asks of the window around it.
pub enum Event {
    // Leave this workspace for another one.
    Switch(Uuid),
    // Leave it for the list of workspaces.
    Workspaces,
}

impl EventEmitter<Event> for Shell {}

// A window that comes over the home, or the home itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Front {
    Home,
    Code,
    Chat,
    Git,
    Terminal,
}

impl Front {
    pub const ALL: [Front; 5] = [
        Front::Home,
        Front::Code,
        Front::Chat,
        Front::Git,
        Front::Terminal,
    ];

    pub fn glyph(self) -> Glyph {
        match self {
            Front::Home => Glyph::House,
            Front::Code => Glyph::Code,
            Front::Chat => Glyph::MessageSquare,
            Front::Git => Glyph::GitBranch,
            Front::Terminal => Glyph::Terminal,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Front::Home => "Home",
            Front::Code => "Code",
            Front::Chat => "Chat",
            Front::Git => "Git",
            Front::Terminal => "Terminal",
        }
    }

    // The command that brings it in front, for its keys.
    pub fn command(self) -> Option<Run> {
        match self {
            Front::Home => None,
            Front::Code => Some(Run::ShowCode),
            Front::Chat => Some(Run::ShowChat),
            Front::Git => Some(Run::ShowGit),
            Front::Terminal => Some(Run::ShowTerminal),
        }
    }
}
