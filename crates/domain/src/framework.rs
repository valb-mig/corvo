use std::collections::HashSet;
use std::path::Path;

use crate::manifest::{Manifest, Package, manifests};
use crate::port::Fs;

const FRAMEWORKS: &[(&str, &[&str])] = &[
    ("Laravel", &["laravel/framework"]),
    ("Lumen", &["laravel/lumen-framework"]),
    ("Symfony", &["symfony/framework-bundle"]),
    ("CodeIgniter", &["codeigniter4/framework"]),
    ("CakePHP", &["cakephp/cakephp"]),
    ("Yii", &["yiisoft/yii2"]),
    ("Slim", &["slim/slim"]),
    ("Next.js", &["next"]),
    ("Nuxt", &["nuxt"]),
    ("SvelteKit", &["@sveltejs/kit"]),
    ("Remix", &["@remix-run/react"]),
    ("Astro", &["astro"]),
    ("Gatsby", &["gatsby"]),
    ("Angular", &["@angular/core"]),
    ("NestJS", &["@nestjs/core"]),
    ("AdonisJS", &["@adonisjs/core"]),
    ("Expo", &["expo"]),
    ("React Native", &["react-native"]),
    ("Electron", &["electron"]),
    ("Tauri", &["@tauri-apps/api", "@tauri-apps/cli", "tauri"]),
    ("Django", &["django"]),
    ("FastAPI", &["fastapi"]),
    ("Flask", &["flask"]),
    ("Rails", &["rails"]),
    ("Sinatra", &["sinatra"]),
    ("Phoenix", &["phoenix"]),
    ("Flutter", &["flutter"]),
    ("Gin", &["github.com/gin-gonic/gin"]),
    ("Echo", &["github.com/labstack/echo"]),
    ("Fiber", &["github.com/gofiber/fiber"]),
    ("Leptos", &["leptos"]),
    ("Dioxus", &["dioxus"]),
    ("Bevy", &["bevy"]),
    ("GPUI", &["gpui", "gpui-kit"]),
    ("Axum", &["axum"]),
    ("Actix", &["actix-web"]),
    ("Rocket", &["rocket"]),
    ("Express", &["express"]),
    ("Fastify", &["fastify"]),
    ("Hono", &["hono"]),
    ("Koa", &["koa"]),
    ("Vue", &["vue"]),
    ("React", &["react"]),
    ("Svelte", &["svelte"]),
    ("Solid", &["solid-js"]),
    ("Preact", &["preact"]),
    ("Qwik", &["@builder.io/qwik"]),
    ("Vite", &["vite"]),
];

pub fn frameworks(fs: &dyn Fs, root: &Path) -> Vec<&'static str> {
    built_on(&manifests(fs, root))
}

pub fn built_on(manifests: &[Manifest]) -> Vec<&'static str> {
    let names: HashSet<&str> = manifests
        .iter()
        .flat_map(Manifest::packages)
        .map(Package::name)
        .collect();
    FRAMEWORKS
        .iter()
        .filter(|(_, known)| known.iter().any(|name| names.contains(name)))
        .map(|&(framework, _)| framework)
        .collect()
}
