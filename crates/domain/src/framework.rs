use std::collections::HashSet;
use std::path::Path;

use crate::manifest::{Manifest, Package, manifests};
use crate::port::Fs;

// The frameworks a project is built on, told by what the manifests at its root depend on.

// Each framework by the names it is depended on as, those that shape a project most first: a
// Laravel app with Vue in it is a Laravel app, a Next.js one is not called React.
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

// The frameworks of a project, the one that shapes it most first; none for a project whose
// manifests name none.
pub fn frameworks(fs: &dyn Fs, root: &Path) -> Vec<&'static str> {
    built_on(&manifests(fs, root))
}

// The frameworks these manifests name, the one that shapes the project most first.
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
