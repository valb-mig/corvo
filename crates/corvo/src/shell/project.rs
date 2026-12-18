use std::path::{Path, PathBuf};

use corvo_domain::{anatomy, languages, scripts};
use corvo_fs::LocalFs;
use corvo_ui::notice;
use gpui_kit::assets::IconName as Glyph;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::{Icon, Sizable as _, h_flex};
use gpui_kit::{
    AnyElement, App, Context, IntoElement, ParentElement as _, PathPromptOptions, Styled as _,
    WeakEntity, Window,
};

use crate::home::tilde;

use super::{Shell, name_of};

impl Shell {
    // Puts a project in front with the projects linked charted again on the home, as after one
    // is linked or unlinked.
    pub(super) fn show(
        &mut self,
        project: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.front(project, window, cx);
        self.chart(window, cx);
        self.read_scripts(cx);
    }

    // The project in front: the file tree, the status bar, the title bar and the repository of
    // the git window follow it.
    pub(super) fn front(
        &mut self,
        project: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = self
            .bench
            .update(cx, |bench, _| bench.show(project.as_deref()));
        if let (Err(err), Some(project)) = (shown, &project) {
            notice::error(format!("{}: {err}", project.display()), window, cx);
        }
        if let Some(project) = &project {
            self.git
                .update(cx, |git, cx| git.follow(project.clone(), cx));
        }
        self.rescope(cx);
        self.files.update(cx, |files, cx| files.refresh(cx));
        self.weigh(cx);
        cx.notify();
    }

    // A project picked, on the home or from the title bar, comes in front, unless it is there.
    pub(super) fn pick(&mut self, project: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if self.bench.read(cx).project() != Some(project.as_path()) {
            self.front(Some(project), window, cx);
        }
    }

    // A project picked from the title bar: in front, and in sight on the home.
    pub(crate) fn pick_from_bar(
        &mut self,
        project: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.home
            .update(cx, |home, cx| home.look_at(&project, window, cx));
        self.pick(project, window, cx);
    }

    // The project in front, beside the workspace's name in the title bar; a click lists the
    // projects linked, a pick brings one in front, and more folders are linked from there.

    pub fn picker(&self, view: WeakEntity<Self>, cx: &App) -> Option<AnyElement> {
        let front = self.bench.read(cx).project()?.to_path_buf();
        let projects = self.linked(cx);
        Some(
            Button::new("front-project")
                .ghost()
                .small()
                .child(
                    h_flex()
                        .gap_1p5()
                        .child(Icon::new(Glyph::Folder).xsmall())
                        .child(name_of(&front)),
                )
                .dropdown_caret(true)
                .tooltip("Project in front")
                .dropdown_menu(move |menu: PopupMenu, _, _| {
                    let mut menu = menu.label("Projects");
                    for project in &projects {
                        let (view, picked) = (view.clone(), project.clone());
                        let label = format!("{}   {}", name_of(project), tilde(project));
                        menu = menu.item(
                            PopupMenuItem::new(label)
                                .icon(Glyph::Folder)
                                .checked(*project == front)
                                .on_click(move |_, window, cx| {
                                    let picked = picked.clone();
                                    view.update(cx, |shell, cx| {
                                        shell.pick_from_bar(picked, window, cx)
                                    })
                                    .ok();
                                }),
                        );
                    }
                    let linker = view.clone();
                    menu.separator().item(
                        PopupMenuItem::new("Link folder…")
                            .icon(Glyph::FolderPlus)
                            .on_click(move |_, window, cx| {
                                linker.update(cx, |shell, cx| shell.browse(window, cx)).ok();
                            }),
                    )
                })
                .into_any_element(),
        )
    }

    // Reads the scripts of every project linked off the main thread, showing those read before
    // meanwhile; projects with none are left out.
    pub(super) fn read_scripts(&mut self, cx: &mut Context<Self>) {
        let linked = self.linked(cx);
        let task = cx.background_executor().spawn({
            let linked = linked.clone();
            async move {
                linked
                    .into_iter()
                    .map(|root| {
                        let found = scripts(&LocalFs, &root);
                        (root, found)
                    })
                    .filter(|(_, found)| !found.is_empty())
                    .collect::<Vec<_>>()
            }
        });
        cx.spawn(async move |this, cx| {
            let found = task.await;
            this.update(cx, |this, cx| {
                // The projects linked may have changed while they were read.
                if this.linked(cx) == linked {
                    this.scripts
                        .update(cx, |scripts, cx| scripts.set(found, cx));
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn weigh(&mut self, cx: &mut Context<Self>) {
        self.restack(cx);
        let Some(root) = self.bench.read(cx).project().map(Path::to_path_buf) else {
            return;
        };
        let task = cx.background_executor().spawn({
            let root = root.clone();
            async move {
                let corvo = crate::debug::is_corvo(&root);
                (languages(&LocalFs, &root), anatomy(&LocalFs, &root), corvo)
            }
        });
        cx.spawn(async move |this, cx| {
            let (shares, anatomy, corvo) = task.await;
            this.update(cx, |this, cx| {
                if corvo {
                    this.corvos.insert(root.clone());
                }
                this.tongues.insert(root.clone(), shares);
                this.anatomies.insert(root, anatomy);
                this.restack(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn restack(&mut self, cx: &mut Context<Self>) {
        let front = self.bench.read(cx).project().map(Path::to_path_buf);
        let shares = front
            .as_deref()
            .and_then(|root| self.tongues.get(root))
            .cloned()
            .unwrap_or_default();
        let anatomy = front
            .as_deref()
            .and_then(|root| self.anatomies.get(root))
            .cloned()
            .unwrap_or_default();
        self.stack
            .update(cx, |stack, cx| stack.set(shares, anatomy, cx));
    }

    pub(super) fn chart(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let linked = self.linked(cx);
        self.home
            .update(cx, |home, cx| home.chart(&linked, window, cx));
    }

    pub(super) fn rescope(&mut self, cx: &mut Context<Self>) {
        let linked = self.linked(cx);
        self.repos
            .update(cx, |repos, cx| repos.track(linked.clone(), cx));
        let active = self.bench.read(cx).project().map(Path::to_path_buf);
        self.hub.update(cx, |hub, _| hub.scope(linked, active));
    }

    // Looks again for the servers missing, off the main thread: those there now leave the list,
    // and the files open in their languages are handed to them.
    pub(super) fn recheck(&mut self, cx: &mut Context<Self>) {
        let programs = self.missing.read(cx).programs();
        if programs.is_empty() {
            return;
        }
        let task = cx.background_executor().spawn(async move {
            programs
                .into_iter()
                .filter(|program| corvo_lsp::installed(program))
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let found = task.await;
            if found.is_empty() {
                return;
            }
            this.update(cx, |this, cx| {
                this.missing
                    .update(cx, |missing, cx| missing.found(&found, cx));
                if this.missing.read(cx).is_empty() {
                    this.lacking = false;
                }
                let langs = this.hub.update(cx, |hub, _| hub.found(&found));
                this.code.update(cx, |code, cx| code.reattach(&langs, cx));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    // Keeps how the home is now, to come back to it the same.
    pub(super) fn arrange(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let home = self.bench.read(cx).atlas().arrangement();
        let id = self.id;
        if let Err(err) = self.spaces.update(cx, |spaces, _| spaces.arrange(id, home)) {
            notice::error(err.to_string(), window, cx);
        }
    }

    // Asks for folders, any number of them, and links them to the workspace.
    pub(crate) fn browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: true,
            prompt: Some("Link".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = picked.await;
            this.update_in(cx, |this, window, cx| match result {
                Ok(Ok(Some(paths))) => this.link(paths, window, cx),
                Ok(Ok(None)) | Err(_) => {}
                Ok(Err(err)) => notice::error(err.to_string(), window, cx),
            })
            .ok();
        })
        .detach();
    }

    // Links the folders to the workspace, the first one linked coming in front.
    pub(super) fn link(
        &mut self,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = self.id;
        let mut linked = Vec::new();
        for path in paths {
            match self.spaces.update(cx, |spaces, _| spaces.link(id, &path)) {
                Ok(()) => linked.push(path),
                Err(err) => notice::error(format!("{}: {err}", path.display()), window, cx),
            }
        }
        if let Some(first) = linked.into_iter().next() {
            self.show(Some(first), window, cx);
        }
    }

    pub(super) fn unlink(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.id;
        if let Err(err) = self.spaces.update(cx, |spaces, _| spaces.unlink(id, path)) {
            notice::error(err.to_string(), window, cx);
            return;
        }
        self.bench.update(cx, |bench, _| bench.forget(path));
        let next = match self.bench.read(cx).project() {
            Some(project) => Some(project.to_path_buf()),
            None => self.linked(cx).into_iter().next(),
        };
        self.show(next, window, cx);
    }
}
