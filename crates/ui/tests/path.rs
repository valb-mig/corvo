use corvo_ui::path::{dropped, tail};

#[test]
fn a_short_path_stays_whole() {
    assert_eq!(tail("corvo/crates/ui", 30), "corvo/crates/ui");
}

#[test]
fn a_long_path_loses_whole_folders_at_the_front() {
    assert_eq!(
        tail("corvo/crates/corvo/src/pane/overview", 24),
        "…/src/pane/overview"
    );
    assert_eq!(tail("corvo/crates/corvo/src/home", 20), "…/corvo/src/home");
}

#[test]
fn a_name_too_long_for_any_cut_keeps_only_itself() {
    assert_eq!(
        tail("p/an-extremely-long-folder-name", 12),
        "…/an-extremely-long-folder-name"
    );
}

#[test]
fn folders_that_fit_all_stay() {
    assert_eq!(dropped(&["src", "pane"], 20), 0);
    assert_eq!(dropped::<&str>(&[], 20), 0);
}

#[test]
fn folders_past_the_room_give_way_from_the_front() {
    // Each folder takes its letters and three more, for the chevron between.
    assert_eq!(dropped(&["crates", "corvo", "src", "pane"], 16), 2);
}

#[test]
fn the_last_folder_stays_however_long() {
    assert_eq!(dropped(&["a", "an-extremely-long-folder-name"], 10), 1);
}
