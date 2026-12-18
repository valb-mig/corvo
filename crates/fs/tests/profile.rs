use std::fs;
use std::path::PathBuf;

use corvo_fs::profile;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("corvo-profile-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn the_workspaces_and_settings_are_copied_and_the_chats_left() {
    let (from, to) = (scratch("copy-from"), scratch("copy-to"));
    fs::create_dir_all(from.join("chats")).unwrap();
    fs::write(from.join("workspaces.json"), "spaces").unwrap();
    fs::write(from.join("settings.json"), "settings").unwrap();
    fs::write(from.join("chats/1.json"), "chat").unwrap();

    profile::seed(&from, &to).unwrap();

    assert_eq!(
        fs::read_to_string(to.join("workspaces.json")).unwrap(),
        "spaces"
    );
    assert_eq!(
        fs::read_to_string(to.join("settings.json")).unwrap(),
        "settings"
    );
    assert!(!to.join("chats").exists());
    let _ = fs::remove_dir_all(from);
    let _ = fs::remove_dir_all(to);
}

#[test]
fn what_the_copy_already_has_is_kept() {
    let (from, to) = (scratch("keep-from"), scratch("keep-to"));
    fs::create_dir_all(&from).unwrap();
    fs::create_dir_all(&to).unwrap();
    fs::write(from.join("workspaces.json"), "real").unwrap();
    fs::write(to.join("workspaces.json"), "debug").unwrap();

    profile::seed(&from, &to).unwrap();

    assert_eq!(
        fs::read_to_string(to.join("workspaces.json")).unwrap(),
        "debug"
    );
    let _ = fs::remove_dir_all(from);
    let _ = fs::remove_dir_all(to);
}

#[test]
fn nothing_to_copy_leaves_an_empty_profile() {
    let (from, to) = (scratch("none-from"), scratch("none-to"));

    profile::seed(&from, &to).unwrap();

    assert!(to.is_dir());
    assert_eq!(fs::read_dir(&to).unwrap().count(), 0);
    let _ = fs::remove_dir_all(to);
}
