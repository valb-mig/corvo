use std::path::Path;
use std::rc::Rc;

use corvo_domain::keymap::Keymap;
use corvo_domain::{Palette, Toggled, Uuid};
use corvo_ui::keys::{OpenCommands, OpenPalette};
use corvo_ui::motion;
use gpui_kit::component::command::{Command, CommandItem};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex};
use gpui_kit::{
    AnimationExt as _, Context, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Styled as _, Window, div, px,
};

use crate::palette::{self, Listed, Offer};

use super::Shell;

// The room above the palette, under the window's bar.
const UNDER_BAR: f32 = 40.;
// How far the palette drops into place as it opens.
const DROP: f32 = 8.;

// What corvo's own palette asks for.
const COMMANDS: &str = "Switch workspace or project, open a window, run a command";

impl Shell {
    pub(super) fn on_open_palette(
        &mut self,
        _: &OpenPalette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_palette(Palette::Window, window, cx);
    }

    pub(super) fn on_open_commands(
        &mut self,
        _: &OpenCommands,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_palette(Palette::Corvo, window, cx);
    }

    // Opens the palette of the window in front, or corvo's own; the one open closes, and the
    // other one open takes its place, with nothing typed.
    pub(super) fn toggle_palette(
        &mut self,
        which: Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.scene.toggle_palette(which) {
            Toggled::Opened => self.open_palette(window, cx),
            Toggled::Closed => self.palette_closed(window, cx),
            Toggled::Switched => {
                self.palette
                    .update(cx, |palette, cx| palette.set_query("", window, cx));
                self.walk_for_palette(cx);
                cx.notify();
            }
        }
    }

    // The files the palette in front finds, walked off the main thread; corvo's own finds none.
    pub(super) fn walk_for_palette(&mut self, cx: &mut Context<Self>) {
        if self.scene.palette() == Some(Palette::Corvo) {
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
    pub(super) fn asking(&self, own: &'static str) -> &'static str {
        if self.scene.palette() == Some(Palette::Corvo) {
            COMMANDS
        } else {
            own
        }
    }

    // What corvo's own palette offers, found by what is typed in it.
    pub(super) fn commands(&self, cx: &Context<Self>) -> Vec<Offer> {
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
            debuggable: self.debug_root(cx).is_some(),
            debug: self.terminals.read(cx).debugged().map(|(_, stage)| stage),
        };
        palette::corvo(&cx.entity().downgrade(), of, &query)
    }

    // The palette opened, with nothing typed, the keys in it: the window in front's own, the
    // home's with only the home, which finds the files of every project, or corvo's.
    fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.before = window.focused(cx);
        self.palette
            .update(cx, |palette, cx| palette.set_query("", window, cx));
        let palette = self.palette.clone();
        palette.update(cx, |palette, cx| palette.focus(window, cx));
        self.walk_for_palette(cx);
        cx.notify();
    }

    // Closes the palette, the keys going back where they were.
    pub(super) fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.scene.close_palette() {
            self.palette_closed(window, cx);
        }
    }

    // The keys go back where they were before the palette opened.
    fn palette_closed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.before.take() {
            Some(before) => before.focus(window, cx),
            None => self.rest(window, cx),
        }
        cx.notify();
    }

    // Walks the files of every project linked off the main thread, for the home's palette,
    // unless the same projects were walked. Each path is shown from the folder its project is
    // in, so it starts with the project's name.
    pub(super) fn walk_home(&mut self, cx: &mut Context<Self>) {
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
    pub(super) fn walk(&mut self, cx: &mut Context<Self>) {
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

    // The home's palette, over the graph: the files of every project, Enter showing the one
    // picked on the graph and Ctrl+Enter opening it in the code.
    pub(super) fn home_palette(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        if self.scene.palette() == Some(Palette::Corvo) {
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

    // The palette under the bar: a search over what the window offers, the arrows and Enter or a
    // click to pick. A click anywhere else closes it. It drops a little into place as it opens,
    // fading in.
    pub(super) fn palette(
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
