use std::path::Path;

use corvo_domain::{Over, Palette, Share};
use corvo_ui::drawer::{self, Drawer};
use corvo_ui::framework_icon::{self, FrameworkIcon};
use corvo_ui::keys::{
    GitBranches, GitChanges, GitConflicts, GitHistory, GitNextRepo, GitPreviousRepo, GitStash,
    GitWorktrees,
};
use corvo_ui::language_icon::LanguageIcon;
use corvo_ui::motion;
use corvo_ui::statusbar::{Action, Popup, StatusBar};
use corvo_ui::window_bar::{PaletteField, WindowBar};
use gpui_kit::assets::IconName as Glyph;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, v_flex};
use gpui_kit::{
    AnimationExt as _, AnyElement, AnyView, App, Context, ElementId, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Render, StyleRefinement, Styled as _, Window,
    div, px,
};

use crate::palette::{self, Offer};
use crate::pane::git::Tab as GitTab;

use super::{Shell, Side};

// The room above and below a window over the home.
const GAP: f32 = 32.;
// How far a window rises into place as it opens.
const RISE: f32 = 12.;

impl Shell {
    // The code over the home: the tabs, and the panel floating on their right with the file tree,
    // the active file's outline nested under its row.
    pub(super) fn overlay(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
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
        let offers = self.scene.palette().map(|which| {
            if which == Palette::Corvo {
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
    pub(super) fn chat_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let subtitle = self.chats.read(cx).subtitle(cx);
        let bar = WindowBar::new(Glyph::MessageSquare, "Chat")
            .subtitle(subtitle)
            .panel(
                self.chats.read(cx).has_panel(),
                "Chats (Ctrl+B)",
                self.panel_button(cx),
            );
        let body = self.chats.clone().into_any_element();
        let offers = self.scene.palette().map(|which| {
            if which == Palette::Corvo {
                return self.commands(cx);
            }
            let query = self.palette.read(cx).query(cx).to_string();
            palette::chats(&self.chats, &self.agents, &query, cx)
        });
        let ask = (self.asking("Search chats or start one"), offers);
        self.window("chats", bar, body, ask, Self::close_chat, cx)
    }

    pub(super) fn git_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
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
        let offers = self.scene.palette().map(|which| {
            if which == Palette::Corvo {
                return self.commands(cx);
            }
            let query = self.palette.read(cx).query(cx).to_string();
            self.git.read(cx).offers(&query, cx)
        });
        let ask = (self.asking(tab.ask()), offers);
        self.window("git", bar, body, ask, Self::close_git, cx)
    }

    pub(super) fn terminal_overlay(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let terminals = self.terminals.read(cx);
        let bar = WindowBar::new(Glyph::Terminal, "Terminal")
            .subtitle(terminals.subtitle())
            .panel(
                terminals.has_panel(),
                "Terminals (Ctrl+B)",
                self.panel_button(cx),
            );
        let body = self.terminals.clone().into_any_element();
        let offers = self.scene.palette().map(|which| {
            if which == Palette::Corvo {
                return self.commands(cx);
            }
            let query = self.palette.read(cx).query(cx).to_string();
            palette::terminals(&self.terminals, self.scripts.read(cx).all(), &query, cx)
        });
        let ask = (self.asking("Find a terminal or run a script"), offers);
        self.window("terminal", bar, body, ask, Self::close_terminal, cx)
    }

    // A window over the home, which steps back behind a dimmed layer: its bar along the top, with
    // the field of its palette in the middle, and what it holds under it; the palette, while open,
    // under the bar with what it offers. Esc, the bar's × or a click on the dimmed home puts the
    // window away. Opening, the home dims and the window rises a little into place, fading in;
    // the dimmed layer is the same for every window, so going from one to another only brings the
    // new one in.
    pub(super) fn window(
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
                .update(cx, |shell, cx| {
                    shell.toggle_palette(Palette::Window, window, cx)
                })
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

    // The branch of the project in front, and how many files changed in its repository; a
    // click opens the git window.
    pub(super) fn git_item(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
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
    pub(super) fn scripts_item(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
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
    pub(super) fn missing_item(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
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
    pub(super) fn stack_item(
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
        } else {
            match self.scene.over() {
                Some(Over::Chat) => Some(self.chat_overlay(cx).into_any_element()),
                Some(Over::Git) => Some(self.git_overlay(cx).into_any_element()),
                Some(Over::Terminal) => Some(self.terminal_overlay(cx).into_any_element()),
                None if self.scene.palette().is_some() => {
                    Some(self.home_palette(cx).into_any_element())
                }
                None => None,
            }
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
        let terminal_tip = if self.scene.is(Over::Terminal) {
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
