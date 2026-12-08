use corvo_domain::CodeSize;
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{Anchor, App, px};

pub const CODE_FONTS: [&str; 4] = [
    "CaskaydiaCove Nerd Font",
    "CaskaydiaMono Nerd Font",
    "Cascadia Code",
    "Cascadia Mono",
];

pub fn apply(code: CodeSize, cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    let installed = cx.text_system().all_font_names();
    Theme::update(cx, |theme| {
        theme.notification.placement = Anchor::TopCenter;
        if let Some(family) = code_font(&installed) {
            theme.mono_font_family = family.into();
        }
        theme.mono_font_size = px(code.px());
    });
}

pub fn set_code_size(code: CodeSize, cx: &mut App) {
    Theme::update(cx, |theme| theme.mono_font_size = px(code.px()));
}

pub fn code_font(installed: &[String]) -> Option<&'static str> {
    CODE_FONTS
        .into_iter()
        .find(|family| installed.iter().any(|name| name == family))
}
