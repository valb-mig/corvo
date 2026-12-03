use corvo_domain::{images, links, shell};

#[test]
fn links_are_found_bare_and_in_markdown_once_each() {
    let text = "See https://example.com/a?b=1, the [docs](https://docs.rs/gpui) \
                and <http://old.example.org>. Again: https://example.com/a?b=1";

    assert_eq!(
        links(text),
        vec![
            "https://example.com/a?b=1",
            "https://docs.rs/gpui",
            "http://old.example.org",
        ]
    );
}

#[test]
fn a_word_that_only_starts_like_a_link_is_not_one() {
    assert!(links("httpx and http:// and https:// alone").is_empty());
}

#[test]
fn image_paths_are_found_in_code_quotes_and_sentences() {
    let text = "Saved `/tmp/shot.png` and \"docs/logo.webp\". Compare with ./before.JPG, \
                not notes.md nor https://example.com/remote.png; again /tmp/shot.png.";

    assert_eq!(
        images(text),
        vec!["/tmp/shot.png", "docs/logo.webp", "./before.JPG"]
    );
}

#[test]
fn a_shell_block_is_its_command() {
    assert_eq!(
        shell(Some("bash"), "cargo build\ncargo test\n"),
        Some("cargo build\ncargo test".to_owned())
    );
    assert_eq!(shell(Some("ZSH"), "ls"), Some("ls".to_owned()));
}

#[test]
fn a_console_block_is_its_prompted_lines_without_the_output() {
    let code = "$ git status\nOn branch main\n$ git log -1\ncommit abc";

    assert_eq!(
        shell(Some("console"), code),
        Some("git status\ngit log -1".to_owned())
    );
}

#[test]
fn other_blocks_hold_no_command() {
    assert_eq!(shell(Some("rust"), "fn main() {}"), None);
    assert_eq!(shell(None, "ls"), None);
    assert_eq!(shell(Some("sh"), "  \n"), None);
    assert_eq!(shell(Some("console"), "no prompt here"), None);
}
