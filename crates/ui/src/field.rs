use gpui_kit::component::Sizable as _;
use gpui_kit::component::input::{Input, InputState, TextareaState};
use gpui_kit::{Context, Entity, IntoElement, SharedString, Window};

pub use gpui_kit::component::input::InputEvent as Event;

pub type State = InputState;

pub fn state(
    placeholder: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut Context<State>,
) -> State {
    InputState::new(window, cx).placeholder(placeholder)
}

pub fn message(
    placeholder: impl Into<SharedString>,
    rows: usize,
    window: &mut Window,
    cx: &mut Context<TextareaState>,
) -> TextareaState {
    TextareaState::new(window, cx)
        .auto_grow(1, rows)
        .submit_on_enter(true)
        .placeholder(placeholder)
}

pub fn view(state: &Entity<State>) -> impl IntoElement + use<> {
    Input::new(state)
}

pub fn compact(state: &Entity<State>) -> impl IntoElement + use<> {
    Input::new(state).xsmall()
}
