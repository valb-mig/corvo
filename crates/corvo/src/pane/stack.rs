use std::collections::HashSet;

use corvo_domain::{Anatomy, Docker, Manifest, Share};
use corvo_ui::file_icon::FileIcon;
use corvo_ui::framework_icon::FrameworkIcon;
use corvo_ui::language_icon::LanguageIcon;
use gpui_kit::assets::IconName as Glyph;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Context, Div, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

// What the project in front is made of, as the status bar opens it: the frameworks it is built
// on, its languages with their share of the files, how it runs in containers, and the packages
// of each manifest, listed once the manifest is clicked.
#[derive(Default)]
pub struct Stack {
    shares: Vec<Share>,
    anatomy: Anatomy,
    // The manifests whose packages are listed, by their file.
    unfolded: HashSet<&'static str>,
}

impl Stack {
    pub fn set(&mut self, shares: Vec<Share>, anatomy: Anatomy, cx: &mut Context<Self>) {
        self.shares = shares;
        self.anatomy = anatomy;
        cx.notify();
    }

    fn fold(&mut self, file: &'static str, cx: &mut Context<Self>) {
        if !self.unfolded.remove(file) {
            self.unfolded.insert(file);
        }
        cx.notify();
    }

    fn frameworks(&self) -> Div {
        h_flex().flex_wrap().gap_x_4().gap_y_1().px_2().children(
            self.anatomy.frameworks().iter().map(|framework| {
                h_flex()
                    .gap_1p5()
                    .child(FrameworkIcon::new(*framework).size(px(16.)))
                    .child(*framework)
            }),
        )
    }

    fn languages(&self, cx: &App) -> Div {
        let theme = cx.theme();
        let total: usize = self.shares.iter().map(Share::files).sum();
        let mut list = v_flex().gap_1();
        if self.shares.is_empty() {
            return list.child(
                div()
                    .px_2()
                    .text_color(theme.muted_foreground)
                    .child("No code found in this project."),
            );
        }
        for share in &self.shares {
            let part = share.files() as f32 / total.max(1) as f32;
            let files = match share.files() {
                1 => "1 file".to_owned(),
                n => format!("{n} files"),
            };
            list = list.child(
                v_flex()
                    .px_2()
                    .py_1()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(LanguageIcon::new(share.name()).size(px(16.)))
                            .child(div().flex_1().child(share.name()))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(format!("{files} · {:.0}%", part * 100.)),
                            ),
                    )
                    .child(
                        div()
                            .h(px(3.))
                            .w_full()
                            .rounded_full()
                            .bg(theme.border)
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui_kit::relative(part))
                                    .rounded_full()
                                    .bg(theme.muted_foreground),
                            ),
                    ),
            );
        }
        list
    }

    // The services of the compose file, then the Dockerfiles none of them is built from, then
    // the configs of nginx.
    fn docker(&self, docker: &Docker, cx: &App) -> Div {
        let theme = cx.theme();
        let (muted, mono) = (theme.muted_foreground, theme.mono_font_family.clone());
        let mut list = v_flex().gap_0p5();
        if let Some(compose) = docker.compose() {
            let count = match docker.services().len() {
                1 => "1 service".to_owned(),
                n => format!("{n} services"),
            };
            list = list.child(
                h_flex()
                    .px_2()
                    .gap_2()
                    .text_xs()
                    .text_color(muted)
                    .child(div().font_family(mono.clone()).child(compose))
                    .child(count),
            );
        }
        for service in docker.services() {
            let runs = service
                .image()
                .map(str::to_owned)
                .or_else(|| service.build());
            let ports: Vec<String> = service
                .ports()
                .iter()
                .map(|port| format!(":{}", published(port)))
                .collect();
            list = list.child(
                h_flex()
                    .px_2()
                    .py_0p5()
                    .gap_2()
                    .child(Icon::new(Glyph::Container).xsmall().text_color(muted))
                    .child(div().flex_shrink_0().child(service.name().to_owned()))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .font_family(mono.clone())
                            .text_color(muted)
                            .children(runs),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_xs()
                            .font_family(mono.clone())
                            .text_color(theme.blue)
                            .child(ports.join(" ")),
                    ),
            );
        }
        let built: Vec<String> = docker.services().iter().filter_map(|s| s.build()).collect();
        let files = docker
            .dockerfiles()
            .iter()
            .filter(|file| !built.contains(file))
            .map(|file| {
                (
                    FileIcon::new("Dockerfile").size(px(14.)).into_any_element(),
                    file,
                )
            });
        let nginx = docker.nginx().iter().map(|file| {
            let icon = Icon::new(Glyph::Server).xsmall().text_color(muted);
            (icon.into_any_element(), file)
        });
        for (icon, file) in files.chain(nginx) {
            list = list.child(
                h_flex().px_2().py_0p5().gap_2().child(icon).child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_xs()
                        .font_family(mono.clone())
                        .child(file.clone()),
                ),
            );
        }
        list
    }

    // A manifest's row, its count of packages on the right; a click lists them under it, those
    // needed only to work on the project last.
    fn manifest(&self, manifest: &Manifest, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, mono) = (theme.muted_foreground, theme.mono_font_family.clone());
        let file = manifest.file();
        let open = self.unfolded.contains(file);
        let dev = manifest.packages().iter().filter(|p| p.is_dev()).count();
        let count = match (manifest.packages().len() - dev, dev) {
            (n, 0) => n.to_string(),
            (0, dev) => format!("{dev} dev"),
            (n, dev) => format!("{n} · {dev} dev"),
        };
        let head = h_flex()
            .id(file)
            .px_2()
            .py_1()
            .gap_2()
            .rounded(px(6.))
            .cursor_pointer()
            .hover(|row| row.bg(theme.muted))
            .child(
                Icon::new(if open {
                    Glyph::ChevronDown
                } else {
                    Glyph::ChevronRight
                })
                .xsmall()
                .text_color(muted),
            )
            .child(FileIcon::new(file).size(px(14.)))
            .child(div().flex_1().child(file))
            .child(div().text_xs().text_color(muted).child(count))
            .on_click(cx.listener(move |this, _, _, cx| this.fold(file, cx)));
        if !open {
            return head.into_any_element();
        }
        let mut packages: Vec<_> = manifest.packages().iter().collect();
        packages.sort_by_key(|package| package.is_dev());
        let rows = packages.into_iter().map(|package| {
            h_flex()
                .pl(px(30.))
                .pr_2()
                .gap_2()
                .text_xs()
                .font_family(mono.clone())
                .text_color(if package.is_dev() {
                    muted
                } else {
                    theme.foreground
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(package.name().to_owned()),
                )
                .children(package.version().map(|version| {
                    div()
                        .flex_shrink_0()
                        .text_color(muted)
                        .child(version.to_owned())
                }))
        });
        v_flex()
            .gap_0p5()
            .child(head)
            .children(rows)
            .into_any_element()
    }
}

// The port a mapping publishes on the host: `8090` of `127.0.0.1:8090:80`, or the port itself
// when it maps none.
fn published(port: &str) -> &str {
    let parts: Vec<&str> = port.split(':').collect();
    match parts.len() {
        0 | 1 => port,
        n => parts[n - 2],
    }
}

// A part of the popup under its title.
fn section(title: &str, body: impl IntoElement, cx: &App) -> Div {
    v_flex()
        .gap_1()
        .child(
            div()
                .px_2()
                .text_size(px(11.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(cx.theme().muted_foreground)
                .child(title.to_uppercase()),
        )
        .child(body)
}

impl Render for Stack {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut sections = Vec::new();
        if !self.anatomy.frameworks().is_empty() {
            sections.push(section("Built on", self.frameworks(), cx));
        }
        sections.push(section("Languages", self.languages(cx), cx));
        let docker = self.anatomy.docker().clone();
        if !docker.is_empty() {
            sections.push(section("Docker", self.docker(&docker, cx), cx));
        }
        let manifests = self.anatomy.manifests().to_vec();
        if !manifests.is_empty() {
            let list = v_flex().children(
                manifests
                    .iter()
                    .map(|manifest| self.manifest(manifest, cx))
                    .collect::<Vec<_>>(),
            );
            sections.push(section("Packages", list, cx));
        }
        v_flex()
            .id("stack")
            .w(px(320.))
            .max_h(px(480.))
            .overflow_y_scroll()
            .gap_3()
            .text_sm()
            .children(sections)
    }
}
