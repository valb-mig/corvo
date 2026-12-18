use std::rc::Rc;

use gpui_kit::assets::IconName as Glyph;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Selectable as _, Sizable as _, h_flex, v_flex,
};
use gpui_kit::{
    AnimationExt as _, App, ElementId, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, SharedString, Styled as _, Window, div, px,
};

use crate::motion;

pub const WIDTH: f32 = 400.;
const INSET: f32 = 8.;

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

pub fn toggle(
    id: impl Into<ElementId>,
    glyph: Glyph,
    on: bool,
    tooltip: impl Into<SharedString>,
    f: impl Fn(&mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .ghost()
        .xsmall()
        .compact()
        .icon(glyph)
        .selected(on)
        .toggled(on)
        .tooltip(tooltip.into())
        .on_click(move |_, window, cx| f(window, cx))
}

pub fn icon(
    id: impl Into<ElementId>,
    glyph: Glyph,
    tooltip: impl Into<SharedString>,
    enabled: bool,
    f: impl Fn(&mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .ghost()
        .xsmall()
        .icon(glyph)
        .disabled(!enabled)
        .tooltip(tooltip.into())
        .on_click(move |_, window, cx| f(window, cx))
}

pub fn field(state: &Entity<InputState>) -> Input {
    Input::new(state).small().focus_bordered(true).shadow_none()
}

pub enum Count {
    Idle,
    At(usize, usize),
    None,
}

#[derive(IntoElement)]
pub struct FindBar {
    query: Entity<InputState>,
    replace: Entity<InputState>,
    case: bool,
    replacing: bool,
    count: Count,
    on_case: Option<Handler>,
    on_toggle: Option<Handler>,
    on_prev: Option<Handler>,
    on_next: Option<Handler>,
    on_replace: Option<Handler>,
    on_replace_all: Option<Handler>,
    on_close: Option<Handler>,
}

impl FindBar {
    pub fn new(query: &Entity<InputState>, replace: &Entity<InputState>) -> Self {
        Self {
            query: query.clone(),
            replace: replace.clone(),
            case: false,
            replacing: false,
            count: Count::Idle,
            on_case: None,
            on_toggle: None,
            on_prev: None,
            on_next: None,
            on_replace: None,
            on_replace_all: None,
            on_close: None,
        }
    }

    pub fn case(mut self, case: bool) -> Self {
        self.case = case;
        self
    }

    pub fn replacing(mut self, replacing: bool) -> Self {
        self.replacing = replacing;
        self
    }

    pub fn count(mut self, count: Count) -> Self {
        self.count = count;
        self
    }

    pub fn on_case(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_case = Some(Rc::new(f));
        self
    }

    pub fn on_toggle(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    pub fn on_prev(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_prev = Some(Rc::new(f));
        self
    }

    pub fn on_next(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_next = Some(Rc::new(f));
        self
    }

    pub fn on_replace(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_replace = Some(Rc::new(f));
        self
    }

    pub fn on_replace_all(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_replace_all = Some(Rc::new(f));
        self
    }

    pub fn on_close(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }
}

fn run(handler: &Option<Handler>) -> impl Fn(&mut Window, &mut App) + 'static {
    let handler = handler.clone();
    move |window, cx| {
        if let Some(f) = &handler {
            f(window, cx);
        }
    }
}

impl RenderOnce for FindBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let found = matches!(self.count, Count::At(..));
        let (label, color) = match self.count {
            Count::Idle => (SharedString::default(), theme.muted_foreground),
            Count::At(at, of) => (format!("{at} of {of}").into(), theme.muted_foreground),
            Count::None => ("No results".into(), theme.danger),
        };
        let chevron = if self.replacing {
            Glyph::ChevronDown
        } else {
            Glyph::ChevronRight
        };
        let find = h_flex()
            .gap_1()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(field(&self.query).suffix(toggle(
                        "find-case",
                        Glyph::CaseSensitive,
                        self.case,
                        "Match case",
                        run(&self.on_case),
                    ))),
            )
            .child(
                div()
                    .w(px(64.))
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(color)
                    .truncate()
                    .child(label),
            )
            .child(icon(
                "find-prev",
                Glyph::ArrowUp,
                "Previous (Shift+Enter)",
                found,
                run(&self.on_prev),
            ))
            .child(icon(
                "find-next",
                Glyph::ArrowDown,
                "Next (Enter)",
                found,
                run(&self.on_next),
            ))
            .child(icon(
                "find-close",
                Glyph::Close,
                "Close (Esc)",
                true,
                run(&self.on_close),
            ));
        let replace = self.replacing.then(|| {
            h_flex()
                .gap_1()
                .child(div().flex_1().min_w_0().child(field(&self.replace)))
                .child(div().w(px(64.)).flex_shrink_0())
                .child(icon(
                    "find-replace",
                    Glyph::Replace,
                    "Replace",
                    found,
                    run(&self.on_replace),
                ))
                .child(icon(
                    "find-replace-all",
                    Glyph::ReplaceAll,
                    "Replace all",
                    found,
                    run(&self.on_replace_all),
                ))
                .child(div().w(px(22.)).flex_shrink_0())
        });

        h_flex()
            .id("find-bar")
            .absolute()
            .top(px(INSET))
            .right(px(INSET))
            .w(px(WIDTH))
            .items_start()
            .gap_1()
            .p_1()
            .occlude()
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.sidebar)
            .shadow_lg()
            .child(icon(
                "find-toggle",
                chevron,
                "Replace (Ctrl+H)",
                true,
                run(&self.on_toggle),
            ))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(find)
                    .children(replace),
            )
            .with_animation("find-bar", motion::opening(), |bar, delta| {
                bar.top(px(INSET - 6. * (1. - delta))).opacity(delta)
            })
    }
}
