use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use corvo_domain::{Chat, Choice, Command, Draft, End, Message, Pick, Reply};
use corvo_ui::agent::AgentLogo;
use corvo_ui::keys::{
    COMMANDS, Dismiss, DropCommand, EditQueued, OpenPicked, PICKED, PickNext, PickPrevious, QUEUE,
};
use corvo_ui::spinner::Spinner;
use corvo_ui::{field, notice};
use gpui_kit::assets::IconName as Glyph;
use gpui_kit::component::attachment::{Attachment, AttachmentMedia};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Axis, Context, Div, Entity, EventEmitter, ExternalPaths,
    FontWeight, Hsla, IntoElement, ParentElement as _, PathPromptOptions, Render, SharedString,
    Styled as _, Subscription, Task, Window, div, prelude::*, px,
};

use crate::agents::{Agents, Note, now};
use crate::attach::{self, Attached};
use crate::pane::chats::ChatWindow;
use crate::pane::commands;

pub type Project = Rc<dyn Fn(&App) -> PathBuf>;

pub enum Event {
    Chat,
}

const WIDTH: f32 = 680.;
const CLEAR: f32 = 16.;
const ROWS: usize = 5;

pub struct Dock {
    agents: Entity<Agents>,
    project: Project,
    field: Entity<TextareaState>,
    images: Vec<Attached>,
    shown: Option<u64>,
    fresh: (String, Vec<Attached>),
    _saving: Option<Task<()>>,
    picker: Entity<Picker>,
    picking: bool,
    chatting: bool,
    aside: f32,
    chats: Entity<ChatWindow>,
    hint: SharedString,
    picked: usize,
    side: bool,
    closed: bool,
    _subs: Vec<Subscription>,
    _tick: Task<()>,
}

impl EventEmitter<Event> for Dock {}

impl Dock {
    pub fn new(
        agents: Entity<Agents>,
        project: Project,
        chats: Entity<ChatWindow>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = cx.new(|cx| field::message("Ask the agent…", ROWS, window, cx));
        let picker = cx.new(|_| Picker {
            agents: agents.clone(),
            project: project.clone(),
        });
        let subs = vec![
            cx.subscribe_in(&field, window, Self::on_field),
            cx.observe_in(&agents, window, |this, _, window, cx| {
                this.follow(window, cx);
                cx.notify();
            }),
            cx.subscribe_in(&agents, window, Self::on_agents),
        ];
        let tick = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let alive = this.update(cx, |this, cx| {
                    if this.agents.read(cx).active().is_some_and(Chat::is_working) {
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        });
        let mut dock = Self {
            agents,
            project,
            field,
            images: Vec::new(),
            shown: None,
            fresh: Default::default(),
            _saving: None,
            picker,
            picking: false,
            chatting: false,
            aside: 0.,
            chats,
            hint: SharedString::default(),
            picked: 0,
            side: false,
            closed: false,
            _subs: subs,
            _tick: tick,
        };
        dock.follow(window, cx);
        dock
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let active = self.agents.read(cx).chats().active_id();
        if active == self.shown {
            return;
        }
        self._saving = None;
        self.keep_draft(cx);
        self.shown = active;
        self.side = false;
        self.closed = false;
        let (text, images) = match active {
            Some(id) => {
                let draft = self.agents.read(cx).draft(id).cloned().unwrap_or_default();
                let images = draft
                    .images
                    .iter()
                    .filter_map(|path| attach::kept(path).ok())
                    .collect();
                (draft.text, images)
            }
            None => std::mem::take(&mut self.fresh),
        };
        self.images = images;
        self.field
            .update(cx, |field, cx| field.set_value(text, window, cx));
    }

    fn keep_draft(&mut self, cx: &mut Context<Self>) {
        let text = self.field.read(cx).value().to_string();
        match self.shown {
            Some(id) => {
                let images = self.images.iter().filter_map(|image| image.kept.clone());
                let draft = Draft {
                    text,
                    images: images.collect(),
                };
                self.agents
                    .update(cx, |agents, cx| agents.set_draft(id, draft, cx));
            }
            None => self.fresh = (text, self.images.clone()),
        }
    }

    fn on_agents(
        &mut self,
        _: &Entity<Agents>,
        note: &Note,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Note::Unqueued { chat, message } = note else {
            return;
        };
        let joined = |first: &str, then: &str| {
            [first.trim(), then.trim()]
                .into_iter()
                .filter(|text| !text.is_empty())
                .collect::<Vec<_>>()
                .join("\n\n")
        };
        if self.shown == Some(*chat) {
            let text = joined(&message.text, &self.field.read(cx).value());
            let mut images: Vec<Attached> = message
                .images
                .iter()
                .filter_map(|path| attach::kept(path).ok())
                .collect();
            images.append(&mut self.images);
            self.images = images;
            self.field
                .update(cx, |field, cx| field.set_value(text, window, cx));
            self.keep_draft(cx);
        } else {
            let mut draft = self
                .agents
                .read(cx)
                .draft(*chat)
                .cloned()
                .unwrap_or_default();
            draft.text = joined(&message.text, &draft.text);
            let mut images = message.images.clone();
            images.append(&mut draft.images);
            draft.images = images;
            self.agents
                .update(cx, |agents, cx| agents.set_draft(*chat, draft, cx));
        }
        cx.notify();
    }

    fn edit_queued(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let empty = self.field.read(cx).value().is_empty() && self.images.is_empty();
        if !empty {
            return false;
        }
        let Some(message) = self.agents.update(cx, |agents, cx| agents.unqueue_last(cx)) else {
            return false;
        };
        self.images = message
            .images
            .iter()
            .filter_map(|path| attach::kept(path).ok())
            .collect();
        self.field
            .update(cx, |field, cx| field.set_value(message.text, window, cx));
        true
    }

    fn queue(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let queued: Vec<String> = self
            .agents
            .read(cx)
            .active()?
            .queued()
            .iter()
            .map(|message| {
                let mut said = one_line(&message.text);
                match message.images.len() {
                    0 => {}
                    1 => said.push_str(" · 1 image"),
                    n => said.push_str(&format!(" · {n} images")),
                }
                said
            })
            .collect();
        if queued.is_empty() {
            return None;
        }
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let rows = queued.into_iter().enumerate().map(|(ix, said)| {
            h_flex()
                .gap_2()
                .min_w_0()
                .text_color(muted)
                .child(lead(
                    Icon::new(Glyph::Clock).size(px(12.)).text_color(muted),
                ))
                .child(div().flex_1().min_w_0().truncate().child(said))
                .child(
                    Button::new(("unqueue", ix))
                        .ghost()
                        .xsmall()
                        .icon(Glyph::X)
                        .tooltip("Take it out of the queue")
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.agents
                                .update(cx, |agents, cx| agents.remove_queued(ix, cx));
                        })),
                )
        });
        Some(
            v_flex()
                .px_3()
                .pt(px(8.))
                .pb(px(8.))
                .gap_1()
                .text_xs()
                .border_b_1()
                .border_color(border)
                .children(rows)
                .child(
                    div()
                        .text_color(muted)
                        .child("Queued: goes when the reply ends · ↑ edits · Ctrl+Enter sends now"),
                )
                .into_any_element(),
        )
    }

    fn keep_draft_soon(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self._saving = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(500))
                .await;
            this.update(cx, |this, cx| this.keep_draft(cx)).ok();
        }));
    }

    pub fn set_aside(&mut self, width: f32) {
        self.aside = width;
    }

    pub fn set_chatting(&mut self, chatting: bool, cx: &mut Context<Self>) {
        self.chatting = chatting;
        cx.notify();
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| field.focus(window, cx));
    }

    fn on_field(
        &mut self,
        _: &Entity<TextareaState>,
        event: &field::Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let field::Event::PressEnter { secondary, shift } = event else {
            if let field::Event::Change = event {
                self.changed(window, cx);
            }
            return;
        };
        if *shift && !*secondary {
            return;
        }
        let now = *secondary;
        let text = self.field.read(cx).value().to_string();
        let side = self.side;
        if text.trim().is_empty() && self.images.is_empty() {
            return;
        }
        let project = (self.project)(cx);
        let images = self.images.clone();
        let sent = self.agents.update(cx, |agents, cx| {
            if side {
                agents.ask_aside(&text, &images, &project, cx)
            } else if now {
                agents.interrupt(&text, &images, &project, cx)
            } else {
                agents.send(&text, &images, &project, cx)
            }
        });
        if sent {
            self.images.clear();
            self.side = false;
            self.field
                .update(cx, |field, cx| field.set_value("", window, cx));
        }
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.picked = 0;
        self.closed = false;
        let text = self.field.read(cx).value();
        if let Some(rest) = commands::asked(&text) {
            let rest = rest.to_owned();
            self.side = true;
            self.field
                .update(cx, |field, cx| field.set_value(rest, window, cx));
        }
        self.keep_draft_soon(window, cx);
        cx.notify();
    }

    fn commands(&self, text: &str, cx: &App) -> Vec<Command> {
        match commands::typed(text) {
            Some(typed) if !self.closed => {
                commands::matching(typed, self.agents.read(cx).commands())
            }
            _ => Vec::new(),
        }
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let text = self.field.read(cx).value();
        let count = self.commands(&text, cx).len();
        if count > 0 {
            self.picked = (self.picked as isize + by).rem_euclid(count as isize) as usize;
            cx.notify();
        }
    }

    fn choose(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.field.read(cx).value();
        let Some(item) = self.commands(&text, cx).into_iter().nth(ix) else {
            return;
        };
        let text = if item.name == commands::SIDE {
            self.side = true;
            String::new()
        } else {
            format!("/{} ", item.name)
        };
        self.field
            .update(cx, |field, cx| field.set_value(text, window, cx));
        self.focus(window, cx);
        cx.notify();
    }

    fn attach(
        &mut self,
        images: Vec<Attached>,
        refused: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut images = images;
        if let Some(id) = self.shown {
            for image in &mut images {
                match self.agents.read(cx).keep_image(id, image) {
                    Ok(path) => image.kept = Some(path),
                    Err(err) => notice::warn(format!("{}: {err}", image.name), window, cx),
                }
            }
        }
        self.images.extend(images);
        self.keep_draft_soon(window, cx);
        for why in refused {
            notice::warn(why, window, cx);
        }
        self.focus(window, cx);
        cx.notify();
    }

    fn attach_paths(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        let (images, refused) = paths.iter().map(|path| attach::from_path(path)).fold(
            (Vec::new(), Vec::new()),
            |(mut images, mut refused), image| {
                match image {
                    Ok(image) => images.push(image),
                    Err(why) => refused.push(why),
                }
                (images, refused)
            },
        );
        self.attach(images, refused, window, cx);
    }

    fn browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let paths = match paths.await {
                Ok(Ok(Some(paths))) => paths,
                Ok(Err(err)) => {
                    this.update_in(cx, |_, window, cx| {
                        notice::error(format!("The file picker did not open: {err}"), window, cx);
                    })
                    .ok();
                    return;
                }
                _ => return,
            };
            this.update_in(cx, |this, window, cx| this.attach_paths(&paths, window, cx))
                .ok();
        })
        .detach();
    }

    fn detach(&mut self, id: u64, cx: &mut Context<Self>) {
        let gone = self.images.iter().find(|image| image.id == id);
        if let (Some(chat), Some(path)) = (self.shown, gone.and_then(|image| image.kept.clone())) {
            self.agents.read(cx).remove_image(chat, &path);
        }
        self.images.retain(|image| image.id != id);
        self.keep_draft(cx);
        cx.notify();
    }

    fn attached(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if self.images.is_empty() {
            return None;
        }
        let tiles = self.images.iter().map(|image| {
            let id = image.id;
            Attachment::new()
                .id(("attached", id))
                .axis(Axis::Vertical)
                .media(AttachmentMedia::new().src(image.preview.clone()))
                .tooltip(image.name.clone())
                .on_remove(cx.listener(move |this, _, _, cx| this.detach(id, cx)))
        });
        Some(
            h_flex()
                .flex_wrap()
                .gap_2()
                .px(px(10.))
                .pt(px(10.))
                .children(tiles),
        )
    }

    fn pick(&mut self, open: bool, cx: &mut Context<Self>) {
        self.picking = open;
        if open {
            let project = (self.project)(cx);
            self.agents
                .update(cx, |agents, cx| agents.open(&project, cx));
        }
        cx.notify();
    }

    fn feed(&self, agents: &Agents, cx: &App) -> Option<AnyElement> {
        if self.chatting || self.picking {
            return None;
        }
        let theme = cx.theme();
        let chat = agents.active()?;
        let ask = chat.last_ask()?;
        let reply = chat.last_reply()?;
        let you = h_flex()
            .gap_2()
            .min_w_0()
            .text_color(theme.muted_foreground)
            .child(lead(
                Icon::new(Glyph::ChevronRight)
                    .size(px(12.))
                    .text_color(theme.muted_foreground),
            ))
            .child(div().min_w_0().truncate().child(said(ask)));

        let now_line = progress(chat, reply, agents.is_thinking(chat.id()), cx);
        Some(
            v_flex()
                .px_3()
                .gap_1p5()
                .text_xs()
                .child(you)
                .child(now_line)
                .into_any_element(),
        )
    }

    fn agent_button(&self, agents: &Agents, cx: &App) -> Button {
        let theme = cx.theme();
        let agent = agents.agent().to_owned();
        let options = agents.options();
        let model = options
            .and_then(|options| options.model.as_ref())
            .map_or_else(
                || agents.agent_name(&agent),
                |model| model.name().to_owned(),
            );
        let effort = options
            .and_then(|options| options.effort.as_ref())
            .map(|effort| effort.name().to_owned());
        let mode = options
            .and_then(|options| options.mode.as_ref())
            .and_then(Choice::current)
            .cloned();
        let content = h_flex()
            .gap_2()
            .child(AgentLogo::new(agent))
            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(model))
            .children(effort.map(|effort| {
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(effort)
            }))
            .children(mode.map(|mode| pill(&mode, cx)))
            .child(
                Icon::new(Glyph::ChevronUp)
                    .size(px(12.))
                    .text_color(theme.muted_foreground),
            );
        Button::new("agent")
            .ghost()
            .small()
            .selected(self.picking)
            .child(content)
    }
}

impl Render for Dock {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let agents = self.agents.read(cx);
        let continues = agents.active().is_some_and(Chat::is_side);
        let pill = self.side || continues;
        let hint: SharedString = if self.side {
            "Ask on the side. The agent keeps working.".into()
        } else if continues {
            "Ask more on the side…".into()
        } else {
            format!("Ask {}…", agents.agent_name(agents.agent())).into()
        };
        if hint != self.hint {
            self.hint = hint.clone();
            self.field
                .update(cx, |field, cx| field.set_placeholder(hint, window, cx));
        }
        let agents = self.agents.read(cx);
        let theme = cx.theme();
        let feed = self.feed(agents, cx);
        let working = agents.active().is_some_and(Chat::is_working);
        let waits = agents.someone_waits();

        let view = cx.entity().downgrade();
        let picker = self.picker.clone();
        let picker = Popover::new("agent-picker")
            .anchor(gpui_kit::Anchor::BottomLeft)
            .offset(px(14.))
            .arrow(true)
            .open(self.picking)
            .on_open_change({
                let view = view.clone();
                move |open, _, cx| {
                    view.update(cx, |this, cx| this.pick(*open, cx)).ok();
                }
            })
            .trigger(self.agent_button(agents, cx))
            .content(move |_, _, _| picker.clone());

        let stop = working.then(|| {
            let agents = self.agents.clone();
            Button::new("stop")
                .ghost()
                .small()
                .icon(Glyph::Square)
                .tooltip("Stop")
                .on_click(move |_, _, cx| {
                    agents.update(cx, |agents, cx| agents.stop(cx));
                })
        });
        let chat = div()
            .relative()
            .child(
                Button::new("chat")
                    .ghost()
                    .small()
                    .icon(Glyph::MessageSquare)
                    .selected(self.chatting)
                    .tooltip(if self.chatting {
                        "Close the chat"
                    } else {
                        "Open the chat"
                    })
                    .on_click(move |_, _, cx| {
                        view.update(cx, |_, cx| cx.emit(Event::Chat)).ok();
                    }),
            )
            .children(waits.then(|| {
                div()
                    .absolute()
                    .top(px(5.))
                    .right(px(5.))
                    .size(px(7.))
                    .rounded_full()
                    .bg(theme.warning)
                    .border_1()
                    .border_color(theme.background)
            }));

        let field = Textarea::new(&self.field).appearance(false).on_paste({
            let view = cx.entity().downgrade();
            move |item, window, cx| {
                let Some((images, refused)) = attach::pasted(item) else {
                    return false;
                };
                view.update(cx, |this, cx| this.attach(images, refused, window, cx))
                    .ok();
                true
            }
        });
        let clip = Button::new("attach")
            .ghost()
            .small()
            .icon(Glyph::Paperclip)
            .tooltip("Attach images")
            .on_click(cx.listener(|this, _, window, cx| this.browse(window, cx)));
        let can_edit_queued = self.images.is_empty()
            && self.field.read(cx).value().is_empty()
            && self
                .agents
                .read(cx)
                .active()
                .is_some_and(|chat| !chat.queued().is_empty());
        let text = self.field.read(cx).value();
        let items = self.commands(&text, cx);
        let menu = !items.is_empty();
        let empty = text.is_empty();
        let context = [
            (can_edit_queued, QUEUE),
            (menu, COMMANDS),
            (self.side && empty, PICKED),
        ]
        .into_iter()
        .filter_map(|(on, context)| on.then_some(context))
        .collect::<Vec<_>>()
        .join(" ");
        let writing = h_flex()
            .items_start()
            .px(px(7.))
            .pt(px(4.))
            .when(!context.is_empty(), |this| {
                this.key_context(context.as_str())
            })
            .on_action(cx.listener(|this, _: &EditQueued, window, cx| {
                this.edit_queued(window, cx);
            }))
            .on_action(cx.listener(|this, _: &DropCommand, _, cx| {
                this.side = false;
                cx.notify();
            }))
            .when(menu, |this| {
                this.on_action(cx.listener(|this, _: &PickPrevious, _, cx| this.step(-1, cx)))
                    .on_action(cx.listener(|this, _: &PickNext, _, cx| this.step(1, cx)))
                    .on_action(cx.listener(|this, _: &OpenPicked, window, cx| {
                        this.choose(this.picked, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &Dismiss, _, cx| {
                        this.closed = true;
                        cx.notify();
                    }))
            })
            .children(pill.then(|| div().mt(px(5.)).ml(px(6.)).child(commands::pill(cx))))
            .child(div().flex_1().min_w_0().child(field));
        let agents = self.agents.read(cx);
        let menu = menu.then(|| {
            let view = cx.entity().downgrade();
            let pick: commands::Pick = Rc::new(move |ix, window, cx| {
                view.update(cx, |this, cx| this.choose(ix, window, cx)).ok();
            });
            let typed = commands::typed(&text).unwrap_or_default();
            let agent = agents.agent();
            commands::menu(
                &items,
                self.picked.min(items.len() - 1),
                typed,
                agent,
                &agents.agent_name(agent),
                pick,
                cx,
            )
        });
        let tools = h_flex()
            .px(px(7.))
            .pb(px(6.))
            .justify_between()
            .child(picker)
            .child(h_flex().gap_1().child(clip).children(stop).child(chat));
        let attached = self.attached(cx);
        let queue = self.queue(cx);
        let theme = cx.theme();
        let ring = theme.ring;
        let bar = v_flex()
            .id("agent-bar")
            .occlude()
            .rounded(px(12.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .shadow_lg()
            .drag_over::<ExternalPaths>(move |style, _, _, _| style.border_color(ring))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.attach_paths(paths.paths(), window, cx);
            }))
            .children(feed.map(|feed| {
                div()
                    .pt(px(10.))
                    .pb(px(8.))
                    .border_b_1()
                    .border_color(theme.border)
                    .child(feed)
            }))
            .children(queue)
            .children(attached)
            .child(writing)
            .child(tools);

        let latest = (self.chatting && self.chats.read(cx).is_behind()).then(|| {
            let chats = self.chats.clone();
            let (hover, fg) = (theme.list_hover, theme.foreground);
            h_flex().justify_center().pb(px(10.)).child(
                div()
                    .id("latest")
                    .occlude()
                    .size(px(32.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.popover)
                    .shadow_md()
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .tooltip(|window, cx| Tooltip::new("Back to the end").build(window, cx))
                    .child(Icon::new(Glyph::ArrowDown).size(px(16.)).text_color(fg))
                    .on_click(move |_, _, cx| {
                        chats.update(cx, |chats, cx| chats.hold_at_end(cx));
                    }),
            )
        });

        h_flex()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(20.))
            .child(div().flex_1())
            .child(
                v_flex()
                    .w(px(WIDTH))
                    .children(latest)
                    .children(menu)
                    .child(bar),
            )
            .child(div().flex_1().min_w(px(self.aside + CLEAR)))
    }
}

pub struct Picker {
    agents: Entity<Agents>,
    project: Project,
}

impl Render for Picker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let agents = self.agents.read(cx);
        let current = agents.agent().to_owned();

        let rows = agents
            .hub()
            .specs()
            .iter()
            .enumerate()
            .filter(|(_, spec)| spec.id() == current || agents.hub().available(spec.id()));
        let rows = rows.map(|(ix, spec)| {
            let id = spec.id().to_owned();
            let on = id == current;
            let missing = !agents.hub().available(&id);
            let (owner, project) = (self.agents.clone(), self.project.clone());
            div()
                .id(("agent", ix))
                .flex()
                .items_center()
                .gap_2()
                .h(px(40.))
                .px_2()
                .rounded(px(8.))
                .cursor_pointer()
                .hover(|row| row.bg(theme.muted))
                .when(on, |row| row.bg(theme.muted))
                .on_click(move |_, _, cx| {
                    let project = project(cx);
                    owner.update(cx, |agents, cx| agents.pick_agent(&id, &project, cx));
                })
                .child(AgentLogo::new(spec.id().to_owned()))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .child(spec.name().to_owned()),
                        )
                        .children(missing.then(|| {
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("Not installed")
                        })),
                )
                .children(on.then(|| {
                    Icon::new(Glyph::Check)
                        .size(px(14.))
                        .text_color(theme.primary)
                }))
        });

        let name = agents.agent_name(&current);
        let mut opts = v_flex().flex_1().min_w_0().p_2().gap_4();
        if !agents.hub().available(&current) {
            let hint = agents
                .hub()
                .spec(&current)
                .map(|spec| spec.install().to_owned())
                .unwrap_or_default();
            opts = opts
                .child(div().text_sm().child(format!("{name} is not installed.")))
                .child(
                    div()
                        .p_2()
                        .rounded(px(6.))
                        .bg(theme.muted)
                        .font_family("monospace")
                        .text_xs()
                        .child(hint),
                );
        } else if let Some(options) = agents.options() {
            if let Some(model) = &options.model {
                opts = opts.child(section("Model", cx).child(models(model, &self.agents, cx)));
            }
            if let Some(effort) = &options.effort {
                opts = opts.child(section("Effort", cx).child(segments(effort, &self.agents, cx)));
            }
            if let Some(mode) = &options.mode {
                opts = opts.child(section("Mode", cx).child(modes(mode, &self.agents, cx)));
            }
            if options.model.is_none() && options.effort.is_none() && options.mode.is_none() {
                opts = opts.child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(format!("{name} has nothing to pick.")),
                );
            }
        } else if agents.is_opening() {
            opts = opts.child(
                h_flex()
                    .gap_2()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(Spinner::new())
                    .child(format!("Starting {name}…")),
            );
        } else {
            opts = opts.child(
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(format!(
                        "{name} did not start. Write a message to try again."
                    )),
            );
        }
        let joined = agents.active().is_some_and(|chat| chat.turns() > 0);

        v_flex().w(px(572.)).child(
            h_flex()
                .items_start()
                .child(
                    v_flex()
                        .w(px(196.))
                        .p_2()
                        .gap_0p5()
                        .border_r_1()
                        .border_color(theme.border)
                        .child(label("Agent", cx))
                        .children(rows)
                        .children(joined.then(|| {
                            div()
                                .mt_3()
                                .px_2()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child("Another agent goes on in this chat, with what was said so far.")
                        })),
                )
                .child(opts),
        )
    }
}

fn section(title: &str, cx: &App) -> gpui_kit::Div {
    v_flex().gap_1().child(label(title, cx))
}

fn label(title: &str, cx: &App) -> impl IntoElement + use<> {
    div()
        .px_2()
        .pb_1()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(title.to_uppercase())
}

fn models(choice: &Choice, agents: &Entity<Agents>, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let rows = choice.values.iter().enumerate().map(|(ix, pick)| {
        let on = pick.id == choice.current;
        let (agents, option, value) = (agents.clone(), choice.id.clone(), pick.id.clone());
        div()
            .id(("model", ix))
            .flex()
            .items_center()
            .gap_2()
            .h(px(30.))
            .px_2()
            .rounded(px(6.))
            .cursor_pointer()
            .text_sm()
            .text_color(if on {
                theme.foreground
            } else {
                theme.muted_foreground
            })
            .hover(|row| row.bg(theme.muted))
            .on_click(move |_, _, cx| {
                agents.update(cx, |agents, cx| agents.set(&option, &value, cx));
            })
            .child(
                div()
                    .size(px(12.))
                    .flex_shrink_0()
                    .rounded_full()
                    .border_1()
                    .border_color(if on { theme.primary } else { theme.border })
                    .when(on, |dot| dot.bg(theme.primary)),
            )
            .child(div().truncate().child(pick.name.clone()))
    });
    div().grid().grid_cols(2).gap_0p5().children(rows)
}

fn segments(choice: &Choice, agents: &Entity<Agents>, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let parts = choice.values.iter().enumerate().map(|(ix, pick)| {
        let on = pick.id == choice.current;
        let (agents, option, value) = (agents.clone(), choice.id.clone(), pick.id.clone());
        div()
            .id(("effort", ix))
            .flex_1()
            .h(px(26.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .cursor_pointer()
            .text_xs()
            .text_color(if on {
                theme.foreground
            } else {
                theme.muted_foreground
            })
            .when(on, |part| part.bg(theme.muted))
            .on_click(move |_, _, cx| {
                agents.update(cx, |agents, cx| agents.set(&option, &value, cx));
            })
            .child(pick.name.clone())
    });
    h_flex()
        .mx_2()
        .p_0p5()
        .rounded(px(8.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .children(parts)
}

fn modes(choice: &Choice, agents: &Entity<Agents>, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let rows = choice.values.iter().enumerate().map(|(ix, pick)| {
        let on = pick.id == choice.current;
        let tint = if pick.is_risky() {
            theme.warning
        } else if on {
            theme.primary
        } else {
            theme.muted_foreground
        };
        let (agents, option, value) = (agents.clone(), choice.id.clone(), pick.id.clone());
        div()
            .id(("mode", ix))
            .flex()
            .items_center()
            .gap_3()
            .px_2()
            .py(px(7.))
            .rounded(px(6.))
            .cursor_pointer()
            .hover(|row| row.bg(theme.muted))
            .when(on, |row| row.bg(theme.primary.opacity(0.12)))
            .on_click(move |_, _, cx| {
                agents.update(cx, |agents, cx| agents.set(&option, &value, cx));
            })
            .child(
                div()
                    .size(px(26.))
                    .flex_shrink_0()
                    .rounded(px(6.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(theme.muted)
                    .child(Icon::new(mode_glyph(pick)).size(px(14.)).text_color(tint)),
            )
            .child(
                v_flex()
                    .min_w_0()
                    .child(div().text_sm().child(pick.name.clone()))
                    .children(pick.description.clone().map(|text| {
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(text)
                    })),
            )
    });
    v_flex().gap_0p5().children(rows)
}

fn pill(mode: &Pick, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let risky = mode.is_risky();
    h_flex()
        .gap_1()
        .h(px(18.))
        .px(px(6.))
        .rounded(px(4.))
        .text_xs()
        .when(risky, |pill| {
            pill.text_color(theme.warning)
                .bg(theme.warning.opacity(0.12))
        })
        .when(!risky, |pill| {
            pill.text_color(theme.muted_foreground)
                .border_1()
                .border_color(theme.border)
        })
        .child(Icon::new(mode_glyph(mode)).size(px(10.)))
        .child(mode.name.clone())
}

fn mode_glyph(mode: &Pick) -> Glyph {
    let words = format!("{} {}", mode.id, mode.name).to_lowercase();
    if mode.is_risky() {
        Glyph::Zap
    } else if words.contains("plan") {
        Glyph::Map
    } else if words.contains("edit") {
        Glyph::Pencil
    } else if words.contains("auto") {
        Glyph::Sparkles
    } else if words.contains("read") {
        Glyph::Eye
    } else {
        Glyph::Hand
    }
}

fn lead(child: impl IntoElement) -> impl IntoElement {
    div()
        .w(px(14.))
        .flex_shrink_0()
        .flex()
        .justify_center()
        .child(child)
}

fn dot(color: Hsla) -> impl IntoElement {
    div().size(px(6.)).rounded_full().bg(color)
}

pub fn one_line(text: &str) -> String {
    const MOST: usize = 200;
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= MOST {
        return line;
    }
    let cut: String = line.chars().take(MOST).collect();
    format!("{cut}…")
}

pub fn progress(chat: &Chat, reply: &Reply, thinking: bool, cx: &App) -> Div {
    let theme = cx.theme();
    let (lead_el, verb, detail, time, tint): (AnyElement, String, String, Option<u64>, Hsla) =
        match reply.end() {
            None if chat.is_waiting() => (
                dot(theme.warning).into_any_element(),
                "Waiting for you".to_owned(),
                reply
                    .asking()
                    .map(|step| one_line(step.title()))
                    .unwrap_or_default(),
                None,
                theme.warning,
            ),
            None => {
                let current = reply.current().filter(|_| !thinking);
                (
                    Spinner::new().into_any_element(),
                    current.map_or("Thinking".to_owned(), |step| one_line(step.title())),
                    current
                        .and_then(|step| step.target())
                        .map(|target| one_line(&relative(target, chat)))
                        .unwrap_or_default(),
                    Some(now().saturating_sub(reply.started())),
                    theme.foreground,
                )
            }
            Some(_) if let Some(step) = chat.background().next() => (
                Spinner::new().into_any_element(),
                "In the background".to_owned(),
                one_line(step.target().unwrap_or(step.title())),
                None,
                theme.foreground,
            ),
            Some(End::Done) => (
                Icon::new(Glyph::Check)
                    .size(px(12.))
                    .text_color(theme.success)
                    .into_any_element(),
                "Done".to_owned(),
                reply.summary(),
                Some(reply.secs()),
                theme.muted_foreground,
            ),
            Some(End::Stopped) => (
                Icon::new(Glyph::Square)
                    .size(px(11.))
                    .text_color(theme.muted_foreground)
                    .into_any_element(),
                "Stopped".to_owned(),
                String::new(),
                Some(reply.secs()),
                theme.muted_foreground,
            ),
            Some(End::Failed(why)) => (
                Icon::new(Glyph::CircleAlert)
                    .size(px(12.))
                    .text_color(theme.danger)
                    .into_any_element(),
                "Failed".to_owned(),
                one_line(why),
                None,
                theme.danger,
            ),
        };
    h_flex()
        .gap_2()
        .min_w_0()
        .child(lead(lead_el))
        .child(
            div()
                .flex_shrink_0()
                .max_w(gpui_kit::relative(0.6))
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .text_color(tint)
                .child(verb),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_family("monospace")
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(detail),
        )
        .child(div().flex_1())
        .children(time.map(|secs| {
            div()
                .flex_shrink_0()
                .text_color(theme.muted_foreground)
                .child(clock(secs))
        }))
}

pub fn said(message: &Message) -> String {
    let text = one_line(&message.text);
    let images = match message.images.len() {
        0 => return text,
        1 => "1 image".to_owned(),
        n => format!("{n} images"),
    };
    if text.is_empty() {
        images
    } else {
        format!("{text} · {images}")
    }
}

pub fn clock(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

pub fn relative(target: &str, chat: &Chat) -> String {
    std::path::Path::new(target)
        .strip_prefix(chat.project())
        .map_or_else(|_| target.to_owned(), |path| path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::one_line;

    #[test]
    fn a_command_on_many_lines_fits_one() {
        let command = "python3 - <<'EOF'\n    s = open(p).read()\n\tprint(s)\nEOF";
        assert_eq!(
            one_line(command),
            "python3 - <<'EOF' s = open(p).read() print(s) EOF"
        );
        let long = "x".repeat(500);
        let cut = one_line(&long);
        assert_eq!(cut.chars().count(), 201);
        assert!(cut.ends_with('…'));
    }
}
