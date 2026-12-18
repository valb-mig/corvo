use gpui_kit::{App, Global, Hsla, rgb};

struct Mark;

impl Global for Mark {}

pub fn mark(cx: &mut App) {
    cx.set_global(Mark);
}

pub fn on(cx: &App) -> bool {
    cx.has_global::<Mark>()
}

pub fn tint() -> Hsla {
    rgb(0xcc6633).into()
}
