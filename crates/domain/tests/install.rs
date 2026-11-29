use corvo_domain::{Install, batch};

#[test]
fn a_page_is_a_link_and_the_rest_a_command() {
    assert_eq!(
        Install::of("https://github.com/phpactor/phpactor/releases"),
        Install::Link("https://github.com/phpactor/phpactor/releases".into())
    );
    assert_eq!(
        Install::of(" sudo pacman -S taplo-cli "),
        Install::Run("sudo pacman -S taplo-cli".into())
    );
    assert_eq!(
        Install::of("npm i -g pyright").command(),
        Some("npm i -g pyright")
    );
    assert_eq!(Install::of("https://example.com").command(), None);
}

#[test]
fn one_installer_installs_its_packages_at_once() {
    let line = batch([
        "sudo pacman -S taplo-cli",
        "npm i -g pyright",
        "sudo pacman -S rust-analyzer",
        "npm i -g typescript",
    ]);
    assert_eq!(
        line.as_deref(),
        Some("sudo pacman -S taplo-cli rust-analyzer; npm i -g pyright typescript")
    );
}

#[test]
fn a_package_needed_twice_is_installed_once() {
    let line = batch([
        "npm i -g vscode-langservers-extracted",
        "npm i -g vscode-langservers-extracted",
        "npm i -g vscode-langservers-extracted",
    ]);
    assert_eq!(
        line.as_deref(),
        Some("npm i -g vscode-langservers-extracted")
    );
}

#[test]
fn a_command_through_the_shell_runs_as_it_is() {
    let line = batch([
        "curl -fsSL https://opencode.ai/install | bash",
        "curl -fsSL https://opencode.ai/install | bash",
        "cargo install foo --locked",
        "yay -S jdtls",
    ]);
    assert_eq!(
        line.as_deref(),
        Some(
            "curl -fsSL https://opencode.ai/install | bash; cargo install foo --locked; yay -S jdtls"
        )
    );
}

#[test]
fn nothing_to_run_is_no_line() {
    assert_eq!(batch([]), None);
    assert_eq!(batch(["  ", ""]), None);
}
