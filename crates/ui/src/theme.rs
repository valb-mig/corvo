use corvo_domain::CodeSize;
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{Anchor, App, px};

// The families the code, the terminal and the diffs are set in, by preference: Caskaydia Cove,
// Cascadia Code with the icons of Nerd Fonts the prompts of shells draw; then the same letters
// without its ligatures; then Cascadia itself. The first the machine has is taken; with none of
// them, the theme's own. A family the machine lacks can't be named: GPUI fails on the first line
// it lays out in it. GPUI knows a family by its typographic name, the one every weight shares.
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

// The editor, the diffs and the terminal take the theme's size for code.
pub fn set_code_size(code: CodeSize, cx: &mut App) {
    Theme::update(cx, |theme| theme.mono_font_size = px(code.px()));
}

// The first of `CODE_FONTS` among the families installed.
pub fn code_font(installed: &[String]) -> Option<&'static str> {
    CODE_FONTS
        .into_iter()
        .find(|family| installed.iter().any(|name| name == family))
}
