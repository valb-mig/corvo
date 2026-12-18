use corvo_domain::{Front, Over};
use corvo_ui::drawer;
use corvo_ui::keys::{
    Dismiss, FindInFiles, ShowChat, ShowCode, ShowGit, ShowTerminal, TogglePanel,
};
use gpui_kit::{App, Context, Window};

use crate::pane::git::Tab as GitTab;

use super::{Shell, Side};

impl Shell {
    pub fn in_front(&self, cx: &App) -> Front {
        self.scene.front(self.code.read(cx).is_shown())
    }

    pub(crate) fn bring(&mut self, front: Front, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_front(cx) == front {
            return;
        }
        match front {
            Front::Home => {
                if self.code.read(cx).is_shown() {
                    self.dismiss(window, cx);
                }
                match self.scene.over() {
                    Some(Over::Chat) => self.close_chat(window, cx),
                    Some(Over::Git) => self.close_git(window, cx),
                    Some(Over::Terminal) => self.close_terminal(window, cx),
                    None => {}
                }
            }
            Front::Code => self.show_code(window, cx),
            Front::Chat => self.toggle_chat(window, cx),
            Front::Git => self.toggle_git(window, cx),
            Front::Terminal => self.show_terminal(window, cx),
        }
    }

    pub(super) fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.scene.close_palette();
        if self.code.read(cx).is_shown() {
            self.code.update(cx, |code, cx| code.dismiss(window, cx));
        }
    }

    pub(super) fn toggle_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.code.read(cx).is_shown() {
            self.dismiss(window, cx);
        } else {
            self.show_code(window, cx);
        }
    }

    pub(super) fn show_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.code.update(cx, |code, cx| code.show(window, cx));
        let active = self
            .bench
            .read(cx)
            .tabs()
            .active()
            .map(|doc| doc.path().to_path_buf());
        if active.is_none() {
            self.panel = true;
            self.focus.focus(window, cx);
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

    pub(super) fn toggle_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let keep = self.scene.palette().is_some();
        if self.code.read(cx).is_shown() {
            self.panel = !self.panel;
            if !self.panel && !keep {
                self.code.update(cx, |code, cx| code.focus(window, cx));
            }
        } else if self.scene.is(Over::Chat) {
            let open = self.chats.update(cx, |chats, cx| chats.toggle_panel(cx));
            if !open && !keep {
                self.dock.update(cx, |dock, cx| dock.focus(window, cx));
            }
        } else if self.scene.is(Over::Git) {
            let open = self.git.update(cx, |git, cx| git.toggle_panel(cx));
            if !open && !keep {
                self.rest(window, cx);
            }
        } else if self.scene.is(Over::Terminal) {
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

    pub(super) fn aside(&self, cx: &App) -> Option<f32> {
        match self.in_front(cx) {
            Front::Home => None,
            Front::Code => self.panel.then_some(drawer::WIDE),
            Front::Chat => self.chats.read(cx).aside(),
            Front::Git => self.git.read(cx).aside(cx),
            Front::Terminal => self.terminals.read(cx).aside(),
        }
    }

    pub(super) fn set_side(&mut self, side: Side, cx: &mut Context<Self>) {
        self.side = side;
        self.panel = true;
        cx.notify();
    }

    pub(super) fn pick_side(&mut self, side: Side, window: &mut Window, cx: &mut Context<Self>) {
        self.set_side(side, cx);
        if side == Side::Search {
            self.finds
                .update(cx, |finds, cx| finds.focus(None, window, cx));
        }
    }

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

    pub(super) fn on_dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
        let over = window
            .context_stack()
            .iter()
            .any(|context| context.contains("PopupMenu") || context.contains("Dialog"));
        let shown = self.code.read(cx).is_shown();
        if over {
            cx.propagate();
        } else if self.scene.palette().is_some() {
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
        } else if self.scene.is(Over::Chat) {
            self.close_chat(window, cx);
        } else if self.scene.is(Over::Git) {
            self.close_git(window, cx);
        } else if self.scene.is(Over::Terminal) {
            self.close_terminal(window, cx);
        } else {
            cx.propagate();
        }
    }

    pub(super) fn over_home(&self, cx: &App) -> bool {
        self.scene.over_home(self.code.read(cx).is_shown())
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

    pub(super) fn toggle_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.scene.is(Over::Terminal) {
            self.close_terminal(window, cx);
        } else {
            self.show_terminal(window, cx);
        }
    }

    pub(super) fn show_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.scene.is(Over::Terminal) {
            self.dismiss(window, cx);
            if self.scene.is(Over::Chat) {
                self.close_chat(window, cx);
            }
            self.scene.bring(Over::Terminal);
        }
        self.terminals.update(cx, |terminals, cx| {
            terminals.ensure(window, cx);
            terminals.focus(window, cx);
        });
        cx.notify();
    }

    pub(super) fn close_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.scene.close(Over::Terminal);
        self.rest(window, cx);
        cx.notify();
    }

    pub(super) fn toggle_git(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.scene.is(Over::Git) {
            self.close_git(window, cx);
            return;
        }
        self.dismiss(window, cx);
        if self.scene.is(Over::Chat) {
            self.close_chat(window, cx);
        }
        self.scene.bring(Over::Git);
        self.rest(window, cx);
        self.repos.update(cx, |repos, cx| repos.refresh(cx));
        self.git.update(cx, |git, cx| git.reread(cx));
        cx.notify();
    }

    pub(super) fn rest(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.scene.is(Over::Terminal) {
            self.terminals
                .update(cx, |terminals, cx| terminals.focus(window, cx));
        } else if self.scene.over_home(self.code.read(cx).is_shown()) {
            self.focus.focus(window, cx);
        } else {
            self.home.update(cx, |home, cx| home.focus(window, cx));
        }
    }

    pub(super) fn git_tab(&mut self, tab: GitTab, cx: &mut Context<Self>) {
        if !self.scene.is(Over::Git) {
            cx.propagate();
            return;
        }
        self.git.update(cx, |git, cx| git.show_tab(tab, cx));
    }

    pub(super) fn git_repo(&mut self, down: bool, cx: &mut Context<Self>) {
        if !self.scene.is(Over::Git) {
            cx.propagate();
            return;
        }
        self.git.update(cx, |git, cx| git.step_repo(down, cx));
    }

    pub(super) fn close_git(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.scene.close(Over::Git);
        self.rest(window, cx);
        cx.notify();
    }

    pub(super) fn toggle_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.scene.is(Over::Chat) {
            self.close_chat(window, cx);
            return;
        }
        self.dismiss(window, cx);
        self.scene.bring(Over::Chat);
        self.dock.update(cx, |dock, cx| {
            dock.set_chatting(true, cx);
            dock.focus(window, cx);
        });
        self.chats.update(cx, |chats, cx| chats.shown(cx));
        cx.notify();
    }

    pub(super) fn close_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.scene.close(Over::Chat);
        self.dock
            .update(cx, |dock, cx| dock.set_chatting(false, cx));
        self.rest(window, cx);
        cx.notify();
    }
}
