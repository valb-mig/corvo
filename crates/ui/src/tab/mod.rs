use std::rc::Rc;

use corvo_domain::Change;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, IconName, h_flex};
use gpui_kit::{
    App, Bounds, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, point,
    prelude::FluentBuilder as _, px,
};

use crate::button::Button;
use crate::file_icon::FileIcon;
use crate::git::tint;

type Pick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

// How wide a tab grows before its name is cut with `…`.
const WIDEST: f32 = 240.;
// The bar, and the room above the tabs in it.
const HEIGHT: f32 = 34.;
const ROOM: f32 = 4.;
// Between two tabs, holding the line that parts them.
const GAP: f32 = 4.;
// Before the first tab and after the last, so the curves at the foot of the active one show.
const INSET: f32 = 8.;
// The top corners of the active tab, and the curves its sides take into the line at its foot.
const CORNER: f32 = 8.;
const FLARE: f32 = 6.;

#[derive(Clone)]
pub struct Item {
    id: SharedString,
    label: SharedString,
    dirty: bool,
    change: Option<Change>,
    detail: Option<SharedString>,
    tip: Option<SharedString>,
}

impl Item {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, dirty: bool) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            dirty,
            change: None,
            detail: None,
            tip: None,
        }
    }

    // How the file stands against the last commit: its letter follows the name.
    pub fn change(mut self, change: Option<Change>) -> Self {
        self.change = change;
        self
    }

    // Shown dim after the name, as the folder that tells apart files of the same name.
    pub fn detail(mut self, detail: Option<String>) -> Self {
        self.detail = detail.map(Into::into);
        self
    }

    // Shown while the mouse is on the tab, as the whole path of the file.
    pub fn tip(mut self, tip: impl Into<SharedString>) -> Self {
        self.tip = Some(tip.into());
        self
    }
}

#[derive(IntoElement)]
pub struct Bar {
    id: ElementId,
    items: Vec<Item>,
    active: Option<usize>,
    scroll: Option<ScrollHandle>,
    on_pick: Option<Pick>,
    on_close: Option<Pick>,
}

impl Bar {
    pub fn new(id: impl Into<ElementId>, items: Vec<Item>) -> Self {
        Self {
            id: id.into(),
            items,
            active: None,
            scroll: None,
            on_pick: None,
            on_close: None,
        }
    }

    pub fn active(mut self, ix: Option<usize>) -> Self {
        self.active = ix;
        self
    }

    // Where the tabs scroll to, so the active one can be brought in sight.
    pub fn scroll(mut self, scroll: &ScrollHandle) -> Self {
        self.scroll = Some(scroll.clone());
        self
    }

    pub fn on_pick(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(f));
        self
    }

    pub fn on_close(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for Bar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (line, ground, hover) = (theme.border, theme.background, theme.secondary);
        let (warning, muted, bright) = (theme.warning, theme.muted_foreground, theme.foreground);
        let (on_pick, on_close) = (self.on_pick, self.on_close);
        let active = self.active;
        let count = self.items.len();

        let tabs = self.items.into_iter().enumerate().map(|(ix, item)| {
            let group = SharedString::from(format!("tab:{}", item.id));
            let picked = active == Some(ix);
            // The line between two tabs, left out beside the active one.
            let parted = ix + 1 < count && !picked && active != Some(ix + 1);
            let on_pick = on_pick.clone();
            let on_close = on_close.clone();
            let close = move |window: &mut Window, cx: &mut App| {
                if let Some(close) = &on_close {
                    close(ix, window, cx);
                }
            };
            let closer = close.clone();
            // Only the active tab reads bright; the others light up under the mouse.
            let name = div()
                .min_w_0()
                .truncate()
                .text_color(if picked { bright } else { muted })
                .group_hover(group.clone(), |name| name.text_color(bright))
                .child(item.label.clone());
            let detail = item.detail.map(|detail| {
                div()
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(muted.opacity(0.7))
                    .child(detail)
            });
            // How the file stands against the last commit, as the letter git lists it with.
            let change = item.change.map(|change| {
                div()
                    .flex_shrink_0()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(tint(change, cx))
                    .child(change.letter().to_string())
            });
            // The close button sits where the dot of an unsaved file is, the dot giving way to
            // it under the mouse. A saved file shows it only on the active tab or under the
            // mouse.
            let button = Button::ghost(ElementId::Name(format!("close:{}", item.id).into()))
                .icon(IconName::Close)
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    close(window, cx);
                });
            let shown = picked && !item.dirty;
            let slot = div()
                .relative()
                .size(px(16.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .children(item.dirty.then(|| {
                    div()
                        .absolute()
                        .text_color(warning)
                        .group_hover(group.clone(), |dot| dot.invisible())
                        .child("●")
                }))
                .child(
                    div()
                        .when(!shown, |close| {
                            close
                                .invisible()
                                .group_hover(group.clone(), |close| close.visible())
                        })
                        .child(button),
                );
            // The others take a soft fill under the mouse, set in from their edges.
            let fill = (!picked).then(|| {
                div()
                    .absolute()
                    .top(px(2.))
                    .bottom(px(4.))
                    .left(px(2.))
                    .right(px(2.))
                    .rounded(px(6.))
                    .bg(hover)
                    .invisible()
                    .group_hover(group.clone(), |fill| fill.visible())
            });
            let parting = parted.then(|| {
                div()
                    .absolute()
                    .right(px(-GAP / 2.))
                    .top(px(8.))
                    .bottom(px(10.))
                    .w(px(1.))
                    .bg(line)
            });
            div()
                .id(ix)
                .group(group.clone())
                .relative()
                .flex_shrink_0()
                .max_w(px(WIDEST))
                .h(px(HEIGHT - ROOM))
                .pb(px(2.))
                .px_3()
                .flex()
                .items_center()
                .gap_2()
                .text_sm()
                .when(picked, |tab| tab.child(shape(line, ground)))
                .children(fill)
                .children(parting)
                .child(FileIcon::new(item.label).size(px(14.)))
                .child(
                    h_flex()
                        .min_w_0()
                        .gap_1p5()
                        .child(name)
                        .children(detail)
                        .children(change),
                )
                .child(slot)
                .on_click(move |_, window, cx| {
                    if let Some(pick) = &on_pick {
                        pick(ix, window, cx);
                    }
                })
                // The middle button closes a tab, as in a browser.
                .on_mouse_down(MouseButton::Middle, move |_, window, cx| {
                    cx.stop_propagation();
                    closer(window, cx);
                })
                .when_some(item.tip, |tab, tip| {
                    tab.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                })
        });

        let row = div()
            .id(self.id)
            .size_full()
            .flex()
            .items_end()
            .px(px(INSET))
            .gap(px(GAP))
            .overflow_x_scroll()
            .when_some(self.scroll, |row, scroll| row.track_scroll(&scroll))
            .children(tabs);
        div()
            .relative()
            .flex_shrink_0()
            .w_full()
            .h(px(HEIGHT))
            // The line the tabs stand on, across the whole pane and not only under the tabs.
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(1.))
                    .bg(line),
            )
            .child(row)
    }
}

// The active tab: an outline rising from the line at its foot, rounded on top, filled with the
// ground of the pane so that it opens into the file below it.
fn shape(line: Hsla, ground: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            if let Ok(fill) = outline(bounds, PathBuilder::fill(), true).build() {
                window.paint_path(fill, ground);
            }
            if let Ok(stroke) = outline(bounds, PathBuilder::stroke(px(1.)), false).build() {
                window.paint_path(stroke, line);
            }
        },
    )
    .absolute()
    .top_0()
    .bottom_0()
    .left(px(-FLARE))
    .right(px(-FLARE))
}

// A stroke is traced on half pixels, so its one pixel lands on one row of them and meets the
// line at the foot.
fn outline(bounds: Bounds<Pixels>, mut path: PathBuilder, closed: bool) -> PathBuilder {
    let half = px(if closed { 0. } else { 0.5 });
    let (flare, corner) = (px(FLARE), px(CORNER));
    let (left, right) = (bounds.left(), bounds.right());
    let (top, foot) = (bounds.top() + half, bounds.bottom() - half);
    let (start, end) = (left + flare + half, right - flare - half);
    path.move_to(point(left, foot));
    quarter(
        &mut path,
        point(left, foot),
        point(start, foot),
        point(start, foot - flare),
    );
    path.line_to(point(start, top + corner));
    quarter(
        &mut path,
        point(start, top + corner),
        point(start, top),
        point(start + corner, top),
    );
    path.line_to(point(end - corner, top));
    quarter(
        &mut path,
        point(end - corner, top),
        point(end, top),
        point(end, top + corner),
    );
    path.line_to(point(end, foot - flare));
    quarter(
        &mut path,
        point(end, foot - flare),
        point(end, foot),
        point(right, foot),
    );
    if closed {
        path.close();
    }
    path
}

// A quarter circle from `from` to `to`, whose tangents meet at `corner`.
fn quarter(path: &mut PathBuilder, from: Point<Pixels>, corner: Point<Pixels>, to: Point<Pixels>) {
    // How far along the tangents the control points sit for a cubic to make a quarter circle.
    const K: f32 = 0.552_284_8;
    path.cubic_bezier_to(to, from + (corner - from) * K, to + (corner - to) * K);
}
