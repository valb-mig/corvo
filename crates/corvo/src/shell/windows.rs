use corvo_ui::drawer::{self};
use corvo_ui::keys::{
    Dismiss, FindInFiles, ShowChat, ShowCode, ShowGit, ShowTerminal, TogglePanel,
};
use gpui_kit::{App, Context, Window};

use crate::pane::git::Tab as GitTab;

use super::{Front, Shell, Side};

impl Shell {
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

    // Puts the code away, back to the home.
    pub(super) fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.paletting = false;
        if self.code.read(cx).is_shown() {
            self.code.update(cx, |code, cx| code.dismiss(window, cx));
        }
    }

    // Brings the code over the home, with the tabs left open, or puts it away.
    pub(super) fn toggle_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.code.read(cx).is_shown() {
            self.dismiss(window, cx);
        } else {
            self.show_code(window, cx);
        }
    }

    // Brings the code over the home, with the tabs left open, or with none and the file tree
    // open to pick one.
    pub(super) fn show_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(super) fn on_show_code(
        &mut self,
        _: &ShowCode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.code.read(cx).is_shown() {
            self.show_code(window, cx);
        }
    }

    pub(super) fn on_toggle_panel(
        &mut self,
        _: &TogglePanel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.toggle_panel(window, cx) {
            cx.propagate();
        }
    }

    // Opens the panel of the window in front, or closes it; with only the home, there is none.
    // Closed, it hands the keys back to the window, should they have been in it.
    pub(super) fn toggle_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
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
    pub(super) fn set_panel(&mut self, open: bool, cx: &mut Context<Self>) {
        self.panel = open;
        let width = open.then(|| self.panel_width());
        self.code
            .update(cx, |code, cx| code.beside_panel(width, cx));
    }

    // The search shows lines of code, and takes more room than the tree.
    pub(super) fn panel_width(&self) -> f32 {
        match self.side {
            Side::Files => drawer::WIDTH,
            Side::Search => drawer::WIDE,
        }
    }

    pub(super) fn set_side(&mut self, side: Side, cx: &mut Context<Self>) {
        self.side = side;
        self.set_panel(true, cx);
        cx.notify();
    }

    pub(super) fn pick_side(&mut self, side: Side, window: &mut Window, cx: &mut Context<Self>) {
        self.set_side(side, cx);
        if side == Side::Search {
            self.finds
                .update(cx, |finds, cx| finds.focus(None, window, cx));
        }
    }

    // Brings the code with the search in its panel, the keys in the query, which takes what is
    // selected in the file in front.
    pub(super) fn on_find_in_files(
        &mut self,
        _: &FindInFiles,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.code.read(cx).is_shown() {
            self.show_code(window, cx);
        }
        self.set_side(Side::Search, cx);
        let selected = self.code.read(cx).selected_line(cx);
        self.finds
            .update(cx, |finds, cx| finds.focus(selected, window, cx));
    }

    // What the button of a window's panel does.
    pub(super) fn panel_button(
        &self,
        cx: &Context<Self>,
    ) -> impl Fn(&mut Window, &mut App) + 'static {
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
    pub(super) fn on_dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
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

    // Whether a window is over the home.
    pub(super) fn over_home(&self, cx: &App) -> bool {
        self.code.read(cx).is_shown() || self.chatting || self.gitting || self.terming
    }

    pub(super) fn on_show_git(&mut self, _: &ShowGit, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_git(window, cx);
    }

    pub(super) fn on_show_chat(
        &mut self,
        _: &ShowChat,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_chat(window, cx);
    }

    pub(super) fn on_show_terminal(
        &mut self,
        _: &ShowTerminal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_terminal(window, cx);
    }

    // The terminal window comes over the home in the code's place, or goes.
    pub(super) fn toggle_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.terming {
            self.close_terminal(window, cx);
        } else {
            self.show_terminal(window, cx);
        }
    }

    // Brings the terminal window over the home, with a terminal in the project in front when
    // there is none, the keys in it.
    pub(super) fn show_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(super) fn close_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.terming = false;
        self.paletting = false;
        self.rest(window, cx);
        cx.notify();
    }

    // The git window comes over the home in the code's place, or goes.
    pub(super) fn toggle_git(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
    pub(super) fn rest(&self, window: &mut Window, cx: &mut Context<Self>) {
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
    pub(super) fn git_tab(&mut self, tab: GitTab, cx: &mut Context<Self>) {
        if !self.gitting {
            cx.propagate();
            return;
        }
        self.git.update(cx, |git, cx| git.show_tab(tab, cx));
    }

    // Alt and an arrow show the repository above or below, while the git window is in front.
    pub(super) fn git_repo(&mut self, down: bool, cx: &mut Context<Self>) {
        if !self.gitting {
            cx.propagate();
            return;
        }
        self.git.update(cx, |git, cx| git.step_repo(down, cx));
    }

    pub(super) fn close_git(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.gitting = false;
        self.paletting = false;
        self.rest(window, cx);
        cx.notify();
    }

    // The chat window comes over the home in the code's place, or goes.
    pub(super) fn toggle_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(super) fn close_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.chatting = false;
        self.paletting = false;
        self.dock
            .update(cx, |dock, cx| dock.set_chatting(false, cx));
        self.rest(window, cx);
        cx.notify();
    }
}
