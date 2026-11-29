use std::path::{Path, PathBuf};

use corvo_domain::{Place, Workbench, owner};
use corvo_ui::button::Button;
use corvo_ui::file_icon::{FileIcon, FolderIcon};
use gpui_kit::assets::IconName as Glyph;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use crate::home::tilde;
use crate::pane::overview::Overview;
use crate::pane::project_heading;

// What is hidden from the home: a group, by its id, name and how many cards it has, or a card.
enum Row {
    Group(u64, String, usize),
    Card(Place, String),
}

// The cards and groups hidden from the home, each with a way back, under the project they are
// in, as the status bar opens it.
pub struct Hidden {
    bench: Entity<Workbench>,
    home: Entity<Overview>,
}

impl Hidden {
    pub fn new(bench: Entity<Workbench>, home: Entity<Overview>) -> Self {
        Self { bench, home }
    }

    fn show(&mut self, place: Option<Place>, window: &mut Window, cx: &mut Context<Self>) {
        self.home
            .update(cx, |home, cx| home.show_hidden(place, window, cx));
        cx.notify();
    }

    fn show_group(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.home
            .update(cx, |home, cx| home.show_group(id, window, cx));
        cx.notify();
    }

    fn group_row(
        &self,
        ix: usize,
        id: u64,
        name: String,
        members: usize,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let view = cx.entity().downgrade();
        let held = match members {
            1 => "Group · 1 card".to_owned(),
            n => format!("Group · {n} cards"),
        };
        h_flex()
            .id(("hidden-group", ix))
            .px_2()
            .py_1()
            .gap_2()
            .rounded_md()
            .hover(|style| style.bg(theme.list_hover))
            .child(Icon::new(Glyph::Group).small().text_color(muted))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(name))
                    .child(div().truncate().text_xs().text_color(muted).child(held)),
            )
            .child(Button::ghost(("show-group", ix)).label("Show").on_click(
                move |_, window, cx| {
                    view.update(cx, |this, cx| this.show_group(id, window, cx))
                        .ok();
                },
            ))
    }

    fn card_row(
        &self,
        ix: usize,
        place: Place,
        name: String,
        project: Option<&Path>,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let (icon, at) = look(&place, &name, project, cx);
        let view = cx.entity().downgrade();
        h_flex()
            .id(("hidden-row", ix))
            .px_2()
            .py_1()
            .gap_2()
            .rounded_md()
            .hover(|style| style.bg(theme.list_hover))
            .child(icon)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(name))
                    .child(div().truncate().text_xs().text_color(muted).child(at)),
            )
            .child(Button::ghost(("show-hidden", ix)).label("Show").on_click(
                move |_, window, cx| {
                    let place = place.clone();
                    view.update(cx, |this, cx| this.show(Some(place), window, cx))
                        .ok();
                },
            ))
    }
}

impl Render for Hidden {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let atlas = self.bench.read(cx).atlas();
        let projects = atlas.projects().to_vec();
        // Each project in the order they are linked, then what is in none of them.
        let mut sections: Vec<(Option<PathBuf>, Vec<Row>)> = projects
            .iter()
            .map(|project| (Some(project.clone()), Vec::new()))
            .collect();
        sections.push((None, Vec::new()));
        let mut file = |path: Option<&Path>, row: Row| {
            let project = path.and_then(|path| owner(path, &projects));
            let at = project
                .and_then(|project| projects.iter().position(|known| known == project))
                .unwrap_or(projects.len());
            sections[at].1.push(row);
        };
        // A group is under the project of its first card.
        for group in atlas.groups().iter().filter(|group| group.is_hidden()) {
            let first = group.members().first().map(Path::new);
            let row = Row::Group(group.id(), group.name().to_owned(), group.members().len());
            file(first, row);
        }
        for (place, name) in atlas.hidden() {
            let path = match place {
                Place::Node(path) | Place::Symbol(path, _) => path.clone(),
            };
            file(Some(&path), Row::Card(place.clone(), name.to_owned()));
        }
        let count: usize = sections.iter().map(|(_, rows)| rows.len()).sum();
        let several = projects.len() > 1;
        let muted = theme.muted_foreground;

        let mut list = v_flex()
            .id("hidden")
            .w(px(320.))
            .max_h(px(360.))
            .overflow_y_scroll()
            .gap_0p5()
            .text_sm();
        if count == 0 {
            list = list.child(
                div()
                    .px_2()
                    .py_1()
                    .text_color(muted)
                    .child("Nothing hidden. Right click a card on the home to hide it."),
            );
        }
        let mut ix = 0;
        for (project, rows) in sections {
            if rows.is_empty() {
                continue;
            }
            // With one project, its name over the list says nothing.
            if several {
                list = list.child(match &project {
                    Some(project) => project_heading(project, cx).into_any_element(),
                    None => div()
                        .px_2()
                        .pt_2()
                        .pb_0p5()
                        .text_xs()
                        .text_color(muted)
                        .child("Elsewhere")
                        .into_any_element(),
                });
            }
            for row in rows {
                ix += 1;
                list = list.child(match row {
                    Row::Group(id, name, members) => {
                        self.group_row(ix, id, name, members, cx).into_any_element()
                    }
                    Row::Card(place, name) => self
                        .card_row(ix, place, name, project.as_deref(), cx)
                        .into_any_element(),
                });
            }
        }
        if count > 1 {
            let view = cx.entity().downgrade();
            list = list.child(
                h_flex()
                    .px_1()
                    .pt_1()
                    .border_t_1()
                    .border_color(theme.border)
                    .child(Button::ghost("show-all-hidden").label("Show all").on_click(
                        move |_, window, cx| {
                            view.update(cx, |this, cx| this.show(None, window, cx)).ok();
                        },
                    )),
            );
        }
        list
    }
}

// The icon of a hidden card, and where it is.
fn look(
    place: &Place,
    name: &str,
    project: Option<&Path>,
    cx: &Context<Hidden>,
) -> (AnyElement, String) {
    let size = px(16.);
    // From its project's name down, as the cards tell where they are, or in full outside it.
    let near = |path: &Path| match project
        .and_then(|project| Some((project, path.strip_prefix(project).ok()?)))
    {
        Some((project, rest)) => {
            let name = project
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            if rest.as_os_str().is_empty() {
                name
            } else {
                format!("{name}/{}", rest.display())
            }
        }
        None => tilde(path),
    };
    match place {
        Place::Node(path) => {
            let icon = if path.is_dir() {
                FolderIcon::new(name.to_owned())
                    .size(size)
                    .into_any_element()
            } else {
                FileIcon::new(name.to_owned()).size(size).into_any_element()
            };
            (icon, near(path.parent().unwrap_or(path)))
        }
        Place::Symbol(file, _) => {
            let icon = Icon::new(Glyph::Braces)
                .small()
                .text_color(cx.theme().muted_foreground)
                .into_any_element();
            (icon, near(file))
        }
    }
}
