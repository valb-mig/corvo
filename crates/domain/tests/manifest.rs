use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use corvo_domain::port::Fs;
use corvo_domain::{Manifest, Node, manifests};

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

fn found(files: &[(&str, &str)]) -> Vec<Manifest> {
    let disk = Disk(
        files
            .iter()
            .map(|(path, text)| (Path::new("/p").join(path), (*text).to_owned()))
            .collect(),
    );
    manifests(&disk, Path::new("/p"))
}

// Each package as `name version`, `dev` after those needed only to work on the project.
fn packages(manifest: &Manifest) -> Vec<String> {
    manifest
        .packages()
        .iter()
        .map(|package| {
            let mut line = package.name().to_owned();
            if let Some(version) = package.version() {
                line = format!("{line} {version}");
            }
            if package.is_dev() {
                line.push_str(" dev");
            }
            line
        })
        .collect()
}

fn only(files: &[(&str, &str)]) -> Vec<String> {
    let found = found(files);
    assert_eq!(found.len(), 1, "{found:?}");
    packages(&found[0])
}

#[test]
fn manifests_come_in_order_and_those_naming_nothing_are_left_out() {
    let found = found(&[
        ("package.json", r#"{"scripts": {"dev": "vite"}}"#),
        ("Cargo.toml", "[dependencies]\nserde = \"1\"\n"),
        (
            "composer.json",
            r#"{"require": {"laravel/framework": "^11.0"}}"#,
        ),
    ]);
    let files: Vec<&str> = found.iter().map(Manifest::file).collect();
    assert_eq!(files, ["composer.json", "Cargo.toml"]);
}

#[test]
fn composer_leaves_out_what_it_asks_of_the_platform() {
    let composer = r#"{
        "require": {"php": "^8.3", "ext-json": "*", "laravel/framework": "^13.17"},
        "require-dev": {"pestphp/pest": "^4.7"}
    }"#;
    assert_eq!(
        only(&[("composer.json", composer)]),
        ["laravel/framework ^13.17", "pestphp/pest ^4.7 dev"]
    );
}

#[test]
fn package_json_tells_dev_dependencies_apart() {
    let package = r#"{
        "dependencies": {"fastify": "^5.10.0", "@app/ui": "workspace:*"},
        "devDependencies": {"tsx": "^4"}
    }"#;
    assert_eq!(
        only(&[("package.json", package)]),
        ["fastify ^5.10.0", "tsx ^4 dev"]
    );
}

#[test]
fn cargo_reads_versions_inline_and_in_tables_of_their_own() {
    let cargo = "\
[workspace.dependencies]
corvo-ui = { path = \"crates/ui\" }
gpui_kit = { version = \"0.10\", default-features = false }
serde.workspace = true

[dev-dependencies]
pretty_assertions = \"1\"

[dependencies.regex]
version = \"1.10\"
features = [\"std\"]

[dependencies.corvo-fs]
path = \"crates/fs\"
";
    assert_eq!(
        only(&[("Cargo.toml", cargo)]),
        [
            "gpui-kit 0.10",
            "serde",
            "pretty-assertions 1 dev",
            "regex 1.10",
        ]
    );
}

#[test]
fn python_reads_requirements_pyproject_and_pipfile() {
    let requirements =
        "# web\nDjango>=5.0\n-r base.txt\npsycopg[binary]==3.1; python_version > \"3.8\"\n";
    assert_eq!(
        only(&[("requirements.txt", requirements)]),
        ["django >=5.0", "psycopg ==3.1"]
    );
    let pyproject = "\
[project]
name = \"api\"
dependencies = [
    \"fastapi[standard]>=0.110\",
    \"uvicorn\",
]

[project.optional-dependencies]
test = [\"pytest>=8\"]

[tool.poetry.group.dev.dependencies]
ruff = \"^0.4\"
";
    assert_eq!(
        only(&[("pyproject.toml", pyproject)]),
        [
            "fastapi >=0.110",
            "uvicorn",
            "pytest >=8 dev",
            "ruff ^0.4 dev"
        ]
    );
    let pipfile = "[packages]\nflask = \"*\"\n\n[dev-packages]\nblack = {version = \"24.1\"}\n";
    assert_eq!(only(&[("Pipfile", pipfile)]), ["flask", "black 24.1 dev"]);
}

#[test]
fn gemfile_groups_are_dev() {
    let gemfile = "\
source \"https://rubygems.org\"
gem \"rails\", \"~> 7.1\"

group :development, :test do
  gem \"rspec-rails\"
end
";
    assert_eq!(
        only(&[("Gemfile", gemfile)]),
        ["rails ~> 7.1", "rspec-rails dev"]
    );
}

#[test]
fn go_mod_leaves_out_what_it_needs_only_for_what_it_requires() {
    let gomod = "\
module example.com/api

require github.com/labstack/echo/v4 v4.11.4

require (
\tgithub.com/gin-gonic/gin v1.9.1
\tgolang.org/x/net v0.20.0 // indirect
)

replace example.com/lib => ../lib
";
    assert_eq!(
        only(&[("go.mod", gomod)]),
        [
            "github.com/labstack/echo v4.11.4",
            "github.com/gin-gonic/gin v1.9.1"
        ]
    );
}

#[test]
fn pubspec_and_mix_tell_dev_packages_apart() {
    let pubspec = "\
name: app
environment:
  sdk: \">=3.0.0 <4.0.0\"
dependencies:
  flutter:
    sdk: flutter
  http: ^1.2.0
dev_dependencies:
  flutter_lints: ^3.0.0
";
    assert_eq!(
        only(&[("pubspec.yaml", pubspec)]),
        ["flutter", "http ^1.2.0", "flutter_lints ^3.0.0 dev"]
    );
    let mix = "\
defp deps do
  [
    {:phoenix, \"~> 1.7\"},
    {:credo, \"~> 1.7\", only: [:dev, :test], runtime: false}
  ]
end
";
    assert_eq!(
        only(&[("mix.exs", mix)]),
        ["phoenix ~> 1.7", "credo ~> 1.7 dev"]
    );
}
