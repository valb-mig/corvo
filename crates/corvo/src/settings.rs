use std::cell::RefCell;
use std::rc::Rc;

use corvo_domain::port::SettingStore;
use corvo_domain::{CodeSize, Settings};
use corvo_ui::keys::{GrowCode, ShrinkCode};
use corvo_ui::{notice, theme};
use gpui_kit::App;

struct Kept {
    store: Box<dyn SettingStore>,
    settings: RefCell<Settings>,
}

pub fn init(store: Box<dyn SettingStore>, cx: &mut App) {
    let settings = store.load().unwrap_or_default();
    theme::apply(settings.code_size, cx);
    let kept = Rc::new(Kept {
        store,
        settings: RefCell::new(settings),
    });
    let grow = kept.clone();
    cx.on_action(move |_: &GrowCode, cx| grow.resize(CodeSize::bigger, cx));
    cx.on_action(move |_: &ShrinkCode, cx| kept.resize(CodeSize::smaller, cx));
}

impl Kept {
    fn resize(&self, step: fn(CodeSize) -> CodeSize, cx: &mut App) {
        let settings = {
            let mut settings = self.settings.borrow_mut();
            let size = step(settings.code_size);
            if size == settings.code_size {
                return;
            }
            settings.code_size = size;
            *settings
        };
        theme::set_code_size(settings.code_size, cx);
        if let Err(err) = self.store.save(&settings)
            && let Some(window) = cx.active_window()
        {
            window
                .update(cx, |_, window, cx| {
                    notice::error(format!("settings: {err}"), window, cx)
                })
                .ok();
        }
    }
}
