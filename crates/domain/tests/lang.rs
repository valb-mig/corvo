use std::path::Path;

use corvo_domain::Lang;

#[test]
fn detects_by_extension() {
    assert_eq!(Lang::of(Path::new("src/main.rs")), Lang::Rust);
    assert_eq!(Lang::of(Path::new("Cargo.toml")), Lang::Toml);
    assert_eq!(Lang::of(Path::new("app.TSX")), Lang::Tsx);
    assert_eq!(Lang::of(Path::new("README.md")), Lang::Markdown);
    assert_eq!(Lang::of(Path::new("index.php")), Lang::Php);
    assert_eq!(Lang::of(Path::new("Main.java")), Lang::Java);
    assert_eq!(Lang::of(Path::new("build.gradle.kts")), Lang::Kotlin);
}

#[test]
fn detects_a_justfile_by_its_name() {
    assert_eq!(Lang::of(Path::new("justfile")), Lang::Just);
    assert_eq!(Lang::of(Path::new("app/Justfile")), Lang::Just);
    assert_eq!(Lang::of(Path::new(".justfile")), Lang::Just);
    assert_eq!(Lang::of(Path::new("tasks/release.just")), Lang::Just);
}

#[test]
fn falls_back_to_plain() {
    assert_eq!(Lang::of(Path::new("LICENSE")), Lang::Plain);
    assert_eq!(Lang::of(Path::new("photo.png")), Lang::Plain);
    assert_eq!(Lang::of(Path::new("justfile.bak")), Lang::Plain);
}
