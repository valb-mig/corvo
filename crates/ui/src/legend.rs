use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::{App, IntoElement, ParentElement as _, Styled as _, div, px};

pub fn hint(keys: &[&str], what: &'static str, cx: &App) -> impl IntoElement + use<> {
    let muted = cx.theme().muted_foreground;
    h_flex()
        .gap_1()
        .children(keys.iter().map(|key| kbd(key, cx)))
        .child(div().text_color(muted).child(what))
}

fn kbd(key: &str, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    div()
        .min_w(px(18.))
        .h(px(18.))
        .px_1()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.secondary)
        .text_color(theme.muted_foreground)
        .font_family(theme.mono_font_family.clone())
        .text_size(px(10.5))
        .child(key.to_owned())
}
