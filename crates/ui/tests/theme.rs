use corvo_ui::theme::{CODE_FONTS, code_font};

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn caskaydia_cove_comes_first_whatever_else_is_installed() {
    assert_eq!(CODE_FONTS[0], "CaskaydiaCove Nerd Font");
    let installed = names(&[
        "Cascadia Mono",
        "CaskaydiaMono Nerd Font",
        "CaskaydiaCove Nerd Font",
        "Noto Sans Mono",
    ]);
    assert_eq!(code_font(&installed), Some("CaskaydiaCove Nerd Font"));
}

#[test]
fn without_caskaydia_cove_the_same_letters_without_ligatures_are_taken() {
    let installed = names(&["Noto Sans Mono", "CaskaydiaMono Nerd Font", "Cascadia Code"]);
    assert_eq!(code_font(&installed), Some("CaskaydiaMono Nerd Font"));
}

#[test]
fn with_no_cascadia_installed_the_theme_keeps_its_own() {
    assert_eq!(
        code_font(&names(&["Noto Sans Mono", "DejaVu Sans Mono"])),
        None
    );
}
