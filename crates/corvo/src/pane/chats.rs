use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash as _, Hasher as _};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Duration;

use corvo_domain::{
    Chat, End, Entry, Message, Run, Status, Step, StepKind, ago, image_mime, images, links, shell,
    tally,
};
use corvo_ui::agent::{AgentLogo, Sign, diff_lines, step_glyph};
use corvo_ui::drawer::{self, Drawer};
use corvo_ui::field;
use corvo_ui::file_icon::FolderIcon;
use corvo_ui::spinner::Spinner;
use gpui_kit::assets::IconName as Glyph;
use gpui_kit::base::{SelectableText, TextSelection};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, ClipboardItem, Context, DispatchPhase, Div, ElementId,
    Entity, EventEmitter, FollowMode, FontWeight, HighlightStyle, HitboxBehavior, Hsla,
    InteractiveElement as _, IntoElement, ListAlignment, ListState, ObjectFit, ParentElement as _,
    Render, ScrollDelta, ScrollEvent, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled as _, StyledImage as _, StyledText, Subscription, WeakEntity, Window,
    canvas, div, img, list, prelude::*, px, relative,
};

use crate::agents::{Agents, now};
use crate::pane::dock::{Project, clock, one_line, relative as from_project};

pub enum Event {
    Type(PathBuf, String),
}

const OUTPUT: usize = 60;
const LINK: usize = 48;
// The side of an image sent in the chat.
const IMAGE: f32 = 120.;
// The lines a long message of the dev shows until it is unfolded.
const FOLDED: usize = 8;
// The group a message makes, so its copy button shows while the pointer is over it.
const ENTRY: &str = "entry";
// How long a copy button tells it copied.
const COPIED: Duration = Duration::from_millis(1500);

// The chats of the workspace in a window over the home: the picked chat's conversation, the
// agent bar over its foot, and the list of chats in a panel on its right, opened and
// closed with ctrl-b or the button of the window's bar. Its palette searches the chats and
// starts a new one.
pub struct ChatWindow {
    agents: Entity<Agents>,
    project: Project,
    workspace: SharedString,
    renaming: Option<(u64, Entity<field::State>, Subscription)>,
    deleting: Option<u64>,
    archived: bool,
    open: HashSet<(u64, String)>,
    // Groups of steps the dev opened or folded, by chat, entry and first part; the others are
    // open while the agent is at them.
    groups: HashMap<(u64, usize, usize), bool>,
    // The long messages of the dev shown whole, by chat and place in it.
    unfolded: HashSet<(u64, usize)>,
    // The message just copied, by chat and place in it: its button tells so for a moment.
    copied: Option<(u64, usize)>,
    // The conversation, drawn an entry at a time: only those in sight are laid out, so a long chat
    // scrolls as lightly as a short one. It follows what comes in while it is at its end.
    thread: ListState,
    // The chat the conversation shows, and how many rows it holds: each entry, then its foot.
    shown: Option<u64>,
    rows: usize,
    // The list of chats is open.
    panel: bool,
    _subs: Vec<Subscription>,
}

impl EventEmitter<Event> for ChatWindow {}

impl ChatWindow {
    pub fn new(
        agents: Entity<Agents>,
        project: Project,
        workspace: SharedString,
        cx: &mut Context<Self>,
    ) -> Self {
        let subs = vec![cx.observe(&agents, |_: &mut Self, _, cx| cx.notify())];
        // Drawn this far past the window, so the entries scrolling in are already laid out. Every
        // entry is measured once when the chat is shown, so the wheel goes as far as the chat does
        // however fast it turns; after that only those in sight are laid out again.
        let thread = ListState::new(0, ListAlignment::Top, px(800.)).measure_all();
        thread.set_follow_mode(FollowMode::Tail);
        Self {
            agents,
            project,
            workspace,
            renaming: None,
            deleting: None,
            archived: false,
            open: HashSet::new(),
            groups: HashMap::new(),
            unfolded: HashSet::new(),
            copied: None,
            thread,
            shown: None,
            rows: 0,
            panel: false,
            _subs: subs,
        }
    }

    // Opened again: the chat stands as it was left, at its end while held there, or where the dev
    // scrolled up to.
    pub fn shown(&mut self, cx: &mut Context<Self>) {
        cx.notify();
    }

    // The conversation is held at its end, following what comes in, until the dev scrolls up to
    // read; it stays where it was left from then on, the window closed and opened again too.
    fn to_end(&self) {
        self.thread.set_follow_mode(FollowMode::Tail);
    }

    // The dev scrolled up from the end: what comes in doesn't move the conversation, and a button
    // over the agent bar takes it back to the end.
    pub fn is_behind(&self) -> bool {
        self.rows > 0
            && !self.thread.is_following_tail()
            && self.thread.is_scrolled_to_end() != Some(true)
    }

    // Back to the end, held there again.
    pub fn hold_at_end(&mut self, cx: &mut Context<Self>) {
        self.to_end();
        cx.notify();
    }

    // The rows of the conversation as the chat in front has them: another chat starts over from
    // its end; entries that came in are added, the foot after them measured again. A message the
    // dev sent holds the conversation at its end again, to see what comes of it.
    fn sync(&mut self, cx: &App) {
        let chat = self.agents.read(cx).active();
        let id = chat.map(Chat::id);
        let rows = chat
            .filter(|chat| chat.turns() > 0)
            .map_or(0, |chat| chat.entries().len() + 1);
        if id != self.shown || rows < self.rows {
            self.shown = id;
            self.thread.reset(rows);
            self.to_end();
        } else if rows > self.rows {
            match self.rows.checked_sub(1) {
                Some(foot) => self.thread.splice(foot..self.rows, rows - foot),
                None => self.thread.splice(0..0, rows),
            }
            let came = self.rows.saturating_sub(1);
            let sent = chat.is_some_and(|chat| {
                chat.entries()[came..]
                    .iter()
                    .any(|entry| matches!(entry, Entry::You(_)))
            });
            if sent {
                self.to_end();
            }
        }
        self.rows = rows;
    }

    // What a message says goes to the clipboard, its button telling so for a moment.
    fn copy(&mut self, chat: u64, ix: usize, cx: &mut Context<Self>) {
        let Some(text) = said(&self.agents, chat, ix, cx) else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        let key = (chat, ix);
        self.copied = Some(key);
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED).await;
            this.update(cx, |this, cx| {
                if this.copied == Some(key) {
                    this.copied = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    // The button that copies a message, there while the pointer is over the message.
    fn copy_button(
        &self,
        chat: u64,
        ix: usize,
        view: &WeakEntity<Self>,
    ) -> impl IntoElement + use<> {
        let copied = self.copied == Some((chat, ix));
        let view = view.clone();
        div()
            .flex_shrink_0()
            .when(!copied, |button| {
                button
                    .invisible()
                    .group_hover(ENTRY, |button| button.visible())
            })
            .child(
                Button::new(ElementId::Name(format!("copy-{chat}-{ix}").into()))
                    .ghost()
                    .xsmall()
                    .icon(if copied { Glyph::Check } else { Glyph::Copy })
                    .tooltip(if copied { "Copied" } else { "Copy" })
                    .on_click(move |_, _, cx| {
                        view.update(cx, |this, cx| this.copy(chat, ix, cx)).ok();
                    }),
            )
    }

    // A right click over a message copies the words selected in it, or the whole of it.
    fn copy_menu(
        &self,
        chat: u64,
        ix: usize,
        whole: &'static str,
        view: &WeakEntity<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
        let view = view.clone();
        let agents = self.agents.clone();
        move |menu, window, cx| {
            let view = view.clone();
            let mut menu = selection(menu, window, cx).item(
                PopupMenuItem::new(whole)
                    .icon(Glyph::Copy)
                    .on_click(move |_, _, cx| {
                        view.update(cx, |this, cx| this.copy(chat, ix, cx)).ok();
                    }),
            );
            let text = said(&agents, chat, ix, cx).unwrap_or_default();
            for link in links(&text) {
                let link = link.to_owned();
                menu = menu.item(
                    PopupMenuItem::new(format!("Copy {}", short(&link)))
                        .icon(Glyph::Copy)
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(link.clone()));
                        }),
                );
            }
            menu
        }
    }

    // A right click over a step copies what it ran, touched or printed, read as it is then.
    fn step_menu(
        &self,
        chat: u64,
        step: &str,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
        let agents = self.agents.clone();
        let step = step.to_owned();
        move |menu, window, cx| {
            let mut menu = selection(menu, window, cx);
            let found = agents
                .read(cx)
                .chats()
                .get(chat)
                .and_then(|chat| chat.step(&step))
                .map(copies)
                .unwrap_or_default();
            for (label, text) in found {
                menu = menu.item(PopupMenuItem::new(label).icon(Glyph::Copy).on_click(
                    move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(text.clone())),
                ));
            }
            menu
        }
    }

    pub fn aside(&self) -> Option<f32> {
        self.panel.then_some(drawer::WIDTH)
    }

    // Opens the list of chats, or closes it; tells whether it is open now.
    pub fn toggle_panel(&mut self, cx: &mut Context<Self>) -> bool {
        self.panel = !self.panel;
        // Closed, a name being typed is kept, as when the field is left.
        if !self.panel {
            self.renamed(cx);
            self.deleting = None;
        }
        cx.notify();
        self.panel
    }

    pub fn pick(&mut self, id: u64, cx: &mut Context<Self>) {
        self.deleting = None;
        self.agents.update(cx, |agents, cx| agents.pick(id, cx));
        self.to_end();
    }

    pub fn new_chat(&mut self, cx: &mut Context<Self>) {
        let project = (self.project)(cx);
        self.agents
            .update(cx, |agents, cx| agents.new_chat(&project, cx));
    }

    fn rename(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(title) = self
            .agents
            .read(cx)
            .chats()
            .get(id)
            .map(|chat| chat.title().to_owned())
        else {
            return;
        };
        let state = cx.new(|cx| field::state("Chat name", window, cx));
        state.update(cx, |state, cx| {
            state.set_value(title, window, cx);
            state.select_all(window, cx);
            state.focus(window, cx);
        });
        let sub = cx.subscribe_in(&state, window, |this, _, event, _, cx| {
            if matches!(event, field::Event::PressEnter { .. } | field::Event::Blur) {
                this.renamed(cx);
            }
        });
        self.renaming = Some((id, state, sub));
        cx.notify();
    }

    // The name typed in goes to the chat; a blank one leaves it as it was.
    fn renamed(&mut self, cx: &mut Context<Self>) {
        let Some((id, state, _)) = self.renaming.take() else {
            return;
        };
        let title = state.read(cx).value().to_string();
        self.agents
            .update(cx, |agents, cx| agents.rename(id, &title, cx));
    }

    // The workspace and how many chats it has, for the window's bar.
    pub fn subtitle(&self, cx: &App) -> String {
        let chats = self.agents.read(cx).chats();
        let count = match chats.list().filter(|chat| !chat.is_archived()).count() {
            1 => "1 chat".to_owned(),
            live => format!("{live} chats"),
        };
        format!("{} · {count}", self.workspace)
    }

    fn list(&self, cx: &mut Context<Self>) -> Drawer {
        let theme = cx.theme();
        let agents = self.agents.read(cx);
        let chats = agents.chats();
        let active = chats.active_id();
        let now = now();
        let today = midnight(now);

        let mut groups: Vec<(&str, Vec<&Chat>)> = vec![
            ("Today", Vec::new()),
            ("Yesterday", Vec::new()),
            ("Earlier", Vec::new()),
        ];
        let mut archived = Vec::new();
        for chat in chats.list() {
            if chat.is_archived() {
                archived.push(chat);
            } else if chat.updated() >= today {
                groups[0].1.push(chat);
            } else if chat.updated() >= today.saturating_sub(86_400) {
                groups[1].1.push(chat);
            } else {
                groups[2].1.push(chat);
            }
        }

        let view = cx.entity().downgrade();
        let mut rows: Vec<AnyElement> = Vec::new();
        for (name, items) in groups {
            if items.is_empty() {
                continue;
            }
            rows.push(group(name, cx).into_any_element());
            for chat in items {
                rows.push(self.row(chat, active, now, &view, cx));
            }
        }
        if !archived.is_empty() {
            let open = self.archived;
            let toggle = view.clone();
            rows.push(
                div()
                    .id("archived")
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .px_2()
                    .pt_3()
                    .pb_1()
                    .cursor_pointer()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .on_click(move |_, _, cx| {
                        toggle
                            .update(cx, |this, cx| {
                                this.archived = !this.archived;
                                cx.notify();
                            })
                            .ok();
                    })
                    .child(
                        Icon::new(if open {
                            Glyph::ChevronDown
                        } else {
                            Glyph::ChevronRight
                        })
                        .size(px(11.)),
                    )
                    .child(format!("ARCHIVED · {}", archived.len()))
                    .into_any_element(),
            );
            if open {
                for chat in archived {
                    rows.push(self.row(chat, active, now, &view, cx));
                }
            }
        }

        Drawer::new("chat-panel").child(
            div()
                .id("chat-list")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px_2()
                .pt_1()
                .pb_3()
                .children(rows),
        )
    }

    fn row(
        &self,
        chat: &Chat,
        active: Option<u64>,
        now: u64,
        view: &WeakEntity<Self>,
        cx: &App,
    ) -> AnyElement {
        let theme = cx.theme();
        let id = chat.id();
        let on = Some(id) == active;
        let renaming = self
            .renaming
            .as_ref()
            .filter(|(which, _, _)| *which == id)
            .map(|(_, state, _)| state.clone());
        let title: AnyElement = match renaming {
            Some(state) => Input::new(&state).xsmall().into_any_element(),
            None => div()
                .min_w_0()
                .truncate()
                .text_sm()
                .text_color(if chat.is_archived() {
                    theme.muted_foreground
                } else {
                    theme.foreground
                })
                .child(chat.title().to_owned())
                .into_any_element(),
        };

        let second: AnyElement = if self.deleting == Some(id) {
            let (cancel, delete) = (view.clone(), view.clone());
            h_flex()
                .gap_1()
                .child(
                    div()
                        .flex_1()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("Delete this chat?"),
                )
                .child(
                    Button::new(("cancel-delete", id))
                        .ghost()
                        .xsmall()
                        .label("Cancel")
                        .on_click(move |_, _, cx| {
                            cancel
                                .update(cx, |this, cx| {
                                    this.deleting = None;
                                    cx.notify();
                                })
                                .ok();
                        }),
                )
                .child(
                    Button::new(("delete", id))
                        .danger()
                        .xsmall()
                        .label("Delete")
                        .on_click(move |_, _, cx| {
                            delete
                                .update(cx, |this, cx| {
                                    this.deleting = None;
                                    this.agents.update(cx, |agents, cx| agents.delete(id, cx));
                                })
                                .ok();
                        }),
                )
                .into_any_element()
        } else {
            h_flex()
                .gap_1p5()
                .min_w_0()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(folder(chat.project()))
                .child("·")
                .child(div().flex_1().min_w_0().child(status(chat, cx)))
                .into_any_element()
        };

        let menu = {
            let view = view.clone();
            let archived = chat.is_archived();
            move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
                let (rename, archive, delete) = (view.clone(), view.clone(), view.clone());
                menu.item(PopupMenuItem::new("Rename").icon(Glyph::Pencil).on_click(
                    move |_, window, cx| {
                        rename
                            .update(cx, |this, cx| this.rename(id, window, cx))
                            .ok();
                    },
                ))
                .item(
                    PopupMenuItem::new(if archived { "Unarchive" } else { "Archive" })
                        .icon(if archived {
                            Glyph::ArchiveRestore
                        } else {
                            Glyph::Archive
                        })
                        .on_click(move |_, _, cx| {
                            archive
                                .update(cx, |this, cx| {
                                    this.agents
                                        .update(cx, |agents, cx| agents.archive(id, !archived, cx));
                                })
                                .ok();
                        }),
                )
                .separator()
                .item(
                    PopupMenuItem::new("Delete…")
                        .icon(Glyph::Trash)
                        .on_click(move |_, _, cx| {
                            delete
                                .update(cx, |this, cx| {
                                    this.deleting = Some(id);
                                    cx.notify();
                                })
                                .ok();
                        }),
                )
            }
        };

        let pick = view.clone();
        div()
            .id(("chat", id))
            .group("chat-row")
            .flex()
            .flex_col()
            .gap(px(3.))
            .px_2()
            .py(px(7.))
            .rounded(px(8.))
            .cursor_pointer()
            .hover(|row| row.bg(theme.muted))
            .when(on, |row| row.bg(theme.secondary))
            .on_click(move |_, _, cx| {
                pick.update(cx, |this, cx| this.pick(id, cx)).ok();
            })
            .context_menu({
                let menu = menu.clone();
                move |popup, window, cx| menu(popup, window, cx)
            })
            .child(
                h_flex()
                    .gap_2()
                    .min_w_0()
                    .child(AgentLogo::new(chat.agent().to_owned()).size(px(18.)))
                    .child(div().flex_1().min_w_0().child(title))
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .group_hover("chat-row", |when| when.invisible())
                            .child(ago(chat.updated(), now)),
                    )
                    .child(
                        div()
                            .absolute()
                            .right(px(6.))
                            .top(px(5.))
                            .invisible()
                            .group_hover("chat-row", |more| more.visible())
                            .child(
                                Button::new(("more", id))
                                    .ghost()
                                    .xsmall()
                                    .icon(Glyph::Ellipsis)
                                    .dropdown_menu(menu),
                            ),
                    ),
            )
            .child(div().pl(px(26.)).min_w_0().child(second))
            .into_any_element()
    }

    fn conversation(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let agents = self.agents.read(cx);
        let chat = agents.active();
        let agent = chat.map_or_else(|| agents.agent().to_owned(), |chat| chat.agent().to_owned());
        let name = agents.agent_name(&agent);
        let model = agents
            .options()
            .and_then(|options| options.model.as_ref())
            .map(|model| model.name().to_owned());
        let turns = chat.map_or(0, Chat::turns);
        let mut sub = vec![name.clone()];
        sub.extend(model);
        sub.push(match turns {
            0 => "new".to_owned(),
            1 => "1 turn".to_owned(),
            n => format!("{n} turns"),
        });
        let title = chat.map_or_else(|| "New chat".to_owned(), |chat| chat.title().to_owned());
        let place = chat.map_or_else(|| (self.project)(cx), |chat| chat.project().to_path_buf());

        let body: AnyElement = match chat.filter(|chat| chat.turns() > 0) {
            Some(_) => list(
                self.thread.clone(),
                cx.processor(|this, ix, _, cx| this.thread_row(ix, cx)),
            )
            .size_full()
            .into_any_element(),
            None => v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap_2()
                .pb(px(140.))
                .child(AgentLogo::new(agent.clone()).size(px(36.)))
                .child(
                    div()
                        .mt_2()
                        .text_base()
                        .font_weight(FontWeight::MEDIUM)
                        .child(format!("New chat in {}", self.workspace)),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(format!(
                            "Ask {name} below. The chat stays with this workspace."
                        )),
                )
                .into_any_element(),
        };

        v_flex()
            .size_full()
            .child(
                h_flex()
                    .h(px(44.))
                    .flex_shrink_0()
                    .pl_4()
                    .pr_2()
                    .gap_2()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(AgentLogo::new(agent))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .truncate()
                            .child(title),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .px_1p5()
                            .py_0p5()
                            .rounded(px(6.))
                            .bg(theme.muted)
                            .text_xs()
                            .text_color(theme.foreground)
                            .child(folder(&place)),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(sub.join(" · ")),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(wheel(self.thread.clone()))
                    .child(body),
            )
    }

    // What the dev wrote: the images above and the words under them,
    // a long message folded to its first lines.
    fn you(
        &self,
        chat: u64,
        message: &Message,
        ix: usize,
        view: &WeakEntity<Self>,
        cx: &App,
    ) -> AnyElement {
        let theme = cx.theme();
        let (border, secondary) = (theme.border, theme.secondary);
        let images = (!message.images.is_empty()).then(|| {
            h_flex()
                .max_w(relative(0.78))
                .flex_wrap()
                .justify_end()
                .gap_2()
                .children(message.images.iter().enumerate().map(|(n, path)| {
                    let id = ElementId::Name(format!("image-{ix}-{n}").into());
                    thumb(id, path.clone(), cx)
                }))
        });
        let key = (chat, ix);
        let long = is_long(&message.text);
        let folded = long && !self.unfolded.contains(&key);
        let text = (!message.text.is_empty()).then(|| {
            h_flex()
                .w_full()
                .justify_end()
                .items_end()
                .gap_1()
                .child(self.copy_button(chat, ix, view))
                .child(
                    div()
                        .min_w_0()
                        .max_w(relative(0.78))
                        .px(px(14.))
                        .py(px(10.))
                        .rounded(px(12.))
                        .bg(secondary)
                        .border_1()
                        .border_color(border)
                        .text_sm()
                        .when(folded, |text| text.overflow_hidden().line_clamp(FOLDED))
                        .child(SelectableText::new(
                            ElementId::Name(format!("said-{chat}-{ix}").into()),
                            message.text.clone(),
                        )),
                )
        });
        let fold = long.then(|| {
            let view = view.clone();
            Button::new(ElementId::Name(format!("fold-{chat}-{ix}").into()))
                .ghost()
                .xsmall()
                .label(if folded { "Show more" } else { "Show less" })
                .on_click(move |_, _, cx| {
                    view.update(cx, |this, cx| {
                        if !this.unfolded.remove(&key) {
                            this.unfolded.insert(key);
                        }
                        cx.notify();
                    })
                    .ok();
                })
        });
        let entry = v_flex()
            .id(ElementId::Name(format!("you-{chat}-{ix}").into()))
            .group(ENTRY)
            .items_end()
            .gap_2()
            .children(images)
            .children(text)
            .children(fold);
        if message.text.is_empty() {
            return entry.into_any_element();
        }
        entry
            .context_menu(self.copy_menu(chat, ix, "Copy message", view))
            .into_any_element()
    }

    // A row of the conversation, as the list asks for it while laying out what is in sight: an
    // entry, or the foot after the last one. Each sits in the column the conversation reads in,
    // the room above it keeping the entries apart.
    fn thread_row(&self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.entity().downgrade();
        let agents = self.agents.read(cx);
        let Some(chat) = agents.active() else {
            return div().into_any_element();
        };
        let column = v_flex().w_full().max_w(px(780.)).mx_auto().px_6();
        let column = match chat.entries().get(ix) {
            Some(entry) => {
                let column = if ix == 0 {
                    column.pt_8()
                } else {
                    column.pt_5()
                };
                column.child(self.entry(chat, agents, ix, entry, &view, cx))
            }
            None => column
                .pb(px(168.))
                .children(self.waiting(chat, cx).map(|row| div().pt_5().child(row))),
        };
        // A row is laid out on its own: the column centres in the width of one around it.
        div().w_full().child(column).into_any_element()
    }

    fn entry(
        &self,
        chat: &Chat,
        agents: &Agents,
        ix: usize,
        entry: &Entry,
        view: &WeakEntity<Self>,
        cx: &App,
    ) -> AnyElement {
        let theme = cx.theme();
        let working = chat.is_working();
        let count = chat.entries().len();
        match entry {
            Entry::You(message) => self.you(chat.id(), message, ix, view, cx),
            Entry::Switch(agent) => h_flex()
                .gap_2()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(div().flex_1().h(px(1.)).bg(theme.border))
                .child(AgentLogo::new(agent.clone()).size(px(16.)))
                .child(format!("Switched to {}", agents.agent_name(agent)))
                .child(div().flex_1().h(px(1.)).bg(theme.border))
                .into_any_element(),
            Entry::Reply(reply) => {
                let live = working && ix + 1 == count;
                let runs = reply.runs();
                let last = runs.len().saturating_sub(1);
                let said = runs.iter().any(|run| matches!(run, Run::Text(..)));
                let parts = runs.iter().enumerate().map(|(n, run)| match run {
                    Run::Text(at, text) => v_flex()
                        .gap_2()
                        .child(prose(
                            ElementId::Name(format!("text-{}-{ix}-{at}", chat.id()).into()),
                            text,
                            chat.project(),
                            view,
                            cx,
                        ))
                        .children(pictures(chat, images(text), (ix, *at), cx))
                        .into_any_element(),
                    Run::Steps(at, steps) => {
                        let group = match steps.as_slice() {
                            [step] => self.step(chat, step, live, Rail::default(), view, cx),
                            _ => self.steps(
                                chat,
                                (ix, *at),
                                steps,
                                live,
                                live && n == last,
                                view,
                                cx,
                            ),
                        };
                        let seen = steps
                            .iter()
                            .filter(|step| touches(step))
                            .filter_map(|step| step.target());
                        v_flex()
                            .gap_2()
                            .child(group)
                            .children(pictures(chat, seen, (ix, *at), cx))
                            .into_any_element()
                    }
                });
                let foot: Option<AnyElement> = match reply.end() {
                    Some(end) => {
                        let (glyph, tint) = match end {
                            End::Done => (Glyph::Check, theme.success),
                            End::Stopped => (Glyph::Square, theme.muted_foreground),
                            End::Failed(_) => (Glyph::CircleAlert, theme.danger),
                        };
                        Some(
                            h_flex()
                                .gap_1p5()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(Icon::new(glyph).size(px(12.)).text_color(tint))
                                .child(format!("{} · {}", reply.summary(), clock(reply.secs())))
                                .when(said, |foot| {
                                    foot.child(self.copy_button(chat.id(), ix, view))
                                })
                                .into_any_element(),
                        )
                    }
                    None if live
                        && (agents.is_thinking(chat.id())
                            || !reply.steps().any(|step| {
                                matches!(step.status(), Status::Pending | Status::Running)
                            })) =>
                    {
                        Some(
                            h_flex()
                                .gap_2()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(Spinner::new())
                                .child("Thinking…")
                                .into_any_element(),
                        )
                    }
                    None => None,
                };
                let unasked = reply.is_unasked().then(|| {
                    div()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child("Went on by itself")
                });
                let entry = h_flex()
                    .id(ElementId::Name(format!("reply-{}-{ix}", chat.id()).into()))
                    .group(ENTRY)
                    .items_start()
                    .gap_3()
                    .child(AgentLogo::new(reply.agent().to_owned()))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_2()
                            .children(unasked)
                            .children(parts)
                            .children(foot),
                    );
                if !said {
                    return entry.into_any_element();
                }
                entry
                    .context_menu(self.copy_menu(chat.id(), ix, "Copy reply", view))
                    .into_any_element()
            }
        }
    }

    // Once the agent is done, what it left in the background still runs: it comes back to the
    // chat when that ends.
    fn waiting(&self, chat: &Chat, cx: &App) -> Option<impl IntoElement + use<>> {
        let theme = cx.theme();
        let background = chat.background().count();
        (!chat.is_working() && background > 0).then(|| {
            h_flex()
                .gap_3()
                // Under the words of the replies, past the width of the agent's logo.
                .child(div().w(px(20.)).flex_shrink_0())
                .child(
                    h_flex()
                        .gap_2()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(Spinner::new())
                        .child(match background {
                            1 => "1 command still running in the background".to_owned(),
                            n => format!("{n} commands still running in the background"),
                        }),
                )
        })
    }

    // Steps taken one after another, under a line that tells what they did. The group is open
    // while the agent is at it and folds once the agent says something after it, unless the dev
    // opened or folded it.
    #[allow(clippy::too_many_arguments)]
    fn steps(
        &self,
        chat: &Chat,
        (entry, at): (usize, usize),
        steps: &[&Step],
        live: bool,
        tail: bool,
        view: &WeakEntity<Self>,
        cx: &App,
    ) -> AnyElement {
        let theme = cx.theme();
        let key = (chat.id(), entry, at);
        let busy = steps.iter().any(|step| {
            step.in_background()
                || live && matches!(step.status(), Status::Pending | Status::Running)
        });
        let asking = steps.iter().any(|step| step.ask().is_some());
        let open = self
            .groups
            .get(&key)
            .copied()
            .unwrap_or(tail || busy || asking);
        let failed = steps
            .iter()
            .filter(|step| step.status() == Status::Failed)
            .count();
        let (add, del) = steps
            .iter()
            .filter(|step| step.kind() == StepKind::Edit)
            .fold((0, 0), |(add, del), step| {
                let (more, less) = step.lines();
                (add + more, del + less)
            });
        let clauses = tally(steps);
        let first = clauses.first().map_or(0, String::len);

        let toggle = view.clone();
        let head = h_flex()
            .id(ElementId::Name(
                format!("steps-{}-{entry}-{at}", chat.id()).into(),
            ))
            .gap_2()
            .h(px(28.))
            .px_2()
            .mx(px(-8.))
            .rounded(px(6.))
            .text_xs()
            .text_color(theme.muted_foreground)
            .cursor_pointer()
            .hover(|head| head.bg(theme.muted))
            .on_click(move |_, _, cx| {
                toggle
                    .update(cx, |this, cx| {
                        this.groups.insert(key, !open);
                        cx.notify();
                    })
                    .ok();
            })
            .child(
                div()
                    .w(px(RAIL))
                    .flex_shrink_0()
                    .flex()
                    .justify_center()
                    .child(
                        Icon::new(if open {
                            Glyph::ChevronDown
                        } else {
                            Glyph::ChevronRight
                        })
                        .size(px(12.)),
                    ),
            )
            .child(div().flex_1().min_w_0().truncate().child(
                StyledText::new(clauses.join(", ")).with_highlights([(
                    0..first,
                    HighlightStyle {
                        color: Some(bright(cx)),
                        font_weight: Some(FontWeight::MEDIUM),
                        ..Default::default()
                    },
                )]),
            ))
            .when(add + del > 0, |head| {
                head.child(div().text_color(theme.success).child(format!("+{add}")))
                    .child(div().text_color(theme.danger).child(format!("−{del}")))
            })
            .when(failed > 0, |head| {
                head.child(
                    div()
                        .text_color(theme.danger)
                        .child(format!("{failed} failed")),
                )
            })
            .when(busy, |head| head.child(Spinner::new()));
        let count = steps.len();
        let list = open.then(|| {
            v_flex().children(steps.iter().enumerate().map(|(n, step)| {
                let rail = Rail {
                    above: n > 0,
                    below: n + 1 < count,
                };
                self.step(chat, step, live, rail, view, cx)
            }))
        });
        v_flex().child(head).children(list).into_any_element()
    }

    // One step in a line, under the words of the agent: smaller and greyer than them, its glyph in
    // the color of how it went. A command reads in mono, the programs it runs brighter; a file, as
    // the verb and its path. It opens on its change, or on the command and what it printed. On a
    // group's rail, the line goes up and down from its glyph.
    fn step(
        &self,
        chat: &Chat,
        step: &Step,
        live: bool,
        rail: Rail,
        view: &WeakEntity<Self>,
        cx: &App,
    ) -> AnyElement {
        let theme = cx.theme();
        let (muted, bright, faint) = (theme.muted_foreground, bright(cx), faint(cx));
        let key = (chat.id(), step.id().to_owned());
        let open = self.open.contains(&key);
        let command = (step.kind() == StepKind::Run)
            .then(|| step.target())
            .flatten()
            .map(str::to_owned);
        let foldable =
            !step.diffs().is_empty() || !step.output().trim().is_empty() || command.is_some();
        let background = step.in_background();
        let running =
            background || live && matches!(step.status(), Status::Pending | Status::Running);
        let ask = step.ask().cloned();
        let failed = step.status() == Status::Failed;
        let voice = if ask.is_some() { theme.warning } else { muted };

        let lead: AnyElement = if running && ask.is_none() {
            Spinner::new().into_any_element()
        } else {
            let (glyph, tint) = if ask.is_some() {
                (step_glyph(step.kind()), theme.warning)
            } else if failed {
                (Glyph::CircleAlert, theme.danger)
            } else {
                (step_glyph(step.kind()), faint)
            };
            Icon::new(glyph)
                .size(px(13.))
                .text_color(tint)
                .into_any_element()
        };
        let mono = |text: String| {
            div()
                .min_w_0()
                .truncate()
                .font_family(theme.mono_font_family.clone())
                .text_size(px(11.5))
                .text_color(faint)
                .child(text)
        };
        let label: AnyElement = match label(step, chat) {
            Label::Command(command) => {
                let program = if running { theme.foreground } else { bright };
                let marks = command_marks(&command).into_iter().map(|(range, mark)| {
                    let color = match mark {
                        Mark::Program => program,
                        Mark::Flag => faint,
                    };
                    (
                        range,
                        HighlightStyle {
                            color: Some(color),
                            ..Default::default()
                        },
                    )
                });
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(theme.mono_font_family.clone())
                    .text_size(px(11.5))
                    .text_color(muted)
                    .child(StyledText::new(command).with_highlights(marks))
                    .into_any_element()
            }
            Label::Path { verb, path } => {
                let base = path.rfind('/').map_or(0, |at| at + 1);
                let end = path.len();
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1p5()
                    .when(!verb.is_empty(), |line| {
                        line.child(div().flex_shrink_0().text_color(voice).child(verb))
                    })
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_family(theme.mono_font_family.clone())
                            .text_size(px(11.5))
                            .text_color(faint)
                            .child(StyledText::new(path).with_highlights([(
                                base..end,
                                HighlightStyle {
                                    color: Some(bright),
                                    ..Default::default()
                                },
                            )])),
                    )
                    .into_any_element()
            }
            Label::Plain { title, target } => h_flex()
                .flex_1()
                .min_w_0()
                .gap_1p5()
                .child(
                    div()
                        .flex_shrink_0()
                        .max_w(relative(0.6))
                        .truncate()
                        .text_color(voice)
                        .child(title),
                )
                .children(target.map(mono))
                .into_any_element(),
        };
        let extra = if matches!(step.kind(), StepKind::Edit) && !step.diffs().is_empty() {
            let (add, del) = step.lines();
            Some(
                h_flex()
                    .gap_1()
                    .child(div().text_color(theme.success).child(format!("+{add}")))
                    .child(div().text_color(theme.danger).child(format!("−{del}")))
                    .into_any_element(),
            )
        } else if failed {
            Some(
                div()
                    .text_color(theme.danger)
                    .child("failed")
                    .into_any_element(),
            )
        } else if background {
            Some(
                div()
                    .flex_shrink_0()
                    .child("in the background")
                    .into_any_element(),
            )
        } else {
            None
        };

        let toggle = view.clone();
        let row_key = key.clone();
        let mut row = h_flex()
            .id(ElementId::Name(
                format!("step-{}-{}", chat.id(), step.id()).into(),
            ))
            .gap_2()
            .min_h(px(26.))
            .px_2()
            .mx(px(-8.))
            .rounded(px(6.))
            .text_xs()
            .text_color(muted)
            .child(
                div()
                    .w(px(RAIL))
                    .flex_shrink_0()
                    .flex()
                    .justify_center()
                    .child(lead),
            )
            .child(label)
            .children(extra);
        if foldable {
            row = row
                .cursor_pointer()
                .hover(|row| row.bg(theme.muted))
                .on_click(move |_, _, cx| {
                    let key = row_key.clone();
                    toggle
                        .update(cx, |this, cx| {
                            if !this.open.remove(&key) {
                                this.open.insert(key);
                            }
                            cx.notify();
                        })
                        .ok();
                })
                .child(
                    Icon::new(if open {
                        Glyph::ChevronDown
                    } else {
                        Glyph::ChevronRight
                    })
                    .size(px(12.))
                    .text_color(faint),
                );
        }
        if let Some(ask) = &ask {
            let buttons = ask.options.iter().enumerate().map(|(ix, answer)| {
                let agents = self.agents.clone();
                let (chat, step_id, ask_id, option) =
                    (chat.id(), step.id().to_owned(), ask.id, answer.id.clone());
                let button = Button::new(ElementId::Name(
                    format!("answer-{}-{}-{ix}", chat, step.id()).into(),
                ))
                .xsmall()
                .label(answer.name.clone())
                .on_click(move |_, _, cx| {
                    agents.update(cx, |agents, cx| {
                        agents.answer(chat, &step_id, ask_id, Some(&option), cx);
                    });
                });
                if answer.allow {
                    button.warning()
                } else {
                    button.ghost()
                }
            });
            row = row.child(h_flex().gap_1().children(buttons));
        }

        // A command still running shows the last line it printed.
        let tail = (running && !open)
            .then(|| {
                unfence(step.output())
                    .lines()
                    .rev()
                    .find(|line| !line.trim().is_empty())
            })
            .flatten()
            .map(|line| {
                div()
                    .ml(px(RAIL + 8.))
                    .mb_1()
                    .truncate()
                    .font_family(theme.mono_font_family.clone())
                    .text_size(px(11.))
                    .text_color(faint)
                    .child(line.trim_end().to_owned())
            });

        let body: Option<AnyElement> = (open && foldable).then(|| {
            if !step.diffs().is_empty() {
                v_flex()
                    .ml(px(RAIL + 8.))
                    .mb_2()
                    .gap_2()
                    .children(step.diffs().iter().map(|diff| {
                        let lines = diff_lines(diff.old.as_deref().unwrap_or(""), &diff.new);
                        v_flex()
                            .rounded(px(8.))
                            .border_1()
                            .border_color(theme.border)
                            .bg(theme.background)
                            .overflow_hidden()
                            .font_family(theme.mono_font_family.clone())
                            .text_size(px(11.5))
                            .child(
                                div()
                                    .px_3()
                                    .py_1()
                                    .border_b_1()
                                    .border_color(theme.border)
                                    .text_color(muted)
                                    .child(from_project(&diff.path.display().to_string(), chat)),
                            )
                            .children(lines.into_iter().map(|(sign, text)| {
                                let (mark, bg) = match sign {
                                    Sign::Add => ("+", Some(theme.success.opacity(0.1))),
                                    Sign::Del => ("−", Some(theme.danger.opacity(0.1))),
                                    Sign::Same => (" ", None),
                                };
                                h_flex()
                                    .when_some(bg, |line, bg| line.bg(bg))
                                    .child(
                                        div()
                                            .w(px(18.))
                                            .flex_shrink_0()
                                            .text_center()
                                            .text_color(muted)
                                            .child(mark),
                                    )
                                    .child(div().whitespace_nowrap().child(text))
                            }))
                    }))
                    .into_any_element()
            } else if let Some(command) = command.clone() {
                // The command whole, as typed in a terminal, and what it printed under it.
                let copy = command.clone();
                let output = step.output().trim_end();
                v_flex()
                    .ml(px(RAIL + 8.))
                    .mb_2()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .overflow_hidden()
                    .font_family(theme.mono_font_family.clone())
                    .text_size(px(11.5))
                    .child(
                        h_flex()
                            .items_start()
                            .gap_2()
                            .pl_3()
                            .pr_1()
                            .py_1()
                            .child(div().py(px(3.)).text_color(theme.success).child("$"))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .py(px(3.))
                                    .text_color(bright)
                                    .child(SelectableText::new(
                                        ElementId::Name(
                                            format!("command-{}-{}", chat.id(), step.id()).into(),
                                        ),
                                        command,
                                    )),
                            )
                            .child(
                                Button::new(ElementId::Name(
                                    format!("copy-{}-{}", chat.id(), step.id()).into(),
                                ))
                                .ghost()
                                .xsmall()
                                .icon(Glyph::Copy)
                                .tooltip("Copy command")
                                .on_click(move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                                }),
                            ),
                    )
                    .when(!output.is_empty(), |term| {
                        term.child(div().px_3().pb_2().text_color(muted).child(
                            SelectableText::new(
                                ElementId::Name(
                                    format!("output-{}-{}", chat.id(), step.id()).into(),
                                ),
                                cut(output),
                            ),
                        ))
                    })
                    .into_any_element()
            } else {
                div()
                    .ml(px(RAIL + 8.))
                    .mb_2()
                    .px_3()
                    .py_2()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .font_family(theme.mono_font_family.clone())
                    .text_size(px(11.5))
                    .text_color(muted)
                    .child(SelectableText::new(
                        ElementId::Name(format!("output-{}-{}", chat.id(), step.id()).into()),
                        cut(step.output()),
                    ))
                    .into_any_element()
            }
        });

        // A right click copies what the step ran, touched or printed.
        let row: AnyElement = if copyable(step) {
            row.context_menu(self.step_menu(chat.id(), step.id()))
                .into_any_element()
        } else {
            row.into_any_element()
        };

        // The rail: from the glyph up to the step before, and down past what this one shows to
        // the step after.
        let line = |line: Div| {
            line.absolute()
                .left(px(RAIL_X))
                .w(px(1.))
                .bg(theme.muted_foreground.opacity(0.3))
        };
        v_flex()
            .relative()
            .child(row)
            .children(tail)
            .children(body)
            .when(rail.above, |item| item.child(line(div().top_0().h(px(5.)))))
            .when(rail.below, |item| {
                item.child(line(div().top(px(21.)).bottom_0()))
            })
            .into_any_element()
    }
}

impl Render for ChatWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync(cx);
        let list = self.panel.then(|| self.list(cx));
        drawer::beside(self.conversation(cx), list)
    }
}

// A notch of the wheel moves the conversation a line of the window's text, as far as a scrolling
// div goes, where the list alone would go 20px. A move in pixels, as a touchpad's, is left to it.
fn wheel(thread: ListState) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let line = window.line_height();
            let view = window.current_view();
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                let ScrollDelta::Lines(lines) = event.delta else {
                    return;
                };
                if phase != DispatchPhase::Capture
                    || lines.y.abs() < lines.x.abs()
                    || !hitbox.should_handle_scroll(window)
                {
                    return;
                }
                thread.scroll_by(-line * lines.y);
                cx.stop_propagation();
                cx.notify(view);
            });
        },
    )
    .absolute()
    .size_full()
}

// How a chat is doing, under its title.
fn status(chat: &Chat, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let line = h_flex()
        .gap_1p5()
        .min_w_0()
        .text_xs()
        .text_color(theme.muted_foreground);
    let Some(reply) = chat.last_reply() else {
        return line.child("No messages yet").into_any_element();
    };
    if chat.is_waiting() {
        return line
            .text_color(theme.warning)
            .child(div().size(px(6.)).rounded_full().bg(theme.warning))
            .child("Waiting for you")
            .into_any_element();
    }
    match reply.end() {
        None => {
            let doing = reply
                .current()
                .map_or("Thinking".to_owned(), |step| one_line(step.title()));
            line.child(Spinner::new())
                .child(div().truncate().child(doing))
                .into_any_element()
        }
        Some(_) if chat.background().next().is_some() => line
            .child(Spinner::new())
            .child(div().truncate().child("Running in the background"))
            .into_any_element(),
        Some(End::Done) => line
            .child(
                div()
                    .truncate()
                    .child(format!("Done · {}", reply.summary())),
            )
            .into_any_element(),
        Some(_) => line
            .child(div().truncate().child(one_line(&reply.summary())))
            .into_any_element(),
    }
}

// The folder a chat works in, by its name: one of the projects, or a worktree of one.
fn folder(path: &Path) -> impl IntoElement + use<> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());
    h_flex()
        .flex_shrink_0()
        .gap_1()
        .child(FolderIcon::new(name.clone()).size(px(12.)))
        .child(name)
}

fn group(name: &str, cx: &App) -> impl IntoElement + use<> {
    div()
        .px_2()
        .pt_3()
        .pb_1()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(name.to_uppercase())
}

// The start of today where the dev is, in seconds since the epoch.
fn midnight(now: u64) -> u64 {
    let time = now as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let got = unsafe { libc::localtime_r(&time, &mut tm) };
    if got.is_null() {
        return now - now % 86_400;
    }
    let into = tm.tm_hour as u64 * 3600 + tm.tm_min as u64 * 60 + tm.tm_sec as u64;
    now.saturating_sub(into)
}

// A message too long to show whole at first: more lines than shown folded, or text enough to
// wrap past them.
fn is_long(text: &str) -> bool {
    text.lines().count() > FOLDED || text.chars().count() > FOLDED * 100
}

// The column of a step's glyph, and where the rail of its group runs down it.
const RAIL: f32 = 15.;
const RAIL_X: f32 = 7.;

// Where a step sits on its group's rail: the line goes up from its glyph to the step before, and
// down to the one after. A step alone has none.
#[derive(Clone, Copy, Default)]
struct Rail {
    above: bool,
    below: bool,
}

fn thumb(id: ElementId, path: PathBuf, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    div()
        .id(id)
        .size(px(IMAGE))
        .rounded(px(10.))
        .overflow_hidden()
        .border_1()
        .border_color(theme.border)
        .bg(theme.secondary)
        .cursor_pointer()
        .child(
            img(path.clone())
                .size_full()
                .object_fit(ObjectFit::Cover)
                .with_fallback(move || {
                    v_flex()
                        .size_full()
                        .items_center()
                        .justify_center()
                        .gap_1()
                        .text_xs()
                        .text_color(muted)
                        .child(Icon::new(Glyph::ImageOff).size(px(18.)))
                        .child("Missing")
                        .into_any_element()
                }),
        )
        .on_click(move |_, window, cx| expand(path.clone(), window, cx))
}

fn expand(path: PathBuf, window: &mut Window, cx: &mut App) {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    window.open_dialog(cx, move |dialog, window, _| {
        let room = window.viewport_size();
        dialog.title(name.clone()).w(room.width * 0.8).child(
            h_flex().justify_center().child(
                img(path.clone())
                    .max_w_full()
                    .max_h(room.height * 0.7)
                    .object_fit(ObjectFit::ScaleDown),
            ),
        )
    });
}

// What a message of the chat says, to copy: the dev's words, or the agent's without its steps.
fn said(agents: &Entity<Agents>, chat: u64, ix: usize, cx: &App) -> Option<String> {
    match agents.read(cx).chats().get(chat)?.entries().get(ix)? {
        Entry::You(message) => Some(message.text.clone()),
        Entry::Reply(reply) => Some(reply.text()),
        Entry::Switch(_) => None,
    }
}

// The words selected in the window, offered first when there are some.
fn selection(menu: PopupMenu, window: &mut Window, cx: &mut App) -> PopupMenu {
    let selected = TextSelection::selected_text(window, cx).trim().to_owned();
    if selected.is_empty() {
        return menu;
    }
    menu.item(
        PopupMenuItem::new("Copy")
            .icon(Glyph::Copy)
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(selected.clone()));
            }),
    )
    .separator()
}

// What copying what a step worked on is called, by its kind.
fn target_label(kind: StepKind) -> Option<&'static str> {
    match kind {
        StepKind::Run => Some("Copy command"),
        StepKind::Read | StepKind::Edit | StepKind::Delete | StepKind::Move => Some("Copy path"),
        StepKind::Search => Some("Copy pattern"),
        StepKind::Fetch => Some("Copy URL"),
        StepKind::Think | StepKind::Other => None,
    }
}

// Whether a step has something to copy, told without copying it.
fn copyable(step: &Step) -> bool {
    target_label(step.kind()).is_some() && step.target().is_some()
        || !unfence(step.output()).trim().is_empty()
}

// What can be copied from a step: what it worked on, named by its kind, and what it printed.
fn copies(step: &Step) -> Vec<(&'static str, String)> {
    let mut copies = Vec::new();
    if let (Some(label), Some(target)) = (target_label(step.kind()), step.target()) {
        copies.push((label, target.to_owned()));
    }
    let output = unfence(step.output()).trim();
    if !output.is_empty() {
        copies.push(("Copy output", output.to_owned()));
    }
    copies
}

// The words of the agent: what the chat is read for, a size over its steps and brighter than
// them, with code in them in mono.
fn prose(
    id: ElementId,
    text: &str,
    dir: &Path,
    view: &WeakEntity<ChatWindow>,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let (dir, view) = (dir.to_path_buf(), view.clone());
    div()
        .text_size(px(14.))
        .line_height(relative(1.6))
        .text_color(theme.foreground)
        .child(
            TextView::markdown(id, text.to_owned())
                .inline_code_style(
                    StyleRefinement::default()
                        .font_family(theme.mono_font_family.clone())
                        .text_size(px(12.5))
                        .px(px(4.))
                        .rounded(px(4.))
                        .bg(theme.secondary)
                        .text_color(bright(cx)),
                )
                .code_block_actions(move |block, _, cx| {
                    let command = shell(block.lang().as_deref(), &block.code());
                    div().children(command.map(|command| run_button(&dir, command, &view, cx)))
                }),
        )
        .into_any_element()
}

fn run_button(dir: &Path, command: String, view: &WeakEntity<ChatWindow>, cx: &App) -> Button {
    let mut hasher = DefaultHasher::new();
    command.hash(&mut hasher);
    let (dir, view) = (dir.to_path_buf(), view.clone());
    Button::new(ElementId::NamedInteger("run".into(), hasher.finish()))
        .ghost()
        .xsmall()
        .font_family(cx.theme().font_family.clone())
        .icon(Glyph::SquareTerminal)
        .label("Run in terminal")
        .tooltip("Typed in a terminal in the chat's folder, for you to press Enter")
        .on_click(move |_, _, cx| {
            view.update(cx, |_, cx| {
                cx.emit(Event::Type(dir.clone(), command.clone()));
            })
            .ok();
        })
}

fn pictures<'a>(
    chat: &Chat,
    paths: impl IntoIterator<Item = &'a str>,
    (ix, at): (usize, usize),
    cx: &App,
) -> Option<Div> {
    let mut found: Vec<PathBuf> = Vec::new();
    for path in paths {
        let path = locate(path, chat.project());
        if image_mime(&path).is_some() && path.is_file() && !found.contains(&path) {
            found.push(path);
        }
    }
    (!found.is_empty()).then(|| {
        h_flex()
            .flex_wrap()
            .gap_2()
            .children(found.into_iter().enumerate().map(|(n, path)| {
                let id = ElementId::Name(format!("picture-{}-{ix}-{at}-{n}", chat.id()).into());
                thumb(id, path, cx)
            }))
    })
}

fn touches(step: &Step) -> bool {
    matches!(
        step.kind(),
        StepKind::Read | StepKind::Edit | StepKind::Move
    )
}

fn locate(path: &str, project: &Path) -> PathBuf {
    match (path.strip_prefix("~/"), std::env::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => project.join(path),
    }
}

fn short(link: &str) -> String {
    let bare = link.split_once("://").map_or(link, |(_, rest)| rest);
    match bare.char_indices().nth(LINK) {
        Some((at, _)) => format!("{}…", &bare[..at]),
        None => bare.to_owned(),
    }
}

// What stands out in a step's line: the program a command runs, the name of a file.
fn bright(cx: &App) -> Hsla {
    cx.theme().foreground.opacity(0.82)
}

// What steps back in it: a flag, the folder a file is in, the glyph.
fn faint(cx: &App) -> Hsla {
    cx.theme().muted_foreground.opacity(0.7)
}

// What a step printed, cut to its first lines.
fn cut(output: &str) -> String {
    let lines: Vec<&str> = unfence(output).lines().collect();
    let mut text = lines[..lines.len().min(OUTPUT)].join("\n");
    if lines.len() > OUTPUT {
        text.push_str(&format!("\n… {} more lines", lines.len() - OUTPUT));
    }
    text
}

// What a step printed without the fence of markdown some agents put it in.
fn unfence(output: &str) -> &str {
    let trimmed = output.trim();
    let Some(body) = trimmed
        .strip_prefix("```")
        .and_then(|rest| rest.strip_suffix("```"))
    else {
        return output;
    };
    // The fence's first line names the language.
    body.split_once('\n')
        .map_or(output, |(_, inner)| inner.trim_end())
}

// How a step reads in its line.
#[derive(Debug, PartialEq, Eq)]
enum Label {
    // A command line, whole.
    Command(String),
    // What it did to a file, and the file, from the chat's folder.
    Path {
        verb: String,
        path: String,
    },
    // Its title, and what it worked on when the title doesn't say it.
    Plain {
        title: String,
        target: Option<String>,
    },
}

fn label(step: &Step, chat: &Chat) -> Label {
    let title = one_line(step.title());
    let target = step.target().map(one_line);
    if step.kind() == StepKind::Run
        && let Some(command) = target
    {
        return Label::Command(command);
    }
    match target {
        Some(target) if title == target => Label::Path {
            verb: String::new(),
            path: from_project(&target, chat),
        },
        Some(target) if title.ends_with(&target) => Label::Path {
            verb: title[..title.len() - target.len()].trim_end().to_owned(),
            path: from_project(&target, chat),
        },
        Some(target) if title.contains(&target) => Label::Plain {
            title,
            target: None,
        },
        target => Label::Plain {
            title,
            target: target.map(|target| from_project(&target, chat)),
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Program,
    Flag,
}

// The programs a command line runs and its flags, by where they are in it. A program comes first
// and after each `&&`, `||`, `|` or `;`; a word with `=` before it sets a variable for it.
fn command_marks(command: &str) -> Vec<(Range<usize>, Mark)> {
    let mut marks = Vec::new();
    let mut program = true;
    let mut at = 0;
    for word in command.split(' ') {
        let range = at..at + word.len();
        at = range.end + 1;
        if word.is_empty() {
            continue;
        }
        if matches!(word, "&&" | "||" | "|" | ";") {
            program = true;
        } else if word.starts_with('-') {
            marks.push((range, Mark::Flag));
            program = false;
        } else if program && word.contains('=') {
            continue;
        } else if program {
            marks.push((range, Mark::Program));
            program = word.ends_with(';');
        } else if word.ends_with(';') {
            program = true;
        }
    }
    marks
}

#[cfg(test)]
mod tests {
    use corvo_domain::{Chat, Step, StepKind};

    use super::{Label, Mark, command_marks, label, unfence};

    fn programs(command: &str) -> Vec<&str> {
        command_marks(command)
            .into_iter()
            .filter(|(_, mark)| *mark == Mark::Program)
            .map(|(range, _)| &command[range])
            .collect()
    }

    #[test]
    fn a_command_line_marks_each_program_it_runs_and_its_flags() {
        assert_eq!(
            command_marks("cargo build --release -p corvo"),
            [
                (0..5, Mark::Program),
                (12..21, Mark::Flag),
                (22..24, Mark::Flag)
            ]
        );
        assert_eq!(
            programs("cd /tmp && FOO=1 eu-stack -p 7 | grep main; ls"),
            ["cd", "eu-stack", "grep", "ls"]
        );
        assert_eq!(programs("tail -3 a.log; ls -la"), ["tail", "ls"]);
    }

    #[test]
    fn output_in_a_fence_shows_without_it() {
        assert_eq!(unfence("```console\nok\n  done\n```"), "ok\n  done");
        assert_eq!(unfence("```\n```"), "");
        assert_eq!(unfence("plain\n```x```"), "plain\n```x```");
        assert_eq!(unfence("```only"), "```only");
    }

    #[test]
    fn a_step_reads_as_a_command_a_file_or_its_title() {
        let chat = Chat::new(1, "claude", "/p", 0);

        let mut run = Step::new("t1", StepKind::Run, "cargo test -p corvo");
        run.set_target(Some("cargo test -p corvo".to_owned()));
        assert_eq!(
            label(&run, &chat),
            Label::Command("cargo test -p corvo".to_owned())
        );

        let mut read = Step::new("t2", StepKind::Read, "Read /p/src/main.rs");
        read.set_target(Some("/p/src/main.rs".to_owned()));
        assert_eq!(
            label(&read, &chat),
            Label::Path {
                verb: "Read".to_owned(),
                path: "src/main.rs".to_owned()
            }
        );

        let mut search = Step::new("t3", StepKind::Search, "grep \"palette\"");
        search.set_target(Some("palette".to_owned()));
        assert_eq!(
            label(&search, &chat),
            Label::Plain {
                title: "grep \"palette\"".to_owned(),
                target: None
            }
        );

        let waiting = Step::new("t4", StepKind::Run, "Terminal");
        assert_eq!(
            label(&waiting, &chat),
            Label::Plain {
                title: "Terminal".to_owned(),
                target: None
            }
        );
    }
}
