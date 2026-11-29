use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use corvo_domain::frameworks;
use corvo_domain::{Node, port::Fs};

struct Disk(HashMap<PathBuf, String>);

impl Fs for Disk {
    fn list(&self, _: &Path) -> io::Result<Vec<Node>> {
        Ok(Vec::new())
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.0
            .get(path)
            .map(|text| text.clone().into_bytes())
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }

    fn write(&self, _: &Path, _: &str) -> io::Result<()> {
        Ok(())
    }
}

fn found(files: &[(&str, &str)]) -> Vec<&'static str> {
    let disk = Disk(
        files
            .iter()
            .map(|(path, text)| (Path::new("/p").join(path), (*text).to_owned()))
            .collect(),
    );
    frameworks(&disk, Path::new("/p"))
}

#[test]
fn a_project_with_no_manifest_has_no_framework() {
    assert!(found(&[("README.md", "# p")]).is_empty());
}

#[test]
fn the_framework_that_shapes_the_project_comes_before_what_it_carries() {
    let composer = r#"{"require": {"php": "^8.2", "laravel/framework": "^11.0"}}"#;
    let package = r#"{"devDependencies": {"vite": "^5", "vue": "^3"}}"#;
    assert_eq!(
        found(&[("composer.json", composer), ("package.json", package)]),
        ["Laravel", "Vue", "Vite"]
    );
    let next = r#"{"dependencies": {"next": "14", "react": "18", "react-dom": "18"}}"#;
    assert_eq!(found(&[("package.json", next)]), ["Next.js", "React"]);
}

#[test]
fn a_desktop_app_is_its_shell_before_its_ui() {
    let package = r#"{"dependencies": {"react": "19", "@tauri-apps/api": "2"}}"#;
    assert_eq!(found(&[("package.json", package)]), ["Tauri", "React"]);
}

#[test]
fn a_broken_manifest_names_nothing() {
    assert!(found(&[("package.json", r#"{"dependencies": {"next""#)]).is_empty());
}

#[test]
fn crates_come_from_every_table_of_dependencies() {
    let cargo = "\
[workspace]
members = [\"crates/*\"]

[workspace.dependencies]
gpui_kit = { version = \"0.10\" }
serde = \"1\"
";
    assert_eq!(found(&[("Cargo.toml", cargo)]), ["GPUI"]);
    let cargo = "\
[package]
name = \"api\"

[dependencies.axum]
version = \"0.7\"
";
    assert_eq!(found(&[("Cargo.toml", cargo)]), ["Axum"]);
    // A key outside the dependencies names nothing.
    let cargo = "[package]\nname = \"leptos\"\n";
    assert!(found(&[("Cargo.toml", cargo)]).is_empty());
}

#[test]
fn python_packages_count_in_any_case_and_any_file() {
    assert_eq!(
        found(&[("requirements.txt", "# web\nDjango>=5.0\npsycopg[binary]\n")]),
        ["Django"]
    );
    let pyproject = "\
[project]
dependencies = [
    \"fastapi[standard]>=0.110\",
    \"uvicorn\",
]
";
    assert_eq!(found(&[("pyproject.toml", pyproject)]), ["FastAPI"]);
}

#[test]
fn other_manifests_name_their_framework() {
    assert_eq!(
        found(&[(
            "Gemfile",
            "source \"https://rubygems.org\"\ngem \"rails\", \"~> 7.1\"\n"
        )]),
        ["Rails"]
    );
    let gomod = "\
module example.com/api

go 1.22

require (
\tgithub.com/labstack/echo/v4 v4.11.4
\tgithub.com/gin-gonic/gin v1.9.1
\tgithub.com/gofiber/fiber/v2 v2.52.0 // indirect
)
";
    assert_eq!(found(&[("go.mod", gomod)]), ["Gin", "Echo"]);
    let pubspec = "name: app\ndependencies:\n  flutter:\n    sdk: flutter\n";
    assert_eq!(found(&[("pubspec.yaml", pubspec)]), ["Flutter"]);
    let mix = "defp deps do\n  [{:phoenix, \"~> 1.7\"}, {:ecto, \"~> 3.0\"}]\nend\n";
    assert_eq!(found(&[("mix.exs", mix)]), ["Phoenix"]);
}
