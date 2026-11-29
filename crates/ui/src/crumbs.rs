use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex};
use gpui_kit::{
    AnyElement, App, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, px,
};

use crate::file_icon::{FileIcon, FolderIcon};
use crate::path;

// How many characters of folders the crumbs show between the project and the file; past that,
// the folders nearest the project give way to `…`, so the end, which tells the file apart,
// stays.
const MOST: usize = 60;

// Where a file is, over its code: its project, the folders down to it, and its name, each after
// a chevron.
#[derive(IntoElement)]
pub struct Crumbs {
    project: Option<SharedString>,
    folders: Vec<SharedString>,
    file: SharedString,
}

impl Crumbs {
    pub fn new(file: impl Into<SharedString>) -> Self {
        Self {
            project: None,
            folders: Vec::new(),
            file: file.into(),
        }
    }

    // The project the file is in, first and standing out.
    pub fn project(mut self, project: Option<impl Into<SharedString>>) -> Self {
        self.project = project.map(Into::into);
        self
    }

    // The folders from the project down to the file.
    pub fn folders(mut self, folders: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.folders = folders.into_iter().map(Into::into).collect();
        self
    }
}

impl RenderOnce for Crumbs {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, strong) = (theme.muted_foreground, theme.foreground);
        let size = px(14.);

        let mut folders = self.folders;
        let from = path::dropped(&folders, MOST);
        let folders = folders.split_off(from);

        let mut parts: Vec<AnyElement> = Vec::new();
        if let Some(project) = self.project {
            parts.push(
                h_flex()
                    .flex_shrink_0()
                    .gap_1()
                    .text_color(strong)
                    .font_weight(FontWeight::MEDIUM)
                    .child(FolderIcon::new(project.clone()).size(size))
                    .child(project)
                    .into_any_element(),
            );
        }
        if from > 0 {
            parts.push(div().flex_shrink_0().child("…").into_any_element());
        }
        for folder in folders {
            parts.push(div().flex_shrink_0().child(folder).into_any_element());
        }
        parts.push(
            h_flex()
                .min_w_0()
                .gap_1()
                .text_color(strong)
                .child(FileIcon::new(self.file.clone()).size(size))
                .child(div().min_w_0().truncate().child(self.file))
                .into_any_element(),
        );

        let mut row = h_flex()
            .flex_shrink_0()
            .w_full()
            .h(px(26.))
            .px_3()
            .gap_1()
            .overflow_hidden()
            .text_xs()
            .text_color(muted);
        for (ix, part) in parts.into_iter().enumerate() {
            if ix > 0 {
                row = row.child(
                    Icon::new(IconName::ChevronRight)
                        .xsmall()
                        .text_color(muted)
                        .flex_shrink_0(),
                );
            }
            row = row.child(part);
        }
        row
    }
}
