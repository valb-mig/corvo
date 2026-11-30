use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use corvo_domain::keymap::{Command as Run, Keymap};
use corvo_domain::server::Registry;
use corvo_domain::{
    Anatomy, Chats, Script, Share, Status, Uuid, Workbench, Workspaces, agents, anatomy, languages,
    scripts,
};
use corvo_fs::{JsonChats, JsonOptions, LocalFs};
use corvo_git::GitCli;
use corvo_lsp::{Hub, Note};
use corvo_ui::drawer::{self, Drawer};
use corvo_ui::framework_icon::{self, FrameworkIcon};
use corvo_ui::keys::{
    Dismiss, FindInFiles, GitBranches, GitChanges, GitConflicts, GitHistory, GitNextRepo,
    GitPreviousRepo, GitStash, GitWorktrees, OpenCommands, OpenPalette, Save, ShowChat, ShowCode,
    ShowGit, ShowTerminal, TogglePanel,
};
use corvo_ui::language_icon::LanguageIcon;
use corvo_ui::statusbar::{Action, Popup, StatusBar};
use corvo_ui::window_bar::{PaletteField, WindowBar};
use corvo_ui::{motion, notice};
use futures::StreamExt as _;
use gpui_kit::assets::IconName as Glyph;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnimationExt as _, AnyElement, AnyView, App, AppContext as _, Context, ElementId, Entity,
    EventEmitter, FocusHandle, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, PathPromptOptions, Render, StyleRefinement, Styled as _, Subscription,
    WeakEntity, Window, div, px,
};
use lsp_types::Position;

use crate::agents::{self, Agents};
use crate::home::tilde;
use crate::palette::{self, Listed, Offer, Search};
use crate::pane::chats::{self, ChatWindow};
use crate::pane::code::{self, Code};
use crate::pane::dock::{self, Dock, Project};
use crate::pane::files::{self, Files};
use crate::pane::finds::{self, Finds};
use crate::pane::git::{self, GitWindow, Tab as GitTab};
use crate::pane::hidden::Hidden;
use crate::pane::missing::{self, Missing};
use crate::pane::overview::{self, Overview};
use crate::pane::scripts::{self, Scripts};
use crate::pane::stack::Stack;
use crate::pane::terminals::Terminals;
use crate::repos::{self, Repos};

// How often git is read again while the window is in front, for what the agent or a terminal
// changed.
const POLL: Duration = Duration::from_secs(3);

// The room above and below a window over the home, and above its palette, under the bar.
const GAP: f32 = 32.;
const UNDER_BAR: f32 = 40.;
// How far a window rises into place as it opens, and its palette drops.
const RISE: f32 = 12.;
const DROP: f32 = 8.;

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

    // Puts a project in front with the projects linked charted again on the home, as after one
    // is linked or unlinked.
    fn show(&mut self, project: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        self.front(project, window, cx);
        self.chart(window, cx);
        self.read_scripts(cx);
    }

    // The project in front: the file tree, the status bar, the title bar and the repository of
    // the git window follow it.
    fn front(&mut self, project: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self
            .bench
            .update(cx, |bench, _| bench.show(project.as_deref()));
        if let (Err(err), Some(project)) = (shown, &project) {
            notice::error(format!("{}: {err}", project.display()), window, cx);
        }
        if let Some(project) = &project {
            self.git
                .update(cx, |git, cx| git.follow(project.clone(), cx));
        }
        self.rescope(cx);
        self.files.update(cx, |files, cx| files.refresh(cx));
        self.weigh(cx);
        cx.notify();
    }

    // A project picked, on the home or from the title bar, comes in front, unless it is there.
    fn pick(&mut self, project: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if self.bench.read(cx).project() != Some(project.as_path()) {
            self.front(Some(project), window, cx);
        }
    }

    // A project picked from the title bar: in front, and in sight on the home.
    pub(crate) fn pick_from_bar(
        &mut self,
        project: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.home
            .update(cx, |home, cx| home.look_at(&project, window, cx));
        self.pick(project, window, cx);
    }

    // The project in front, beside the workspace's name in the title bar; a click lists the
    // projects linked, a pick brings one in front, and more folders are linked from there.
    // The window in front, the home when none is over it.
    pub fn in_front(&self, cx: &App) -> Front {
        if self.code.read(cx).is_shown() {
            Front::Code
        } else if self.chatting {
            Front::Chat
        } else if self.gitting {
            Front::Git
        } else if self.terming {
            Front::Terminal
        } else {
            Front::Home
        }
    }

    // Brings a window in front, or the home with every window put away; one already in front
    // stays.
    pub(crate) fn bring(&mut self, front: Front, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_front(cx) == front {
            return;
        }
        match front {
            Front::Home => {
                if self.code.read(cx).is_shown() {
                    self.dismiss(window, cx);
                }
                if self.chatting {
                    self.close_chat(window, cx);
                }
                if self.gitting {
                    self.close_git(window, cx);
                }
                if self.terming {
                    self.close_terminal(window, cx);
                }
            }
            Front::Code => self.show_code(window, cx),
            Front::Chat => self.toggle_chat(window, cx),
            Front::Git => self.toggle_git(window, cx),
            Front::Terminal => self.show_terminal(window, cx),
        }
    }

    pub fn picker(&self, view: WeakEntity<Self>, cx: &App) -> Option<AnyElement> {
        let front = self.bench.read(cx).project()?.to_path_buf();
        let projects = self.linked(cx);
        Some(
            Button::new("front-project")
                .ghost()
                .small()
                .child(
                    h_flex()
                        .gap_1p5()
                        .child(Icon::new(Glyph::Folder).xsmall())
                        .child(name_of(&front)),
                )
                .dropdown_caret(true)
                .tooltip("Project in front")
                .dropdown_menu(move |menu: PopupMenu, _, _| {
                    let mut menu = menu.label("Projects");
                    for project in &projects {
                        let (view, picked) = (view.clone(), project.clone());
                        let label = format!("{}   {}", name_of(project), tilde(project));
                        menu = menu.item(
                            PopupMenuItem::new(label)
                                .icon(Glyph::Folder)
                                .checked(*project == front)
                                .on_click(move |_, window, cx| {
                                    let picked = picked.clone();
                                    view.update(cx, |shell, cx| {
                                        shell.pick_from_bar(picked, window, cx)
                                    })
                                    .ok();
                                }),
                        );
                    }
                    let linker = view.clone();
                    menu.separator().item(
                        PopupMenuItem::new("Link folder…")
                            .icon(Glyph::FolderPlus)
                            .on_click(move |_, window, cx| {
                                linker.update(cx, |shell, cx| shell.browse(window, cx)).ok();
                            }),
                    )
                })
                .into_any_element(),
        )
    }

    // Reads the scripts of every project linked off the main thread, showing those read before
    // meanwhile; projects with none are left out.
    fn read_scripts(&mut self, cx: &mut Context<Self>) {
        let linked = self.linked(cx);
        let task = cx.background_executor().spawn({
            let linked = linked.clone();
            async move {
                linked
                    .into_iter()
                    .map(|root| {
                        let found = scripts(&LocalFs, &root);
                        (root, found)
                    })
                    .filter(|(_, found)| !found.is_empty())
                    .collect::<Vec<_>>()
            }
        });
        cx.spawn(async move |this, cx| {
            let found = task.await;
            this.update(cx, |this, cx| {
                // The projects linked may have changed while they were read.
                if this.linked(cx) == linked {
                    this.scripts
                        .update(cx, |scripts, cx| scripts.set(found, cx));
                }
            })
            .ok();
        })
        .detach();
    }

    // Counts the languages of the project in front off the main thread, and reads what it is made
    // of, showing what was read before meanwhile.
    fn weigh(&mut self, cx: &mut Context<Self>) {
        self.restack(cx);
        let Some(root) = self.bench.read(cx).project().map(Path::to_path_buf) else {
            return;
        };
        let task = cx.background_executor().spawn({
            let root = root.clone();
            async move { (languages(&LocalFs, &root), anatomy(&LocalFs, &root)) }
        });
        cx.spawn(async move |this, cx| {
            let (shares, anatomy) = task.await;
            this.update(cx, |this, cx| {
                this.tongues.insert(root.clone(), shares);
                this.anatomies.insert(root, anatomy);
                this.restack(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn restack(&mut self, cx: &mut Context<Self>) {
        let front = self.bench.read(cx).project().map(Path::to_path_buf);
        let shares = front
            .as_deref()
            .and_then(|root| self.tongues.get(root))
            .cloned()
            .unwrap_or_default();
        let anatomy = front
            .as_deref()
            .and_then(|root| self.anatomies.get(root))
            .cloned()
            .unwrap_or_default();
        self.stack
            .update(cx, |stack, cx| stack.set(shares, anatomy, cx));
    }

    fn chart(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let linked = self.linked(cx);
        self.home
            .update(cx, |home, cx| home.chart(&linked, window, cx));
    }

    fn rescope(&mut self, cx: &mut Context<Self>) {
        let linked = self.linked(cx);
        self.repos
            .update(cx, |repos, cx| repos.track(linked.clone(), cx));
        let active = self.bench.read(cx).project().map(Path::to_path_buf);
        self.hub.update(cx, |hub, _| hub.scope(linked, active));
    }

    // Puts the code away, back to the home.
    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.paletting = false;
        if self.code.read(cx).is_shown() {
            self.code.update(cx, |code, cx| code.dismiss(window, cx));
        }
    }

    // Brings the code over the home, with the tabs left open, or puts it away.
    fn toggle_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.code.read(cx).is_shown() {
            self.dismiss(window, cx);
        } else {
            self.show_code(window, cx);
        }
    }

    // Brings the code over the home, with the tabs left open, or with none and the file tree
    // open to pick one.
    fn show_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.code.update(cx, |code, cx| code.show(window, cx));
        // With no tab, the outline has no file to follow.
        let active = self
            .bench
            .read(cx)
            .tabs()
            .active()
            .map(|doc| doc.path().to_path_buf());
        if active.is_none() {
            self.set_panel(true, cx);
        }
        let line = active
            .as_deref()
            .and_then(|path| self.code.read(cx).line(path, cx));
        self.files.update(cx, |files, cx| {
            files.follow(active.as_deref(), line, window, cx)
        });
    }

    fn on_show_code(&mut self, _: &ShowCode, window: &mut Window, cx: &mut Context<Self>) {
        if !self.code.read(cx).is_shown() {
            self.show_code(window, cx);
        }
    }

    fn on_toggle_panel(&mut self, _: &TogglePanel, window: &mut Window, cx: &mut Context<Self>) {
        if !self.toggle_panel(window, cx) {
            cx.propagate();
        }
    }

    // Opens the panel of the window in front, or closes it; with only the home, there is none.
    // Closed, it hands the keys back to the window, should they have been in it.
    fn toggle_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let keep = self.paletting;
        if self.code.read(cx).is_shown() {
            self.set_panel(!self.panel, cx);
            if !self.panel && !keep {
                self.code.update(cx, |code, cx| code.focus(window, cx));
            }
        } else if self.chatting {
            let open = self.chats.update(cx, |chats, cx| chats.toggle_panel(cx));
            if !open && !keep {
                self.dock.update(cx, |dock, cx| dock.focus(window, cx));
            }
        } else if self.gitting {
            let open = self.git.update(cx, |git, cx| git.toggle_panel(cx));
            if !open && !keep {
                self.rest(window, cx);
            }
        } else if self.terming {
            let open = self
                .terminals
                .update(cx, |terminals, cx| terminals.toggle_panel(cx));
            if !open && !keep {
                self.terminals
                    .update(cx, |terminals, cx| terminals.focus(window, cx));
            }
        } else {
            return false;
        }
        cx.notify();
        true
    }

    // The drawer of the code, open or not; the find bar over the code keeps clear of it.
    fn set_panel(&mut self, open: bool, cx: &mut Context<Self>) {
        self.panel = open;
        let width = open.then(|| self.panel_width());
        self.code
            .update(cx, |code, cx| code.beside_panel(width, cx));
    }

    // The search shows lines of code, and takes more room than the tree.
    fn panel_width(&self) -> f32 {
        match self.side {
            Side::Files => drawer::WIDTH,
            Side::Search => drawer::WIDE,
        }
    }

    fn set_side(&mut self, side: Side, cx: &mut Context<Self>) {
        self.side = side;
        self.set_panel(true, cx);
        cx.notify();
    }

    fn pick_side(&mut self, side: Side, window: &mut Window, cx: &mut Context<Self>) {
        self.set_side(side, cx);
        if side == Side::Search {
            self.finds
                .update(cx, |finds, cx| finds.focus(None, window, cx));
        }
    }

    // Brings the code with the search in its panel, the keys in the query, which takes what is
    // selected in the file in front.
    fn on_find_in_files(&mut self, _: &FindInFiles, window: &mut Window, cx: &mut Context<Self>) {
        if !self.code.read(cx).is_shown() {
            self.show_code(window, cx);
        }
        self.set_side(Side::Search, cx);
        let selected = self.code.read(cx).selected_line(cx);
        self.finds
            .update(cx, |finds, cx| finds.focus(selected, window, cx));
    }

    fn on_finds(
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

    // What the button of a window's panel does.
    fn panel_button(&self, cx: &Context<Self>) -> impl Fn(&mut Window, &mut App) + 'static {
        let shell = cx.entity().downgrade();
        move |window, cx| {
            shell
                .update(cx, |shell, cx| {
                    shell.toggle_panel(window, cx);
                })
                .ok();
        }
    }

    // Esc is bound for the whole window, ahead of what the fields, menus and dialogs bind it to:
    // each of those is let have it here, in turn, before a window is put away.
    fn on_dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
        let over = window
            .context_stack()
            .iter()
            .any(|context| context.contains("PopupMenu") || context.contains("Dialog"));
        let shown = self.code.read(cx).is_shown();
        if over {
            // The menu or dialog in front closes, through its own binding.
            cx.propagate();
        } else if self.paletting {
            self.close_palette(window, cx);
        } else if shown && self.files.read(cx).is_naming() {
            self.files.update(cx, |files, cx| files.cancel(window, cx));
        } else if shown
            && self.finds.read(cx).has_focus(window, cx)
            && self.code.read(cx).has_editor(cx)
        {
            self.code.update(cx, |code, cx| code.focus(window, cx));
        } else if self.code.read(cx).is_finding() {
            self.code.update(cx, |code, cx| code.close_find(window, cx));
        } else if self.code.read(cx).is_shown() {
            self.dismiss(window, cx);
        } else if self.chatting {
            self.close_chat(window, cx);
        } else if self.gitting {
            self.close_git(window, cx);
        } else if self.terming {
            self.close_terminal(window, cx);
        } else {
            cx.propagate();
        }
    }

    // Files moved on disk: the home and the file tree read again the folders above them.
    fn on_moved(&mut self, _: Entity<Repos>, event: &repos::Event, cx: &mut Context<Self>) {
        let repos::Event(moved) = event;
        self.home.update(cx, |home, cx| home.uncover(moved, cx));
        self.files.update(cx, |files, cx| files.refresh(cx));
        self.finds.update(cx, |finds, cx| finds.rerun(cx));
        self.read_scripts(cx);
        // The files listed for the palettes are walked again when next asked.
        self.index.clear();
        self.home_files = None;
        if self.paletting {
            if self.over_home(cx) {
                self.walk(cx);
            } else {
                self.walk_home(cx);
            }
        }
    }

    fn on_open_palette(&mut self, _: &OpenPalette, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_palette(false, window, cx);
    }

    fn on_open_commands(&mut self, _: &OpenCommands, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_palette(true, window, cx);
    }

    // Opens the palette of the window in front, or corvo's own with `commands`; the one open
    // closes, and the other one open takes its place, with nothing typed.
    fn toggle_palette(&mut self, commands: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.paletting {
            self.open_palette(commands, window, cx);
        } else if self.commanding == commands {
            self.close_palette(window, cx);
        } else {
            self.commanding = commands;
            self.palette
                .update(cx, |palette, cx| palette.set_query("", window, cx));
            self.walk_for_palette(cx);
            cx.notify();
        }
    }

    // The files the palette in front finds, walked off the main thread; corvo's own finds none.
    fn walk_for_palette(&mut self, cx: &mut Context<Self>) {
        if self.commanding {
            return;
        }
        if self.over_home(cx) {
            self.walk(cx);
        } else {
            self.walk_home(cx);
        }
    }

    // The placeholder of the palette under a window's bar: the window's own, unless corvo's is
    // open.
    fn asking(&self, own: &'static str) -> &'static str {
        if self.paletting && self.commanding {
            COMMANDS
        } else {
            own
        }
    }

    // What corvo's own palette offers, found by what is typed in it.
    fn commands(&self, cx: &Context<Self>) -> Vec<Offer> {
        let query = self.palette.read(cx).query(cx).to_string();
        let workspaces: Vec<(Uuid, String, usize)> = self
            .spaces
            .read(cx)
            .items()
            .iter()
            .map(|space| (space.id(), space.name().to_owned(), space.projects().len()))
            .collect();
        let projects = self.linked(cx);
        let keymap = Keymap::default();
        let of = palette::Corvo {
            workspaces: &workspaces,
            current: self.id,
            projects: &projects,
            project: self.bench.read(cx).project(),
            front: self.in_front(cx),
            keymap: &keymap,
        };
        palette::corvo(&cx.entity().downgrade(), of, &query)
    }

    // Whether a window is over the home.
    fn over_home(&self, cx: &App) -> bool {
        self.code.read(cx).is_shown() || self.chatting || self.gitting || self.terming
    }

    // Opens the palette of the window in front, with nothing typed; with only the home, the
    // home's, which finds the files of every project.
    fn open_palette(&mut self, commands: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.before = window.focused(cx);
        self.paletting = true;
        self.commanding = commands;
        self.palette
            .update(cx, |palette, cx| palette.set_query("", window, cx));
        let palette = self.palette.clone();
        palette.update(cx, |palette, cx| palette.focus(window, cx));
        self.walk_for_palette(cx);
        cx.notify();
    }

    // Closes the palette, the keys going back where they were.
    fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.paletting {
            return;
        }
        self.paletting = false;
        self.commanding = false;
        match self.before.take() {
            Some(before) => before.focus(window, cx),
            None => self.rest(window, cx),
        }
        cx.notify();
    }

    // Walks the files of every project linked off the main thread, for the home's palette,
    // unless the same projects were walked. Each path is shown from the folder its project is
    // in, so it starts with the project's name.
    fn walk_home(&mut self, cx: &mut Context<Self>) {
        const MOST: usize = 20_000;
        let projects = self.bench.read(cx).atlas().projects().to_vec();
        if self
            .home_files
            .as_ref()
            .is_some_and(|(walked, _)| *walked == projects)
        {
            return;
        }
        // Empty while it walks, so it walks once.
        self.home_files = Some((projects.clone(), Rc::default()));
        let task = cx.background_executor().spawn({
            let projects = projects.clone();
            async move {
                let mut listed = Vec::new();
                for project in &projects {
                    let base = project.parent().unwrap_or(project);
                    listed.extend(
                        corvo_fs::files(project, MOST)
                            .into_iter()
                            .map(|path| Listed::new(base, path)),
                    );
                }
                listed
            }
        });
        cx.spawn(async move |this, cx| {
            let files = task.await;
            this.update(cx, |this, cx| {
                this.home_files = Some((projects, Rc::new(files)));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    // Walks the files of the project in front off the main thread, unless they were walked.
    fn walk(&mut self, cx: &mut Context<Self>) {
        const MOST: usize = 20_000;
        let Some(root) = self.bench.read(cx).project().map(Path::to_path_buf) else {
            return;
        };
        if self.index.contains_key(&root) {
            return;
        }
        // Empty while it walks, so it walks once.
        self.index.insert(root.clone(), Rc::default());
        let task = cx.background_executor().spawn({
            let root = root.clone();
            // Each path as the palette shows and searches it, made here rather than on each
            // key typed.
            async move {
                corvo_fs::files(&root, MOST)
                    .into_iter()
                    .map(|path| Listed::new(&root, path))
                    .collect::<Vec<_>>()
            }
        });
        cx.spawn(async move |this, cx| {
            let files = task.await;
            this.update(cx, |this, cx| {
                this.index.insert(root, Rc::new(files));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn on_show_git(&mut self, _: &ShowGit, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_git(window, cx);
    }

    fn on_show_chat(&mut self, _: &ShowChat, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_chat(window, cx);
    }

    fn on_show_terminal(&mut self, _: &ShowTerminal, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_terminal(window, cx);
    }

    // The terminal window comes over the home in the code's place, or goes.
    fn toggle_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.terming {
            self.close_terminal(window, cx);
        } else {
            self.show_terminal(window, cx);
        }
    }

    // Brings the terminal window over the home, with a terminal in the project in front when
    // there is none, the keys in it.
    fn show_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.terming {
            self.dismiss(window, cx);
            if self.chatting {
                self.close_chat(window, cx);
            }
            self.gitting = false;
            self.terming = true;
        }
        self.terminals.update(cx, |terminals, cx| {
            terminals.ensure(window, cx);
            terminals.focus(window, cx);
        });
        cx.notify();
    }

    fn close_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.terming = false;
        self.paletting = false;
        self.rest(window, cx);
        cx.notify();
    }

    // A script picked in the status bar runs in a terminal of its own, the terminal window
    // coming over the home to show it.
    fn on_scripts(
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
    fn on_missing(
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

    // Looks again for the servers missing, off the main thread: those there now leave the list,
    // and the files open in their languages are handed to them.
    fn recheck(&mut self, cx: &mut Context<Self>) {
        let programs = self.missing.read(cx).programs();
        if programs.is_empty() {
            return;
        }
        let task = cx.background_executor().spawn(async move {
            programs
                .into_iter()
                .filter(|program| corvo_lsp::installed(program))
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let found = task.await;
            if found.is_empty() {
                return;
            }
            this.update(cx, |this, cx| {
                this.missing
                    .update(cx, |missing, cx| missing.found(&found, cx));
                if this.missing.read(cx).is_empty() {
                    this.lacking = false;
                }
                let langs = this.hub.update(cx, |hub, _| hub.found(&found));
                this.code.update(cx, |code, cx| code.reattach(&langs, cx));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn run_script(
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

    // The git window comes over the home in the code's place, or goes.
    fn toggle_git(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.gitting {
            self.close_git(window, cx);
            return;
        }
        self.dismiss(window, cx);
        if self.chatting {
            self.close_chat(window, cx);
        }
        self.terming = false;
        self.gitting = true;
        self.repos.update(cx, |repos, cx| repos.refresh(cx));
        self.git.update(cx, |git, cx| git.reread(cx));
        cx.notify();
    }

    // The keys go back to the window: into the terminal in the terminal window, to the home when
    // nothing is over it, so Space held moves its graph.
    fn rest(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.terming {
            self.terminals
                .update(cx, |terminals, cx| terminals.focus(window, cx));
        } else if self.code.read(cx).is_shown() || self.chatting || self.gitting {
            self.focus.focus(window, cx);
        } else {
            self.home.update(cx, |home, cx| home.focus(window, cx));
        }
    }

    // Alt and a number show a screen of the git window, while it is in front.
    fn git_tab(&mut self, tab: GitTab, cx: &mut Context<Self>) {
        if !self.gitting {
            cx.propagate();
            return;
        }
        self.git.update(cx, |git, cx| git.show_tab(tab, cx));
    }

    // Alt and an arrow show the repository above or below, while the git window is in front.
    fn git_repo(&mut self, down: bool, cx: &mut Context<Self>) {
        if !self.gitting {
            cx.propagate();
            return;
        }
        self.git.update(cx, |git, cx| git.step_repo(down, cx));
    }

    fn close_git(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.gitting = false;
        self.paletting = false;
        self.rest(window, cx);
        cx.notify();
    }

    // An image sent in a chat opens in the code, in the chat window's place.
    fn on_chats(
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

    fn on_git(
        &mut self,
        _: &Entity<GitWindow>,
        event: &git::Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            git::Event::Open(path) => {
                self.gitting = false;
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
                if !self.chatting {
                    self.toggle_chat(window, cx);
                }
            }
            git::Event::Chat(id) => {
                let id = *id;
                self.agents.update(cx, |agents, cx| agents.pick(id, cx));
                if !self.chatting {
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

    // The chat window comes over the home in the code's place, or goes.
    fn toggle_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.chatting {
            self.close_chat(window, cx);
            return;
        }
        self.dismiss(window, cx);
        self.gitting = false;
        self.terming = false;
        self.chatting = true;
        self.dock.update(cx, |dock, cx| {
            dock.set_chatting(true, cx);
            dock.focus(window, cx);
        });
        self.chats.update(cx, |chats, cx| chats.shown(cx));
        cx.notify();
    }

    fn close_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.chatting = false;
        self.paletting = false;
        self.dock
            .update(cx, |dock, cx| dock.set_chatting(false, cx));
        self.rest(window, cx);
        cx.notify();
    }

    fn on_agents(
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

    fn on_dock(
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

    // Keeps how the home is now, to come back to it the same.
    fn arrange(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let home = self.bench.read(cx).atlas().arrangement();
        let id = self.id;
        if let Err(err) = self.spaces.update(cx, |spaces, _| spaces.arrange(id, home)) {
            notice::error(err.to_string(), window, cx);
        }
    }

    // Asks for folders, any number of them, and links them to the workspace.
    pub(crate) fn browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: true,
            prompt: Some("Link".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = picked.await;
            this.update_in(cx, |this, window, cx| match result {
                Ok(Ok(Some(paths))) => this.link(paths, window, cx),
                Ok(Ok(None)) | Err(_) => {}
                Ok(Err(err)) => notice::error(err.to_string(), window, cx),
            })
            .ok();
        })
        .detach();
    }

    // Links the folders to the workspace, the first one linked coming in front.
    fn link(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.id;
        let mut linked = Vec::new();
        for path in paths {
            match self.spaces.update(cx, |spaces, _| spaces.link(id, &path)) {
                Ok(()) => linked.push(path),
                Err(err) => notice::error(format!("{}: {err}", path.display()), window, cx),
            }
        }
        if let Some(first) = linked.into_iter().next() {
            self.show(Some(first), window, cx);
        }
    }

    fn unlink(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.id;
        if let Err(err) = self.spaces.update(cx, |spaces, _| spaces.unlink(id, path)) {
            notice::error(err.to_string(), window, cx);
            return;
        }
        self.bench.update(cx, |bench, _| bench.forget(path));
        let next = match self.bench.read(cx).project() {
            Some(project) => Some(project.to_path_buf()),
            None => self.linked(cx).into_iter().next(),
        };
        self.show(next, window, cx);
    }

    fn on_files(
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

    fn on_home(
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

    fn on_code(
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

    fn on_note(&mut self, note: Note, window: &mut Window, cx: &mut Context<Self>) {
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

    fn save(&mut self, _: &Save, window: &mut Window, cx: &mut Context<Self>) {
        self.code.update(cx, |code, cx| code.save(window, cx));
    }
}

impl Shell {
    // The code over the home: the tabs, and the panel floating on their right with the file tree,
    // the active file's outline nested under its row.
    fn overlay(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        // The tree is drawn again only when it changes, not on each key typed beside it.
        let panel = self.panel.then(|| {
            let shell = cx.entity().downgrade();
            let pick = move |side: Side| {
                let shell = shell.clone();
                move |window: &mut Window, cx: &mut App| {
                    shell
                        .update(cx, |shell, cx| shell.pick_side(side, window, cx))
                        .ok();
                }
            };
            let tabs = drawer::tabs()
                .child(drawer::tab(
                    "panel-files",
                    Glyph::Folder,
                    "Files",
                    self.side == Side::Files,
                    pick(Side::Files),
                ))
                .child(drawer::tab(
                    "panel-search",
                    Glyph::Search,
                    "Search",
                    self.side == Side::Search,
                    pick(Side::Search),
                ));
            let inside = match self.side {
                // The tree is drawn again only when it changes, not on each key typed beside it.
                Side::Files => AnyView::from(self.files.clone())
                    .cached(StyleRefinement::default().size_full())
                    .into_any_element(),
                Side::Search => self.finds.clone().into_any_element(),
            };
            Drawer::new("code-panel")
                .width(self.panel_width())
                .child(tabs)
                .child(div().flex_1().min_h_0().child(inside))
        });
        let body = div()
            .relative()
            .size_full()
            .child(self.code.clone())
            .children(panel);
        let bar = WindowBar::new(Glyph::Code, "Code").panel(
            self.panel,
            "Files and search (Ctrl+B)",
            self.panel_button(cx),
        );
        let offers = self.paletting.then(|| {
            if self.commanding {
                return self.commands(cx);
            }
            let query = self.palette.read(cx).query(cx).to_string();
            let files = self
                .bench
                .read(cx)
                .project()
                .and_then(|root| self.index.get(root))
                .cloned()
                .unwrap_or_default();
            palette::code(&self.code, &self.bench, &files, &self.search, &query, cx)
        });
        let ask = (self.asking("Open a file"), offers);
        self.window("code", bar, body.into_any_element(), ask, Self::dismiss, cx)
    }

    // The chat window over the home; the agent bar stays over its foot.
    fn chat_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let subtitle = self.chats.read(cx).subtitle(cx);
        let bar = WindowBar::new(Glyph::MessageSquare, "Chat")
            .subtitle(subtitle)
            .panel(
                self.chats.read(cx).has_panel(),
                "Chats (Ctrl+B)",
                self.panel_button(cx),
            );
        let body = self.chats.clone().into_any_element();
        let offers = self.paletting.then(|| {
            if self.commanding {
                return self.commands(cx);
            }
            let query = self.palette.read(cx).query(cx).to_string();
            palette::chats(&self.chats, &self.agents, &query, cx)
        });
        let ask = (self.asking("Search chats or start one"), offers);
        self.window("chats", bar, body, ask, Self::close_chat, cx)
    }

    fn git_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let tab = self.git.read(cx).tab();
        let (lead, tools) = self.git.update(cx, |git, cx| (git.lead(cx), git.tools(cx)));
        let mut bar = WindowBar::new(Glyph::GitBranch, "Git");
        if let Some(lead) = lead {
            bar = bar.lead(lead);
        }
        if let Some(tools) = tools {
            bar = bar.tool(tools);
        }
        // Each screen but the conflicts floats its list on the right.
        if let Some(tooltip) = tab.panel() {
            bar = bar.panel(
                self.git.read(cx).has_panel(cx),
                tooltip,
                self.panel_button(cx),
            );
        }
        let body = self.git.clone().into_any_element();
        let offers = self.paletting.then(|| {
            if self.commanding {
                return self.commands(cx);
            }
            let query = self.palette.read(cx).query(cx).to_string();
            self.git.read(cx).offers(&query, cx)
        });
        let ask = (self.asking(tab.ask()), offers);
        self.window("git", bar, body, ask, Self::close_git, cx)
    }

    fn terminal_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let terminals = self.terminals.read(cx);
        let bar = WindowBar::new(Glyph::Terminal, "Terminal")
            .subtitle(terminals.subtitle())
            .panel(
                terminals.has_panel(),
                "Terminals (Ctrl+B)",
                self.panel_button(cx),
            );
        let body = self.terminals.clone().into_any_element();
        let offers = self.paletting.then(|| {
            if self.commanding {
                return self.commands(cx);
            }
            let query = self.palette.read(cx).query(cx).to_string();
            palette::terminals(&self.terminals, self.scripts.read(cx).all(), &query, cx)
        });
        let ask = (self.asking("Find a terminal or run a script"), offers);
        self.window("terminal", bar, body, ask, Self::close_terminal, cx)
    }

    // The home's palette, over the graph: the files of every project, Enter showing the one
    // picked on the graph and Ctrl+Enter opening it in the code.
    fn home_palette(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        if self.commanding {
            let offers = self.commands(cx);
            return div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(self.palette(COMMANDS, offers, None, cx));
        }
        let query = self.palette.read(cx).query(cx).to_string();
        let files = self
            .home_files
            .as_ref()
            .map(|(_, files)| files.clone())
            .unwrap_or_default();
        let offers = palette::home(&self.home, &self.code, &files, &self.home_search, &query);
        let hint = "Enter shows it on the graph · Ctrl+Enter opens it";
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(self.palette("Find a file", offers, Some(hint), cx))
    }

    // A window over the home, which steps back behind a dimmed layer: its bar along the top, with
    // the field of its palette in the middle, and what it holds under it; the palette, while open,
    // under the bar with what it offers. Esc, the bar's × or a click on the dimmed home puts the
    // window away. Opening, the home dims and the window rises a little into place, fading in;
    // the dimmed layer is the same for every window, so going from one to another only brings the
    // new one in.
    fn window(
        &self,
        id: &'static str,
        bar: WindowBar,
        body: AnyElement,
        (placeholder, offers): (&'static str, Option<Vec<Offer>>),
        close: fn(&mut Self, &mut Window, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let palette = offers.map(|offers| self.palette(placeholder, offers, None, cx));
        let theme = cx.theme();
        let (dimmed, closer) = (cx.entity().downgrade(), cx.entity().downgrade());
        let opener = cx.entity().downgrade();
        let field = PaletteField::new(placeholder).on_click(move |window, cx| {
            opener
                .update(cx, |shell, cx| shell.toggle_palette(false, window, cx))
                .ok();
        });
        let scrim = div()
            .id("window-scrim")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .bg(theme.background.opacity(0.75))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                dimmed.update(cx, |shell, cx| close(shell, window, cx)).ok();
            })
            .with_animation("window-dim", motion::opening(), |scrim, delta| {
                scrim.opacity(delta)
            });
        let bar = bar.center(field).on_close(move |window, cx| {
            closer.update(cx, |shell, cx| close(shell, window, cx)).ok();
        });
        let panel = v_flex()
            .id(id)
            .absolute()
            .top(px(GAP))
            .bottom(px(GAP))
            .left(px(48.))
            .right(px(48.))
            .occlude()
            .overflow_hidden()
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .child(bar)
            .child(div().flex_1().min_h_0().child(body))
            .children(palette)
            // Top and bottom move together, so what the window holds keeps its size: a terminal
            // is not resized on every frame.
            .with_animation(
                ElementId::Name(format!("{id}-rise").into()),
                motion::opening(),
                |panel, delta| {
                    let rise = RISE * (1. - delta);
                    panel
                        .top(px(GAP + rise))
                        .bottom(px(GAP - rise))
                        .opacity(delta)
                },
            );
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(scrim)
            .child(panel)
    }

    // The palette under the bar: a search over what the window offers, the arrows and Enter or a
    // click to pick. A click anywhere else closes it. It drops a little into place as it opens,
    // fading in.
    fn palette(
        &self,
        placeholder: &'static str,
        offers: Vec<Offer>,
        hint: Option<&'static str>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let items: Vec<CommandItem> = offers.iter().map(item).collect();
        let offers = Rc::new(offers);
        let shell = cx.entity().downgrade();
        let (asker, picker, leaver) = (shell.clone(), shell.clone(), shell.clone());
        let command = Command::new(&self.palette)
            .filterable(false)
            .placeholder(placeholder)
            .bordered(false)
            .max_h(px(380.))
            .items(items)
            .empty(|_, _, _| "Nothing found")
            .on_query(move |_, _, cx| {
                asker.update(cx, |_, cx| cx.notify()).ok();
            })
            .on_confirm(move |at, window, cx| {
                // Ctrl+Enter picks it the other way, when it has one.
                let ctrl = window.modifiers().control;
                let Some(run) = offers.get(at.row).map(|offer| match (&offer.alt, ctrl) {
                    (Some(alt), true) => alt.clone(),
                    _ => offer.run.clone(),
                }) else {
                    return;
                };
                picker
                    .update(cx, |shell, cx| shell.close_palette(window, cx))
                    .ok();
                run(window, cx);
            })
            // Esc with nothing typed: closed once the key is done with, unless Esc closed it.
            .on_cancel(move |window, cx| {
                let leaver = leaver.clone();
                window.defer(cx, move |window, cx| {
                    leaver
                        .update(cx, |shell, cx| shell.close_palette(window, cx))
                        .ok();
                });
            });
        let catcher = div()
            .id("palette-catcher")
            .absolute()
            .top(px(44.))
            .left_0()
            .right_0()
            .bottom_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                shell
                    .update(cx, |shell, cx| shell.close_palette(window, cx))
                    .ok();
            });
        let panel = div()
            .absolute()
            .top(px(UNDER_BAR))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .w(px(560.))
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.popover)
                    .shadow_lg()
                    .overflow_hidden()
                    .child(command)
                    .children(hint.map(|hint| {
                        div()
                            .px_3()
                            .py_1p5()
                            .border_t_1()
                            .border_color(theme.border)
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(hint)
                    })),
            )
            .with_animation("palette-drop", motion::opening(), |panel, delta| {
                panel
                    .top(px(UNDER_BAR - DROP * (1. - delta)))
                    .opacity(delta)
            });
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(catcher)
            .child(panel)
    }

    // The branch of the project in front, and how many files changed in its repository; a
    // click opens the git window.
    fn git_item(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let repos = self.repos.read(cx);
        let repo = match self.bench.read(cx).project() {
            Some(project) => repos.repo_of(project),
            None => repos.repos().first(),
        }?;
        let label = match repo.changes().len() {
            0 => repo.branch().to_owned(),
            n => format!("{} · {n}", repo.branch()),
        };
        let shell = cx.entity().downgrade();
        Some(
            Action::new("git", Glyph::GitBranch, "Git (Ctrl+Shift+G)")
                .label(label)
                .on_click(move |window, cx| {
                    shell
                        .update(cx, |shell, cx| shell.toggle_git(window, cx))
                        .ok();
                }),
        )
    }

    // The scripts of the projects linked, when some have any; a click lists them under each
    // project, and a pick runs one in a terminal. Opened, they are read again, for what changed
    // meanwhile.
    fn scripts_item(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if self.scripts.read(cx).all().is_empty() {
            return None;
        }
        let shell = cx.entity().downgrade();
        Some(
            Popup::new("scripts", "Scripts", self.scripts.clone())
                .glyph(Glyph::Play)
                .open(self.scripting)
                .on_toggle(move |open, _, cx| {
                    shell
                        .update(cx, |shell, cx| {
                            shell.scripting = open;
                            if open {
                                shell.read_scripts(cx);
                            }
                            cx.notify();
                        })
                        .ok();
                }),
        )
    }

    // The alert of the servers the code did not find, with how many; a click lists them, each
    // with a way to install it. Opened, they are looked for again.
    fn missing_item(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let count = self.missing.read(cx).len();
        if count == 0 {
            return None;
        }
        let warning = cx.theme().warning;
        let shell = cx.entity().downgrade();
        Some(
            Popup::new("missing", "", self.missing.clone())
                .anchor(gpui_kit::Anchor::BottomRight)
                .open(self.lacking)
                .on_toggle(move |open, _, cx| {
                    shell
                        .update(cx, |shell, cx| {
                            shell.lacking = open;
                            if open {
                                shell.recheck(cx);
                            }
                            cx.notify();
                        })
                        .ok();
                })
                .child(Icon::new(Glyph::TriangleAlert).small().text_color(warning))
                .child(div().text_color(warning).child(count.to_string())),
        )
    }

    // The logos of the main languages of the shown project; a click lists them all, named.
    // What the project in front is built on: its framework, then its languages, most files
    // first.
    fn stack_item(
        &self,
        framework: Option<&'static str>,
        shares: &[Share],
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        const SHOWN: usize = 3;
        let line = cx.theme().border;
        let shell = cx.entity().downgrade();
        let mut item = Popup::new("stack", "", self.stack.clone())
            .anchor(gpui_kit::Anchor::BottomRight)
            .open(self.stacking)
            .on_toggle(move |open, _, cx| {
                shell
                    .update(cx, |shell, cx| {
                        shell.stacking = open;
                        cx.notify();
                    })
                    .ok();
            });
        if let Some(framework) = framework {
            item = item.child(FrameworkIcon::new(framework).size(gpui_kit::px(14.)));
            // With no logo for it, its name says which it is.
            if framework_icon::logo(framework).is_none() {
                item = item.child(framework);
            }
            if !shares.is_empty() {
                item = item.child(div().w(gpui_kit::px(1.)).h(gpui_kit::px(12.)).bg(line));
            }
        }
        for share in shares.iter().take(SHOWN) {
            item = item.child(LanguageIcon::new(share.name()).size(gpui_kit::px(14.)));
        }
        if shares.len() > SHOWN {
            item = item.child(format!("+{}", shares.len() - SHOWN));
        }
        item
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.code.read(cx).is_shown();
        let overlay = if shown {
            Some(self.overlay(cx).into_any_element())
        } else if self.chatting {
            Some(self.chat_overlay(cx).into_any_element())
        } else if self.gitting {
            Some(self.git_overlay(cx).into_any_element())
        } else if self.terming {
            Some(self.terminal_overlay(cx).into_any_element())
        } else if self.paletting {
            Some(self.home_palette(cx).into_any_element())
        } else {
            None
        };

        let count = self.bench.read(cx).atlas().hidden_count();
        let label = match count {
            0 => "Nothing hidden".to_owned(),
            n => format!("{n} hidden"),
        };
        let tip = if shown {
            "Put the code away"
        } else {
            "Open the code"
        };
        let shell = cx.entity().downgrade();
        let coder = cx.entity().downgrade();
        let termer = cx.entity().downgrade();
        let terminal_tip = if self.terming {
            "Put the terminal away (Ctrl+Shift+J)"
        } else {
            "Terminal (Ctrl+Shift+J)"
        };
        let mut status = StatusBar::new()
            .item(
                Action::new("code", Glyph::Code, tip).on_click(move |window, cx| {
                    coder
                        .update(cx, |shell, cx| shell.toggle_code(window, cx))
                        .ok();
                }),
            )
            .item(
                Action::new("terminal", Glyph::Terminal, terminal_tip).on_click(
                    move |window, cx| {
                        termer
                            .update(cx, |shell, cx| shell.toggle_terminal(window, cx))
                            .ok();
                    },
                ),
            )
            .item(
                Popup::new("hidden", label, self.hidden.clone())
                    .glyph(Glyph::EyeOff)
                    .open(self.hiding)
                    .on_toggle(move |open, _, cx| {
                        shell
                            .update(cx, |shell, cx| {
                                shell.hiding = open;
                                cx.notify();
                            })
                            .ok();
                    }),
            );
        if let Some(item) = self.git_item(cx) {
            status = status.item(item);
        }
        if let Some(item) = self.scripts_item(cx) {
            status = status.item(item);
        }
        let front = self.bench.read(cx).project().map(Path::to_path_buf);
        let framework = front
            .as_deref()
            .and_then(|root| self.anatomies.get(root))
            .and_then(|anatomy| anatomy.frameworks().first().copied());
        let shares = front
            .as_deref()
            .and_then(|root| self.tongues.get(root))
            .cloned()
            .unwrap_or_default();
        let stack = (framework.is_some() || !shares.is_empty())
            .then(|| self.stack_item(framework, &shares, cx));
        let missing = self.missing_item(cx);
        if stack.is_some() || missing.is_some() {
            status = status.item(div().flex_1());
        }
        if let Some(item) = stack {
            status = status.item(item);
        }
        if let Some(item) = missing {
            status = status.item(item);
        }

        v_flex()
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::save))
            .on_action(cx.listener(Self::on_show_code))
            .on_action(cx.listener(Self::on_find_in_files))
            .on_action(cx.listener(Self::on_show_git))
            .on_action(cx.listener(|this, _: &GitChanges, _, cx| this.git_tab(GitTab::Changes, cx)))
            .on_action(cx.listener(|this, _: &GitHistory, _, cx| this.git_tab(GitTab::History, cx)))
            .on_action(
                cx.listener(|this, _: &GitBranches, _, cx| this.git_tab(GitTab::Branches, cx)),
            )
            .on_action(cx.listener(|this, _: &GitStash, _, cx| this.git_tab(GitTab::Stash, cx)))
            .on_action(
                cx.listener(|this, _: &GitWorktrees, _, cx| this.git_tab(GitTab::Worktrees, cx)),
            )
            .on_action(
                cx.listener(|this, _: &GitConflicts, _, cx| this.git_tab(GitTab::Conflicts, cx)),
            )
            .on_action(cx.listener(|this, _: &GitPreviousRepo, _, cx| this.git_repo(false, cx)))
            .on_action(cx.listener(|this, _: &GitNextRepo, _, cx| this.git_repo(true, cx)))
            .on_action(cx.listener(Self::on_show_chat))
            .on_action(cx.listener(Self::on_show_terminal))
            .on_action(cx.listener(Self::on_open_palette))
            .on_action(cx.listener(Self::on_open_commands))
            .on_action(cx.listener(Self::on_toggle_panel))
            .on_action(cx.listener(Self::on_dismiss))
            .size_full()
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    // The home is drawn again only when it changes, not on each key or blink of
                    // the window over it: with many folders open it is most of a frame.
                    .child(
                        AnyView::from(self.home.clone())
                            .cached(StyleRefinement::default().size_full()),
                    )
                    .children(overlay)
                    .child(self.dock.clone()),
            )
            .child(status)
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

// An offer as a row of the palette: its icon, its name, and what tells it apart, muted.
fn item(offer: &Offer) -> CommandItem {
    let (glyph, label, detail) = (offer.glyph, offer.label.clone(), offer.detail.clone());
    CommandItem::new().label(label.clone()).child(move |_, cx| {
        let theme = cx.theme();
        h_flex()
            .min_w_0()
            .gap_2()
            .child(Icon::new(glyph).small().text_color(theme.muted_foreground))
            .child(div().flex_shrink_0().child(label.clone()))
            .children(detail.clone().map(|detail| {
                div()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(detail)
            }))
    })
}

// What corvo's own palette asks for.
const COMMANDS: &str = "Switch workspace or project, open a window, run a command";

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
