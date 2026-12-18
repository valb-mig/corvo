use std::collections::HashSet;

use corvo_domain::{Chat, Chats, Reply, ago};
use gpui_kit::assets::IconName as Glyph;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, Div, Entity, EventEmitter, FontWeight, IntoElement, ParentElement as _,
    Render, Stateful, Styled as _, Subscription, Window, div, linear_color_stop, linear_gradient,
    prelude::*, px,
};

use crate::agents::{Agents, now};
use crate::pane::commands;
use crate::pane::dock::{progress, said};

const WIDTH: f32 = 336.;
const OLDER: usize = 3;
const SHOWN: usize = 400;
const CARD: &str = "side-card";

pub enum Event {
    Open(u64),
}

pub struct Sides {
    agents: Entity<Agents>,
    since: u64,
    dismissed: HashSet<u64>,
    _subs: Vec<Subscription>,
}

impl EventEmitter<Event> for Sides {}

pub fn origin(chat: &Chat, chats: &Chats) -> Option<(u64, String)> {
    let parent = chats.get(chat.parent()?)?;
    Some((parent.id(), format!("on {}", parent.title())))
}

impl Sides {
    pub fn new(agents: Entity<Agents>, cx: &mut Context<Self>) -> Self {
        let subs = vec![cx.observe(&agents, |_, _, cx| cx.notify())];
        Self {
            agents,
            since: now(),
            dismissed: HashSet::new(),
            _subs: subs,
        }
    }

    fn frame(&self, id: u64, cx: &Context<Self>) -> Stateful<Div> {
        let theme = cx.theme();
        let blue = theme.blue;
        div()
            .id(("side", id))
            .occlude()
            .w(px(WIDTH))
            .border_1()
            .border_color(theme.border)
            .hover(move |frame| frame.border_color(blue.opacity(0.5)))
            .bg(theme.popover)
            .cursor_pointer()
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::Open(id))))
    }

    fn dismiss(&self, id: u64, cx: &Context<Self>) -> Button {
        Button::new(("side-dismiss", id))
            .ghost()
            .xsmall()
            .icon(Glyph::X)
            .tooltip("Dismiss")
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.dismissed.insert(id);
                cx.notify();
            }))
    }

    fn card(&self, chat: &Chat, agents: &Agents, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let id = chat.id();
        let on = origin(chat, agents.chats()).map(|(_, on)| on);
        let reply = chat.last_reply();
        let answer = reply.map(Reply::text).unwrap_or_default();
        let long = answer.len() > SHOWN;
        let answer: String = answer.chars().take(SHOWN).collect();
        let blue = theme.blue;

        let top = h_flex()
            .gap_2()
            .h(px(36.))
            .pl_3()
            .pr(px(6.))
            .border_b_1()
            .border_color(theme.border)
            .child(commands::pill(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .children(on),
            )
            .child(
                Button::new(("side-open", id))
                    .ghost()
                    .xsmall()
                    .icon(Glyph::Maximize2)
                    .tooltip("Open in Chat")
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::Open(id)))),
            )
            .child(self.dismiss(id, cx));

        let body = v_flex()
            .gap_2()
            .px_3()
            .pt(px(10.))
            .pb_3()
            .child(
                div()
                    .line_clamp(2)
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .children(chat.last_ask().map(said)),
            )
            .when(!answer.is_empty(), |body| {
                body.child(
                    div()
                        .relative()
                        .max_h(px(128.))
                        .overflow_hidden()
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .text_color(theme.foreground.opacity(0.82))
                        .child(answer)
                        .when(long, |text| {
                            text.child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .right_0()
                                    .bottom_0()
                                    .h(px(40.))
                                    .bg(linear_gradient(
                                        180.,
                                        linear_color_stop(theme.popover.opacity(0.), 0.),
                                        linear_color_stop(theme.popover, 1.),
                                    )),
                            )
                        }),
                )
            });

        let foot = reply.map(|reply| {
            progress(chat, reply, agents.is_thinking(id), cx)
                .h(px(32.))
                .px_3()
                .border_t_1()
                .border_color(theme.border)
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(
                    h_flex()
                        .id(("side-hint", id))
                        .flex_shrink_0()
                        .gap_1()
                        .group_hover(CARD, move |open| open.text_color(blue))
                        .child("Open in Chat")
                        .child(Icon::new(Glyph::ArrowUpRight).size(px(12.))),
                )
        });

        self.frame(id, cx)
            .group(CARD)
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(12.))
            .shadow_lg()
            .child(top)
            .child(body)
            .children(foot)
            .into_any_element()
    }

    fn row(&self, chat: &Chat, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let id = chat.id();
        self.frame(id, cx)
            .flex()
            .items_center()
            .gap_2()
            .h(px(34.))
            .pl_3()
            .pr(px(6.))
            .rounded(px(8.))
            .shadow_md()
            .text_size(px(13.))
            .child(
                Icon::new(Glyph::MessageSquareReply)
                    .size(px(13.))
                    .text_color(theme.blue),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .children(chat.last_ask().map(said)),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(ago(chat.updated(), now())),
            )
            .child(self.dismiss(id, cx))
            .into_any_element()
    }
}

impl Render for Sides {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let agents = self.agents.read(cx);
        let asked: Vec<&Chat> = agents
            .chats()
            .list()
            .filter(|chat| {
                chat.is_side()
                    && chat.created() >= self.since
                    && chat.turns() > 0
                    && !self.dismissed.contains(&chat.id())
            })
            .take(OLDER + 1)
            .collect();
        let Some((newest, older)) = asked.split_first() else {
            return div().into_any_element();
        };
        v_flex()
            .absolute()
            .left(px(16.))
            .bottom(px(20.))
            .gap(px(6.))
            .children(older.iter().rev().map(|chat| self.row(chat, cx)))
            .child(self.card(newest, agents, cx))
            .into_any_element()
    }
}
