use std::path::{Path, PathBuf};

use corvo_fs::profile;
use corvo_terminal::{Launch, Size};

pub const FLAG: &str = "CORVO_DEBUG";

pub const HIDDEN: [&str; 2] = [FLAG, profile::VAR];

const JOBS: &str = "4";

pub fn on() -> bool {
    std::env::var_os(FLAG).is_some_and(|value| !value.is_empty())
}

pub fn is_corvo(root: &Path) -> bool {
    std::fs::read_to_string(root.join("crates/corvo/Cargo.toml"))
        .is_ok_and(|text| text.lines().any(|line| line.trim() == r#"name = "corvo""#))
}

pub fn build(root: &Path, size: Size) -> Launch {
    Launch::program(root, "cargo", &["build", "-j", JOBS, "-p", "corvo"], size)
        .with("CARGO_TARGET_DIR", target(root).to_string_lossy())
}

pub fn run(root: &Path, profile: &Path, size: Size) -> Launch {
    let program = target(root).join("debug/corvo");
    Launch::program(root, &program.to_string_lossy(), &[], size)
        .without(crate::fonts::own())
        .with(FLAG, "1")
        .with(profile::VAR, profile.to_string_lossy())
        .with("RUST_BACKTRACE", "1")
}

fn target(root: &Path) -> PathBuf {
    root.join("target")
}
