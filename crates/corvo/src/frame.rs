use std::cell::Cell;
use std::rc::Rc;

use corvo_domain::{Doc, Uuid, Workbench, Workspaces};
use corvo_fs::{Claim, Claims, LocalFs};
use corvo_syntax::TreeSitter;
use corvo_ui::notice;
use corvo_ui::titlebar::TitleBar;
use gpui_kit::assets::IconName as Glyph;
use gpui_kit::component::button::{Button as Trigger, ButtonVariant, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Subscription, Window, div, px,
};

use crate::home::{self, Facts, Home};
use crate::shell::{self, Shell};

enum Stage {
    Home(Entity<Home>),
    Shell { id: Uuid, shell: Entity<Shell> },
}

pub struct Frame {
    spaces: Entity<Workspaces>,
    // What the list of workspaces read of the projects, kept for when it comes back.
    facts: Entity<Facts>,
    stage: Stage,
    claims: Claims,
    // The workspace open here, held so no other corvo opens it meanwhile.
    claim: Option<Claim>,
    _subs: Vec<Subscription>,
}

impl Frame {
    pub fn new(spaces: Workspaces, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let spaces = cx.new(|_| spaces);
        let facts = cx.new(|_| Facts::new());
        let home = cx.new(|cx| Home::new(spaces.clone(), facts.clone(), window, cx));
        let subs = vec![cx.subscribe_in(&home, window, Self::on_home)];
        let claims = Claims::config()
            .unwrap_or_else(|_| Claims::new(std::env::temp_dir().join("corvo-locks")));
        Self {
            spaces,
            facts,
            stage: Stage::Home(home),
            claims,
            claim: None,
            _subs: subs,
        }
    }

    fn on_home(
        &mut self,
        _: &Entity<Home>,
        event: &home::Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            home::Event::Enter(id) => self.enter(*id, window, cx),
        }
    }

    fn on_shell(
        &mut self,
        _: &Entity<Shell>,
        event: &shell::Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            shell::Event::Switch(id) => self.switch(*id, window, cx),
            shell::Event::Workspaces => self.back(window, cx),
        }
    }

    fn enter(&mut self, id: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(claim) = self.claim(id, window, cx) {
            self.open(id, claim, window, cx);
        }
    }

    // The workspace held for this corvo, or a notice that another corvo has it open.
    fn claim(&self, id: Uuid, window: &mut Window, cx: &mut Context<Self>) -> Option<Claim> {
        match self.claims.claim(id) {
            Ok(Some(claim)) => Some(claim),
            Ok(None) => {
                let name = self
                    .spaces
                    .read(cx)
                    .get(id)
                    .map(|space| space.name().to_owned())
                    .unwrap_or_default();
                notice::warn(home::elsewhere(&name), window, cx);
                None
            }
            Err(err) => {
                notice::error(format!("workspace lock: {err}"), window, cx);
                None
            }
        }
    }

    fn open(&mut self, id: Uuid, claim: Claim, window: &mut Window, cx: &mut Context<Self>) {
        let spaces = self.spaces.clone();
        let bench = Workbench::new(Box::new(LocalFs), Box::new(TreeSitter));
        let shell = cx.new(|cx| Shell::new(spaces, id, bench, window, cx));
        self._subs = vec![cx.subscribe_in(&shell, window, Self::on_shell)];
        self.stage = Stage::Shell { id, shell };
        self.claim = Some(claim);
        cx.notify();
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave(Self::home, window, cx);
    }

    // Leaves the workspace for another one, which opens as the list opens it. One another corvo
    // has open is not left for: this one stays.
    fn switch(&mut self, id: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(&self.stage, Stage::Shell { id: now, .. } if *now == id) {
            return;
        }
        let Some(claim) = self.claim(id, window, cx) else {
            return;
        };
        // Let go if leaving is refused or called off.
        let claim = Rc::new(Cell::new(Some(claim)));
        let then = move |frame: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            let Some(claim) = claim.take() else {
                return;
            };
            if let Err(err) = frame.spaces.update(cx, |spaces, _| spaces.pick(id)) {
                notice::error(err.to_string(), window, cx);
            }
            frame.open(id, claim, window, cx);
        };
        self.leave(then, window, cx);
    }

    // The list of workspaces, read again for what other corvos changed in it while this one was
    // in a workspace.
    fn home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.claim = None;
        if let Err(err) = self.spaces.update(cx, |spaces, _| spaces.refresh()) {
            notice::error(err.to_string(), window, cx);
        }
        let home = cx.new(|cx| Home::new(self.spaces.clone(), self.facts.clone(), window, cx));
        self._subs = vec![cx.subscribe_in(&home, window, Self::on_home)];
        self.stage = Stage::Home(home);
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave(|_, _, cx| cx.quit(), window, cx);
    }

    // Leaves the workspace, then does what comes next: refused while a tab has unsaved changes,
    // asked first while a terminal runs something, which leaving stops.
    fn leave(
        &mut self,
        then: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + Clone + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Stage::Shell { shell, .. } = &self.stage else {
            then(self, window, cx);
            return;
        };
        let dirty = shell
            .read(cx)
            .bench()
            .read(cx)
            .tabs()
            .docs()
            .iter()
            .filter(|doc| doc.is_dirty())
            .map(Doc::name)
            .collect::<Vec<_>>();
        if !dirty.is_empty() {
            notice::warn(format!("Unsaved changes: {}", dirty.join(", ")), window, cx);
            return;
        }
        let running = shell.read(cx).running(cx);
        if running.is_empty() {
            then(self, window, cx);
            return;
        }
        let what: SharedString = running
            .iter()
            .map(|(terminal, program)| format!("{program} runs in {terminal}"))
            .collect::<Vec<_>>()
            .join(", ")
            .into();
        let view = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (view, then) = (view.clone(), then.clone());
            alert
                .title("Stop what runs in the terminals?")
                .description(format!("{what}. Leaving the workspace stops it."))
                .confirm()
                .ok_text("Stop and leave")
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, window, cx| {
                    view.update(cx, |frame, cx| then(frame, window, cx)).ok();
                    true
                })
        });
    }

    // The workspace's name, on the left of the bar on top, a click listing the workspaces to
    // switch to; none on the list of workspaces.
    fn workspace(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Stage::Shell { id: current, .. } = &self.stage else {
            return None;
        };
        let current = *current;
        let spaces: Vec<(Uuid, String, usize)> = self
            .spaces
            .read(cx)
            .items()
            .iter()
            .map(|space| (space.id(), space.name().to_owned(), space.projects().len()))
            .collect();
        let name = spaces
            .iter()
            .find(|(id, ..)| *id == current)
            .map(|(_, name, _)| name.clone())
            .unwrap_or_default();
        let view = cx.entity().downgrade();
        Some(
            Trigger::new("workspace")
                .ghost()
                .small()
                .label(name)
                .dropdown_caret(true)
                .tooltip("Switch workspace")
                .dropdown_menu(move |menu: PopupMenu, _, _| {
                    let mut menu = menu.label("Workspaces");
                    for (id, name, projects) in &spaces {
                        let held = match projects {
                            0 => "no projects".to_owned(),
                            1 => "1 project".to_owned(),
                            n => format!("{n} projects"),
                        };
                        let (view, id) = (view.clone(), *id);
                        menu = menu.item(
                            PopupMenuItem::new(format!("{name}   {held}"))
                                .icon(Glyph::Folders)
                                .checked(id == current)
                                .on_click(move |_, window, cx| {
                                    view.update(cx, |frame, cx| frame.switch(id, window, cx))
                                        .ok();
                                }),
                        );
                    }
                    let back = view.clone();
                    menu.separator().item(
                        PopupMenuItem::new("All workspaces")
                            .icon(Glyph::LayoutGrid)
                            .on_click(move |_, window, cx| {
                                back.update(cx, |frame, cx| frame.back(window, cx)).ok();
                            }),
                    )
                })
                .into_any_element(),
        )
    }

    // Where the dev is, on the left of the bar on top: the workspace, then the project in front,
    // after a slash, as a path goes on.
    fn crumbs(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let workspace = self.workspace(cx)?;
        let muted = cx.theme().muted_foreground;
        Some(
            h_flex()
                .min_w_0()
                .gap_1()
                .child(workspace)
                .children(self.front(cx).map(|front| {
                    h_flex()
                        .gap_1()
                        .child(div().text_color(muted).child("/"))
                        .child(front)
                }))
                .into_any_element(),
        )
    }

    // The middle of the bar on top: the window in front in a workspace, the app's name on the
    // list of workspaces.
    fn title(&self, cx: &App) -> AnyElement {
        let Stage::Shell { shell, .. } = &self.stage else {
            return SharedString::from("corvo").into_any_element();
        };
        let front = shell.read(cx).in_front(cx);
        let muted = cx.theme().muted_foreground;
        h_flex()
            .gap_1p5()
            .child(
                Icon::new(shell::glyph(front))
                    .size(px(14.))
                    .text_color(muted),
            )
            .child(front.name())
            .into_any_element()
    }

    // The project in front, beside the workspace's name while in a workspace.
    fn front(&self, cx: &App) -> Option<AnyElement> {
        let Stage::Shell { shell, .. } = &self.stage else {
            return None;
        };
        shell.read(cx).picker(shell.downgrade(), cx)
    }
}

impl Render for Frame {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        let body = match &self.stage {
            Stage::Home(home) => home.clone().into_any_element(),
            Stage::Shell { shell, .. } => shell.clone().into_any_element(),
        };

        v_flex()
            .size_full()
            .child(
                TitleBar::new()
                    .on_close(move |window, cx| {
                        view.update(cx, |frame, cx| frame.close(window, cx)).ok();
                    })
                    .children(self.crumbs(cx))
                    .title(self.title(cx)),
            )
            .child(div().flex_1().min_h_0().child(body))
    }
}
