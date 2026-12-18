use std::path::{Path, PathBuf};

use corvo_domain::debug::Stage;
use corvo_domain::keymap::{self, Command, Keymap};
use corvo_ui::keys::{RestartDebug, StartDebug, StopDebug};
use corvo_ui::notice;
use corvo_ui::spinner::Spinner;
use corvo_ui::statusbar::Action;
use gpui_kit::assets::IconName as Glyph;
use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::{AnyElement, App, Context, IntoElement, ParentElement as _, Styled as _, Window};

use super::Shell;

type Step = fn(&mut Shell, &mut Window, &mut Context<Shell>);

impl Shell {
    pub(super) fn on_start_debug(
        &mut self,
        _: &StartDebug,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.stage(cx).and_then(Stage::program).is_none() {
            self.start_debug(window, cx);
        }
    }

    pub(super) fn on_restart_debug(
        &mut self,
        _: &RestartDebug,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.start_debug(window, cx);
    }

    pub(super) fn on_stop_debug(
        &mut self,
        _: &StopDebug,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.stop_debug(window, cx);
    }

    pub(super) fn debug_root(&self, cx: &App) -> Option<PathBuf> {
        if crate::debug::on() {
            return None;
        }
        self.bench
            .read(cx)
            .project()
            .filter(|root| self.corvos.contains(*root))
            .or_else(|| self.terminals.read(cx).debugged().map(|(root, _)| root))
            .map(Path::to_path_buf)
    }

    pub(super) fn debug_item(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let stage = self.stage(cx);
        if stage.is_none() && self.debug_root(cx).is_none() {
            return None;
        }
        let keymap = Keymap::default();
        let tip = |what: &str, command: Command| match keymap.chord_of(command) {
            Some(chord) => format!("{what} ({})", keymap::shown(chord)),
            None => what.to_owned(),
        };
        let shell = cx.entity().downgrade();
        let does = |step: Step| {
            let shell = shell.clone();
            move |window: &mut Window, cx: &mut App| {
                shell.update(cx, |shell, cx| step(shell, window, cx)).ok();
            }
        };
        let danger = cx.theme().danger;
        let main = match stage {
            None => Action::new(
                "debug",
                Glyph::BugPlay,
                tip("Debug corvo", Command::StartDebug),
            )
            .label("Debug")
            .on_click(does(Self::start_debug)),
            Some(Stage::Building) => Action::new("debug", Glyph::Bug, "Show the build")
                .label("Building")
                .child(Spinner::new())
                .on_click(does(Self::show_debug)),
            Some(Stage::Running) => Action::new("debug", Glyph::Bug, "Show what corvo prints")
                .label("Debugging")
                .on_click(does(Self::show_debug)),
            Some(Stage::Failed) => Action::new("debug", Glyph::TriangleAlert, "Show the errors")
                .label("Build failed")
                .tint(danger)
                .on_click(does(Self::show_debug)),
            Some(Stage::Crashed) => {
                Action::new("debug", Glyph::TriangleAlert, "Show what corvo printed")
                    .label("corvo crashed")
                    .tint(danger)
                    .on_click(does(Self::show_debug))
            }
        };
        let restart = stage.map(|_| {
            Action::new(
                "debug-restart",
                Glyph::RotateCcw,
                tip("Rebuild and restart", Command::RestartDebug),
            )
            .on_click(does(Self::start_debug))
        });
        let stop = stage.and_then(Stage::program).map(|_| {
            Action::new(
                "debug-stop",
                Glyph::CircleStop,
                tip("Stop", Command::StopDebug),
            )
            .on_click(does(Self::stop_debug))
        });
        Some(
            h_flex()
                .gap_0p5()
                .child(main)
                .children(restart)
                .children(stop)
                .into_any_element(),
        )
    }

    fn stage(&self, cx: &App) -> Option<Stage> {
        self.terminals.read(cx).debugged().map(|(_, stage)| stage)
    }

    fn start_debug(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.debug_root(cx) else {
            let why = if crate::debug::on() {
                "This corvo is the one being debugged: debug from the first one"
            } else {
                "F5 debugs corvo: bring its repository in front"
            };
            notice::warn(why, window, cx);
            return;
        };
        self.terminals
            .update(cx, |terminals, cx| terminals.debug(&root, window, cx));
    }

    fn stop_debug(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.terminals
            .update(cx, |terminals, cx| terminals.halt(cx));
    }

    fn show_debug(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.terminals
            .update(cx, |terminals, cx| terminals.show_debug(window, cx));
        self.show_terminal(window, cx);
    }
}
