use gpui_kit::assets::IconName as Glyph;
use gpui_kit::component::{ActiveTheme as _, Icon};
use gpui_kit::{App, IntoElement, Pixels, RenderOnce, SharedString, Styled as _, Window, px};

use crate::language_icon::tint;

// The logos of frameworks, from Simple Icons (CC0; see assets/frameworks/NOTICE.md), drawn in
// their brand color. A framework with no logo here gets the blocks, its name said beside it.

macro_rules! logo {
    ($dir:literal, $file:literal) => {
        include_str!(concat!("../assets/", $dir, "/", $file, ".svg"))
    };
}

const LOGOS: &[(&str, &str, u32)] = &[
    ("Laravel", logo!("frameworks", "laravel"), 0xFF2D20),
    ("Lumen", logo!("frameworks", "lumen"), 0xE74430),
    ("Symfony", logo!("frameworks", "symfony"), 0x000000),
    ("CodeIgniter", logo!("frameworks", "codeigniter"), 0xEF4223),
    ("CakePHP", logo!("frameworks", "cakephp"), 0xD33C43),
    ("Yii", logo!("frameworks", "yii"), 0x40B3D8),
    ("Next.js", logo!("frameworks", "nextdotjs"), 0x000000),
    ("Nuxt", logo!("frameworks", "nuxt"), 0x00DC82),
    ("SvelteKit", logo!("languages", "svelte"), 0xFF3E00),
    ("Remix", logo!("frameworks", "remix"), 0x000000),
    ("Astro", logo!("languages", "astro"), 0xBC52EE),
    ("Gatsby", logo!("frameworks", "gatsby"), 0x663399),
    ("Angular", logo!("frameworks", "angular"), 0x0F0F11),
    ("NestJS", logo!("frameworks", "nestjs"), 0xE0234E),
    ("AdonisJS", logo!("frameworks", "adonisjs"), 0x5A45FF),
    ("Expo", logo!("frameworks", "expo"), 0x1C2024),
    ("React Native", logo!("frameworks", "react"), 0x61DAFB),
    ("Electron", logo!("frameworks", "electron"), 0x47848F),
    ("Tauri", logo!("frameworks", "tauri"), 0x24C8D8),
    ("Django", logo!("frameworks", "django"), 0x092E20),
    ("FastAPI", logo!("frameworks", "fastapi"), 0x009688),
    ("Flask", logo!("frameworks", "flask"), 0x3BABC3),
    ("Rails", logo!("frameworks", "rubyonrails"), 0xD30001),
    ("Phoenix", logo!("frameworks", "phoenixframework"), 0xFD4F00),
    ("Flutter", logo!("frameworks", "flutter"), 0x02569B),
    ("Gin", logo!("frameworks", "gin"), 0x008ECF),
    ("Leptos", logo!("frameworks", "leptos"), 0xEF3939),
    ("Bevy", logo!("frameworks", "bevy"), 0x232326),
    ("Actix", logo!("frameworks", "actix"), 0x000000),
    ("Rocket", logo!("frameworks", "rocket"), 0xD33847),
    ("Express", logo!("frameworks", "express"), 0x0A0A0A),
    ("Fastify", logo!("frameworks", "fastify"), 0x000000),
    ("Hono", logo!("frameworks", "hono"), 0xE36002),
    ("Koa", logo!("frameworks", "koa"), 0x33333D),
    ("Vue", logo!("languages", "vuedotjs"), 0x4FC08D),
    ("React", logo!("frameworks", "react"), 0x61DAFB),
    ("Svelte", logo!("languages", "svelte"), 0xFF3E00),
    ("Solid", logo!("frameworks", "solid"), 0x2C4F7C),
    ("Preact", logo!("frameworks", "preact"), 0x673AB8),
    ("Qwik", logo!("frameworks", "qwik"), 0xAC7EF4),
    ("Vite", logo!("frameworks", "vite"), 0x9135FF),
];

// The logo and brand color of a framework, by the name corvo gives it.
pub fn logo(name: &str) -> Option<(&'static str, u32)> {
    LOGOS
        .iter()
        .find(|(known, _, _)| *known == name)
        .map(|&(_, svg, hex)| (svg, hex))
}

#[derive(IntoElement)]
pub struct FrameworkIcon {
    name: SharedString,
    size: Pixels,
}

impl FrameworkIcon {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            size: px(16.),
        }
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }
}

impl RenderOnce for FrameworkIcon {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let icon = match logo(&self.name) {
            Some((svg, hex)) => Icon::empty().data(svg.as_bytes()).text_color(tint(hex)),
            None => Icon::new(Glyph::Blocks).text_color(cx.theme().muted_foreground),
        };
        icon.size(self.size).flex_shrink_0()
    }
}
