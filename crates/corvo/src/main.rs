mod agents;
mod assist;
mod attach;
mod debug;
mod fonts;
mod frame;
mod home;
mod login;
mod palette;
mod pane;
mod repos;
mod settings;
mod shell;

use corvo_domain::Workspaces;
use corvo_domain::keymap::Keymap;
use corvo_fs::{JsonSettings, JsonStore};
use gpui_kit::{
    AppContext as _, Bounds, TitlebarOptions, WindowBounds, WindowDecorations, WindowOptions, px,
    size,
};

use frame::Frame;

fn main() -> anyhow::Result<()> {
    login::adopt();
    fonts::set();
    display()?;
    let spaces = Workspaces::load(Box::new(JsonStore::config()?))?;
    let settings = JsonSettings::config()?;

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            settings::init(Box::new(settings), cx);
            corvo_ui::editor::init();
            corvo_ui::keys::bind(&Keymap::default(), cx);
            pane::terminals::init(cx);
            let title = if debug::on() {
                corvo_ui::debug::mark(cx);
                "corvo [debug]"
            } else {
                "corvo"
            };

            let options = WindowOptions {
                app_id: Some("corvo".into()),
                titlebar: Some(TitlebarOptions {
                    title: Some(title.into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                window_decorations: Some(WindowDecorations::Client),
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1280.), px(800.)),
                    cx,
                ))),
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| Frame::new(spaces, window, cx))
            })
            .expect("failed to open window");
        });

    Ok(())
}

fn display() -> anyhow::Result<()> {
    let found = ["WAYLAND_DISPLAY", "DISPLAY"]
        .iter()
        .any(|var| std::env::var_os(var).is_some_and(|value| !value.is_empty()));
    if cfg!(target_os = "linux") && !found {
        anyhow::bail!("no display: set WAYLAND_DISPLAY or DISPLAY");
    }
    Ok(())
}
