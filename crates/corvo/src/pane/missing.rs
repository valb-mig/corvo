use corvo_domain::{Install, batch};
use corvo_ui::button::Button;
use gpui_kit::assets::IconName as Glyph;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::{
    Context, EventEmitter, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

#[derive(Clone)]
pub enum Event {
    // A command line to run in a terminal, under the name given.
    Run(String, String),
    // The page to get a program from.
    Open(String),
}

// A program the code needs and did not find, and how to install it.
struct Need {
    program: String,
    install: Install,
}

// The programs the code needs and did not find, as the status bar opens them: each with a way to
// install it, and over them a button that installs at once all a command installs.
#[derive(Default)]
pub struct Missing {
    needs: Vec<Need>,
}

impl EventEmitter<Event> for Missing {}

impl Missing {
    // Lists a program missing, once.
    pub fn add(&mut self, program: String, hint: &str, cx: &mut Context<Self>) {
        if self.needs.iter().any(|need| need.program == program) {
            return;
        }
        self.needs.push(Need {
            program,
            install: Install::of(hint),
        });
        cx.notify();
    }

    // Takes off the list the programs that are there now.
    pub fn found(&mut self, programs: &[String], cx: &mut Context<Self>) {
        self.needs.retain(|need| !programs.contains(&need.program));
        cx.notify();
    }

    pub fn programs(&self) -> Vec<String> {
        self.needs.iter().map(|need| need.program.clone()).collect()
    }

    pub fn len(&self) -> usize {
        self.needs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.needs.is_empty()
    }

    fn row(&self, ix: usize, need: &Need, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let (label, how, event) = match &need.install {
            Install::Run(command) => (
                "Install",
                command.clone(),
                Event::Run(format!("install {}", need.program), command.clone()),
            ),
            Install::Link(url) => ("Open page", url.clone(), Event::Open(url.clone())),
        };
        h_flex()
            .id(("missing", ix))
            .px_2()
            .py_1()
            .gap_2()
            .rounded_md()
            .hover(|style| style.bg(theme.list_hover))
            .child(
                Icon::new(Glyph::TriangleAlert)
                    .small()
                    .text_color(theme.warning),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(need.program.clone()))
                    .child(
                        div()
                            .truncate()
                            .text_xs()
                            .font_family(theme.mono_font_family.clone())
                            .text_color(muted)
                            .child(how),
                    ),
            )
            .child(
                Button::ghost(("install", ix))
                    .label(label)
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone()))),
            )
    }
}

impl Render for Missing {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        // What a click on each would run, as one line; the pages are left to open one by one.
        let all = batch(self.needs.iter().filter_map(|need| need.install.command()));
        let head = h_flex()
            .px_2()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(muted)
                    .child("NOT INSTALLED"),
            )
            .children(all.map(|line| {
                Button::primary("install-all")
                    .label("Install all")
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(Event::Run("install".to_owned(), line.clone()));
                    }))
            }));
        if self.needs.is_empty() {
            return v_flex().w(px(360.)).child(
                div()
                    .px_2()
                    .py_1()
                    .text_sm()
                    .text_color(muted)
                    .child("Everything the code needs is installed."),
            );
        }
        let rows: Vec<_> = self
            .needs
            .iter()
            .enumerate()
            .map(|(ix, need)| self.row(ix, need, cx))
            .collect();
        v_flex().w(px(360.)).gap_1().text_sm().child(head).child(
            v_flex()
                .id("missing-list")
                .max_h(px(420.))
                .overflow_y_scroll()
                .children(rows),
        )
    }
}
