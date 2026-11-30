use std::fs;
use std::path::PathBuf;

use corvo_domain::port::SettingStore;
use corvo_domain::{CodeSize, Settings};
use corvo_fs::JsonSettings;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("corvo-settings-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn keeps_the_size_of_the_code() {
    let dir = scratch("round");
    let store = JsonSettings::new(dir.join("settings.json"));
    let settings = Settings {
        code_size: CodeSize::new(17.),
    };
    store.save(&settings).unwrap();
    assert_eq!(store.load().unwrap(), settings);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn nothing_kept_loads_as_the_defaults() {
    let dir = scratch("empty");
    let store = JsonSettings::new(dir.join("settings.json"));
    assert_eq!(store.load().unwrap(), Settings::default());
}

#[test]
fn a_file_without_a_setting_loads_its_default() {
    let dir = scratch("lacking");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("settings.json"), "{}").unwrap();
    let store = JsonSettings::new(dir.join("settings.json"));
    assert_eq!(store.load().unwrap(), Settings::default());
    let _ = fs::remove_dir_all(dir);
}

// A size written by hand past the bounds loads within them.
#[test]
fn a_size_out_of_bounds_loads_within_them() {
    let dir = scratch("bounds");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("settings.json"), r#"{ "code_size": 90 }"#).unwrap();
    let store = JsonSettings::new(dir.join("settings.json"));
    assert_eq!(store.load().unwrap().code_size.px(), CodeSize::BIGGEST);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_broken_file_is_an_error() {
    let dir = scratch("broken");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("settings.json"), "{ code_size").unwrap();
    let store = JsonSettings::new(dir.join("settings.json"));
    assert!(store.load().is_err());
    let _ = fs::remove_dir_all(dir);
}
