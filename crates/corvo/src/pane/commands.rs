use std::rc::Rc;

use corvo_domain::Command;
use corvo_ui::agent::AgentLogo;
use corvo_ui::legend;
use gpui_kit::assets::IconName as Glyph;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::*, px,
};

pub const FORK: &str = "fork";

pub type Pick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

pub fn typed(text: &str) -> Option<&str> {
    let rest = text.strip_prefix('/')?;
    (!rest.contains(char::is_whitespace)).then_some(rest)
}

pub fn asked(text: &str) -> Option<&str> {
    text.strip_prefix('/')?
        .strip_prefix(FORK)
        .filter(|rest| rest.starts_with(char::is_whitespace))
        .map(str::trim_start)
}

pub fn matching(typed: &str, agent: &[Command]) -> Vec<Command> {
    let fits = |name: &str| {
        name.get(..typed.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(typed))
    };
    let own = Command {
        name: FORK.to_owned(),
        description: "Fork this chat to ask on the side. The agent keeps working and the main chat stays as it is."
            .to_owned(),
        hint: Some("question".to_owned()),
    };
    let theirs = agent
        .iter()
        .filter(|command| command.name != FORK && fits(&command.name))
        .cloned();
    fits(FORK)
        .then_some(own)
        .into_iter()
        .chain(theirs)
        .collect()
}

pub fn menu(
    items: &[Command],
    picked: usize,
    typed: &str,
    agent: &str,
    name: &str,
    pick: Pick,
    cx: &App,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let mut rows: Vec<AnyElement> = Vec::new();
    let mut group = None;
    for (ix, item) in items.iter().enumerate() {
        let own = item.name == FORK;
        if group != Some(own) {
            group = Some(own);
            let label = if own {
                "CORVO".to_owned()
            } else {
                name.to_uppercase()
            };
            rows.push(
                h_flex()
                    .gap_1p5()
                    .h(px(28.))
                    .px_2()
                    .pt_1p5()
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.muted_foreground)
                    .when(!own, |row| {
                        row.child(AgentLogo::new(agent.to_owned()).size(px(14.)))
                    })
                    .child(label)
                    .into_any_element(),
            );
        }
        rows.push(row(item, ix, ix == picked, typed, pick.clone(), cx));
    }
    v_flex()
        .id("commands")
        .occlude()
        .mb_2()
        .p_1()
        .rounded(px(8.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.popover)
        .shadow_lg()
        .children(rows)
        .child(
            h_flex()
                .gap_4()
                .h(px(32.))
                .mt_1()
                .px_2()
                .border_t_1()
                .border_color(theme.border)
                .text_xs()
                .child(legend::hint(&["↑", "↓"], "choose", cx))
                .child(legend::hint(&["Tab"], "pick", cx))
                .child(legend::hint(&["Esc"], "close", cx)),
        )
}

fn row(item: &Command, ix: usize, on: bool, typed: &str, pick: Pick, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let (glyph, tint, wash) = if item.name == FORK {
        (
            Glyph::MessageSquareReply,
            theme.blue,
            theme.blue.opacity(0.12),
        )
    } else {
        (Glyph::SquareSlash, theme.muted_foreground, theme.secondary)
    };
    let (head, tail) = item.name.split_at(typed.len().min(item.name.len()));
    div()
        .id(("command", ix))
        .flex()
        .items_center()
        .gap_2p5()
        .h(px(34.))
        .px_2()
        .rounded(px(6.))
        .cursor_pointer()
        .hover(|row| row.bg(theme.list_hover))
        .when(on, |row| row.bg(theme.muted))
        .on_click(move |_, window, cx| pick(ix, window, cx))
        .child(
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .size(px(22.))
                .rounded(px(6.))
                .bg(wash)
                .child(Icon::new(glyph).size(px(13.)).text_color(tint)),
        )
        .child(
            h_flex()
                .flex_shrink_0()
                .font_family(theme.mono_font_family.clone())
                .text_size(px(13.))
                .child("/")
                .child(div().text_color(theme.blue).child(head.to_owned()))
                .child(tail.to_owned()),
        )
        .children(item.hint.as_ref().map(|hint| {
            div()
                .flex_shrink_0()
                .font_family(theme.mono_font_family.clone())
                .text_xs()
                .text_color(theme.muted_foreground.opacity(0.7))
                .child(format!("<{hint}>"))
        }))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(13.))
                .text_color(theme.muted_foreground)
                .child(item.description.clone()),
        )
        .into_any_element()
}

pub fn pill(cx: &App) -> impl IntoElement + use<> {
    let blue = cx.theme().blue;
    Tag::custom(blue.opacity(0.12), blue, blue.opacity(0.5))
        .xsmall()
        .child(
            h_flex()
                .gap_1()
                .child(Icon::new(Glyph::MessageSquareReply).size(px(11.)))
                .child(FORK),
        )
}
