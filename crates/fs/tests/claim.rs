use std::fs;
use std::path::PathBuf;

use corvo_domain::Uuid;
use corvo_fs::Claims;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("corvo-claim-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn a_workspace_is_held_once() {
    let claims = Claims::new(scratch("once"));
    let id = Uuid::from_u128(1);

    let first = claims.claim(id).unwrap();

    assert!(first.is_some());
    assert!(claims.claim(id).unwrap().is_none());
    assert!(claims.held(id));
}

#[test]
fn dropping_the_claim_lets_go() {
    let claims = Claims::new(scratch("drop"));
    let id = Uuid::from_u128(1);

    drop(claims.claim(id).unwrap());

    assert!(!claims.held(id));
    assert!(claims.claim(id).unwrap().is_some());
}

#[test]
fn other_workspaces_stay_free() {
    let claims = Claims::new(scratch("other"));
    let _one = claims.claim(Uuid::from_u128(1)).unwrap();

    assert!(!claims.held(Uuid::from_u128(2)));
    assert!(claims.claim(Uuid::from_u128(2)).unwrap().is_some());
}

#[test]
fn an_unknown_workspace_leaves_no_file() {
    let dir = scratch("unknown");
    let claims = Claims::new(&dir);

    assert!(!claims.held(Uuid::from_u128(3)));
    assert!(!dir.exists());
}
