use gpui_kit::assets::IconName as Glyph;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Selectable as _, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Div, ElementId, InteractiveElement as _, IntoElement, ParentElement,
    RenderOnce, SharedString, Styled as _, Window, div, px,
};

// The width of a drawer, and of one that needs more room, as one with lines of code in it.
pub const WIDTH: f32 = 280.;
pub const WIDE: f32 = 360.;

#[derive(IntoElement)]
pub struct Drawer {
    id: ElementId,
    width: f32,
    children: Vec<AnyElement>,
}

impl Drawer {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            width: WIDTH,
            children: Vec::new(),
        }
    }

    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

impl ParentElement for Drawer {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Drawer {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        v_flex()
            .id(self.id)
            .flex_shrink_0()
            .h_full()
            .w(px(self.width))
            .overflow_hidden()
            .border_l_1()
            .border_color(theme.sidebar_border)
            .bg(theme.sidebar)
            .children(self.children)
    }
}

pub fn beside(body: impl IntoElement, drawer: Option<Drawer>) -> Div {
    h_flex()
        .size_full()
        .child(div().relative().flex_1().min_w_0().h_full().child(body))
        .children(drawer)
}

// The tabs along the top of a drawer that holds more than one panel.
pub fn tabs() -> Div {
    h_flex().gap_1().px_2().py_1().flex_shrink_0()
}

// A tab of a drawer: its icon and name, pressed while its panel is the one shown.
pub fn tab(
    id: impl Into<ElementId>,
    glyph: Glyph,
    label: impl Into<SharedString>,
    shown: bool,
    f: impl Fn(&mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id)
        .ghost()
        .xsmall()
        .icon(glyph)
        .label(label.into())
        .selected(shown)
        .on_click(move |_, window, cx| f(window, cx))
}
