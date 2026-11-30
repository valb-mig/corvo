pub mod chats;
pub mod code;
pub mod dock;
pub mod files;
pub mod finds;
pub mod git;
pub mod hidden;
pub mod missing;
pub mod overview;
pub mod screen;
pub mod scripts;
pub mod stack;
pub mod terminals;

use std::path::Path;

use corvo_ui::file_icon::FolderIcon;
use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::{App, FontWeight, IntoElement, ParentElement as _, Styled as _, div, px};

// The heading over what a list holds of one project: its folder and its name.
pub fn project_heading(project: &Path, cx: &App) -> impl IntoElement + use<> {
    let name = project
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| project.display().to_string());
    h_flex()
        .gap_1p5()
        .px_2()
        .pt_2()
        .pb_0p5()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().foreground)
        .child(FolderIcon::new(name.clone()).size(px(14.)))
        .child(div().min_w_0().truncate().child(name))
}
