use std::fs;
use std::path::{Path, PathBuf};

use corvo_domain::port::{Saved, Store};
use corvo_domain::{Arrangement, Group, Mark, Node, Uuid, Workspace};
use corvo_fs::JsonStore;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("corvo-store-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn missing_file_loads_empty() {
    let dir = scratch("missing");
    let store = JsonStore::new(dir.join("workspaces.json"));

    assert_eq!(store.load().unwrap(), Saved::default());
}

#[test]
fn saves_and_loads_back() {
    let dir = scratch("roundtrip");
    let store = JsonStore::new(dir.join("corvo/workspaces.json"));
    let items = vec![Workspace::new(
        Uuid::from_u128(1),
        "work",
        vec![PathBuf::from("/p")],
    )];

    store.save(&items, Some(Uuid::from_u128(1))).unwrap();

    assert_eq!(
        store.load().unwrap(),
        Saved {
            items,
            last: Some(Uuid::from_u128(1)),
        }
    );
    assert!(!Path::new(&dir.join("corvo/workspaces.json.tmp")).exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn corrupt_file_is_an_error() {
    let dir = scratch("corrupt");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("workspaces.json");
    fs::write(&path, "{ not json").unwrap();

    assert!(JsonStore::new(&path).load().is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn keeps_how_the_home_was_left() {
    let dir = scratch("home");
    let store = JsonStore::new(dir.join("workspaces.json"));
    let lib = PathBuf::from("/p/src/lib.rs");
    let mut home = Arrangement {
        root: Some(PathBuf::from("/p")),
        open: vec![Node::dir("/p/src"), Node::file(&lib)],
        dives: vec![(lib.clone(), vec!["Blobs".to_owned()])],
        spread: vec![PathBuf::from("/p/src")],
        hidden: vec![
            (Mark::Node(PathBuf::from("/p/docs")), "docs".to_owned()),
            (
                Mark::Symbol(lib.clone(), vec!["open".to_owned()]),
                "open".to_owned(),
            ),
        ],
        groups: vec![
            Group::new(1, "Storage", vec!["/p/src".to_owned()])
                .collapsed(true)
                .hidden(true),
        ],
        ..Arrangement::default()
    };
    home.nudges.insert("/p/src".to_owned(), (12.5, -3.));
    let items =
        vec![Workspace::new(Uuid::from_u128(1), "work", vec![PathBuf::from("/p")]).arranged(home)];

    store.save(&items, None).unwrap();

    assert_eq!(store.load().unwrap().items, items);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_file_from_before_homes_were_kept_loads() {
    let dir = scratch("legacy");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("workspaces.json");
    fs::write(
        &path,
        r#"{ "workspaces": [{ "id": 1, "name": "w", "projects": ["/p"] }] }"#,
    )
    .unwrap();

    let saved = JsonStore::new(&path).load().unwrap();
    let items = saved.items;

    assert_eq!(saved.last, None);
    assert_eq!(
        (items[0].name(), items[0].projects()),
        ("w", &[PathBuf::from("/p")][..])
    );
    assert!(!items[0].id().is_nil());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_numbered_workspace_gets_a_uuid_that_holds() {
    let dir = scratch("numbered");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("workspaces.json");
    fs::write(
        &path,
        r#"{ "workspaces": [{ "id": 1, "name": "w", "projects": [] }] }"#,
    )
    .unwrap();

    let first = JsonStore::new(&path).load().unwrap().items;
    let again = JsonStore::new(&path).load().unwrap().items;

    assert_eq!(first[0].id(), again[0].id());
    fs::remove_dir_all(dir).unwrap();
}

// Two corvos over one file: each change is made to what the other saved, not undone by it.
#[test]
fn two_corvos_keep_each_others_changes() {
    let dir = scratch("two");
    let path = dir.join("workspaces.json");
    let mut one = corvo_domain::Workspaces::load(Box::new(JsonStore::new(&path))).unwrap();
    let mut two = corvo_domain::Workspaces::load(Box::new(JsonStore::new(&path))).unwrap();

    let a = one.add("a").unwrap();
    let b = two.add("b").unwrap();
    one.link(a, Path::new("/p")).unwrap();
    two.rename(b, "bee").unwrap();

    let kept = JsonStore::new(&path).load().unwrap();
    let names: Vec<&str> = kept.items.iter().map(Workspace::name).collect();
    assert_eq!(names, ["a", "bee"]);
    assert_eq!(kept.items[0].projects(), [PathBuf::from("/p")]);
    assert_eq!(two.items().len(), 2, "a change reads the list again");
}

#[test]
fn update_writes_nothing_when_nothing_changed() {
    let dir = scratch("untouched");
    let path = dir.join("workspaces.json");
    let store = JsonStore::new(&path);

    let saved = store.update(&mut |_| false).unwrap();

    assert_eq!(saved, Saved::default());
    assert!(!path.exists());
}
