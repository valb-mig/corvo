use corvo_domain::keymap::{self, Binding, Command, Keymap, Scope};

#[test]
fn save_is_global_by_default() {
    let keymap = Keymap::default();
    let save = keymap
        .bindings()
        .iter()
        .find(|b| b.command() == Command::Save);
    assert_eq!(save.map(Binding::scope), Some(Scope::Global));
}

#[test]
fn ctrl_shift_e_shows_the_code_from_anywhere() {
    let keymap = Keymap::default();
    let show = keymap
        .bindings()
        .iter()
        .find(|b| b.chord() == "ctrl-shift-e");
    assert_eq!(show.map(Binding::command), Some(Command::ShowCode));
    assert_eq!(show.map(Binding::scope), Some(Scope::Global));
}

#[test]
fn ctrl_shift_g_shows_git_from_anywhere() {
    let keymap = Keymap::default();
    let show = keymap
        .bindings()
        .iter()
        .find(|b| b.chord() == "ctrl-shift-g");
    assert_eq!(show.map(Binding::command), Some(Command::ShowGit));
    assert_eq!(show.map(Binding::scope), Some(Scope::Global));
}

#[test]
fn ctrl_shift_c_shows_the_chats_from_anywhere() {
    let keymap = Keymap::default();
    let show = keymap
        .bindings()
        .iter()
        .find(|b| b.chord() == "ctrl-shift-c");
    assert_eq!(show.map(Binding::command), Some(Command::ShowChat));
    assert_eq!(show.map(Binding::scope), Some(Scope::Global));
}

#[test]
fn ctrl_shift_j_shows_the_terminals_from_anywhere() {
    let keymap = Keymap::default();
    let show = keymap
        .bindings()
        .iter()
        .find(|b| b.chord() == "ctrl-shift-j");
    assert_eq!(show.map(Binding::command), Some(Command::ShowTerminal));
    assert_eq!(show.map(Binding::scope), Some(Scope::Global));
}

#[test]
fn ctrl_k_opens_the_palette_from_anywhere() {
    let keymap = Keymap::default();
    let open = keymap.bindings().iter().find(|b| b.chord() == "ctrl-k");
    assert_eq!(open.map(Binding::command), Some(Command::OpenPalette));
    assert_eq!(open.map(Binding::scope), Some(Scope::Global));
}

#[test]
fn ctrl_b_toggles_the_panel_from_anywhere() {
    let keymap = Keymap::default();
    let toggle = keymap.bindings().iter().find(|b| b.chord() == "ctrl-b");
    assert_eq!(toggle.map(Binding::command), Some(Command::TogglePanel));
    assert_eq!(toggle.map(Binding::scope), Some(Scope::Global));
}

#[test]
fn bind_replaces_same_chord_in_same_scope() {
    let mut keymap = Keymap::default();
    keymap.bind(Binding::new("ctrl-z", Command::Redo, Scope::Editor));

    let hits: Vec<_> = keymap
        .bindings()
        .iter()
        .filter(|b| b.chord() == "ctrl-z")
        .collect();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].command(), Command::Redo);
}

#[test]
fn the_workspace_list_has_its_own_keys() {
    let keymap = Keymap::default();
    let on_list = |chord: &str| {
        keymap
            .bindings()
            .iter()
            .find(|b| b.chord() == chord && b.scope() == Scope::Workspaces)
            .map(Binding::command)
    };

    assert_eq!(on_list("up"), Some(Command::PickPrevious));
    assert_eq!(on_list("down"), Some(Command::PickNext));
    assert_eq!(on_list("enter"), Some(Command::OpenPicked));
    assert_eq!(on_list("delete"), Some(Command::RemovePicked));
    assert_eq!(on_list("f2"), Some(Command::RenamePicked));
    assert_eq!(on_list("ctrl-n"), Some(Command::NewWorkspace));
}

#[test]
fn ctrl_shift_f_searches_the_files_from_anywhere() {
    let keymap = Keymap::default();
    let find = keymap
        .bindings()
        .iter()
        .find(|b| b.chord() == "ctrl-shift-f");
    assert_eq!(find.map(Binding::command), Some(Command::FindInFiles));
    assert_eq!(find.map(Binding::scope), Some(Scope::Global));
}

#[test]
fn f2_and_delete_act_on_the_row_picked_in_the_file_tree() {
    let keymap = Keymap::default();
    let in_tree = |chord: &str| {
        keymap
            .bindings()
            .iter()
            .find(|b| b.chord() == chord && b.scope() == Scope::Tree)
            .map(Binding::command)
    };
    assert_eq!(in_tree("f2"), Some(Command::RenamePicked));
    assert_eq!(in_tree("delete"), Some(Command::RemovePicked));
}

#[test]
fn alt_and_a_number_show_a_screen_of_the_git_window() {
    let keymap = Keymap::default();
    let screen = |chord: &str| {
        keymap
            .bindings()
            .iter()
            .find(|b| b.chord() == chord)
            .map(Binding::command)
    };
    assert_eq!(screen("alt-1"), Some(Command::GitChanges));
    assert_eq!(screen("alt-6"), Some(Command::GitConflicts));
    assert_eq!(screen("alt-down"), Some(Command::GitNextRepo));
}

#[test]
fn ctrl_shift_plus_and_minus_resize_the_code_from_anywhere() {
    let keymap = Keymap::default();
    let global = |chord: &str| {
        keymap
            .bindings()
            .iter()
            .find(|b| b.chord() == chord && b.scope() == Scope::Global)
            .map(Binding::command)
    };
    assert_eq!(global("ctrl-+"), Some(Command::GrowCode));
    assert_eq!(global("ctrl-_"), Some(Command::ShrinkCode));
    assert_eq!(global("ctrl-shift-add"), Some(Command::GrowCode));
    assert_eq!(global("ctrl-shift-subtract"), Some(Command::ShrinkCode));
}

#[test]
fn ctrl_shift_p_opens_corvos_own_palette_from_anywhere() {
    let keymap = Keymap::default();

    assert_eq!(keymap.chord_of(Command::OpenCommands), Some("ctrl-shift-p"));
}

#[test]
fn a_command_with_no_keys_has_no_chord() {
    let keymap = Keymap::new(Vec::new());

    assert_eq!(keymap.chord_of(Command::ShowGit), None);
}

#[test]
fn keys_read_as_the_dev_reads_them() {
    assert_eq!(keymap::shown("ctrl-shift-e"), "Ctrl+Shift+E");
    assert_eq!(keymap::shown("alt-up"), "Alt+Up");
    assert_eq!(keymap::shown("f12"), "F12");
    assert_eq!(keymap::shown("ctrl-k ctrl-s"), "Ctrl+K Ctrl+S");
}

#[test]
fn f5_debugs_corvo_as_an_editor_debugs_a_program() {
    let keymap = Keymap::default();
    assert_eq!(keymap.chord_of(Command::StartDebug), Some("f5"));
    assert_eq!(
        keymap.chord_of(Command::RestartDebug),
        Some("ctrl-shift-f5")
    );
    assert_eq!(keymap.chord_of(Command::StopDebug), Some("shift-f5"));
}
