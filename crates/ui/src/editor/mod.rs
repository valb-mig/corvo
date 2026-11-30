mod marks;
mod source;
mod sync;

use std::rc::Rc;

use corvo_domain::Lang;
use gpui_kit::component::highlighter::{GrammarConfig, LanguageRegistry};
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::{Context, Entity, IntoElement, Styled as _, Window};
use lsp_types::Diagnostic;

pub use gpui_kit::component::input::{InputEditsEvent as Edits, InputEvent as Event, Rope};
pub use marks::Marks;
pub use source::Source;
pub use sync::changes;

pub type State = EditorState;

pub fn state(
    lang: Lang,
    text: String,
    source: Option<Rc<dyn Source>>,
    window: &mut Window,
    cx: &mut Context<State>,
) -> State {
    // The search of the code is a bar of corvo's own over the editor, not the one it brings.
    let mut state = EditorState::new(window, cx)
        .language(highlighted_as(lang, text.len()))
        .line_number(true)
        .folding(true)
        .searchable(false)
        .default_value(text);
    state.set_soft_wrap(false, window, cx);
    if let Some(source) = source {
        source::attach(&mut state, source);
    }
    state
}

// A piece of a file on its own: no line numbers or folding, since its lines start mid-file.
pub fn snippet(lang: Lang, text: String, window: &mut Window, cx: &mut Context<State>) -> State {
    let mut state = EditorState::new(window, cx)
        .language(name(lang))
        .line_number(false)
        .folding(false)
        .default_value(text);
    state.set_soft_wrap(false, window, cx);
    state
}

pub fn view(state: &Entity<State>) -> impl IntoElement + use<> {
    Editor::new(state).size_full().bordered(false)
}

pub fn diagnose(state: &mut State, items: Vec<Diagnostic>, cx: &mut Context<State>) {
    let text = state.text().clone();
    if let Some(set) = state.diagnostics_mut() {
        set.reset(&text);
        set.extend(items);
    }
    cx.notify();
}

// Rust reads the tokens of every macro again as Rust (the injections of gpui-component's grammar),
// and its highlighter runs that query over the whole file, on the main thread, on each key typed:
// about 40% of a key in a file of 2300 lines. From this size on a file of Rust is highlighted
// without them, under a name of its own: inside a macro's brackets its strings and numbers keep
// their colours, its calls and types don't. The grammar, and what tells code from strings and
// comments as it is typed, are Rust's still.
const LIGHT_FROM: usize = 32 * 1024;
const RUST_LIGHT: &str = "rust-light";

// gpui-component brings no grammar for justfiles; corvo brings tree-sitter-just, with queries of
// its own.
const JUST: &str = "just";
const JUST_HIGHLIGHTS: &str = include_str!("just/highlights.scm");
const JUST_INJECTIONS: &str = include_str!("just/injections.scm");

// Registers what files past `LIGHT_FROM` are highlighted as, and justfiles; once, before any
// editor opens.
pub fn init() {
    let registry = LanguageRegistry::singleton();
    if let Some(mut rust) = registry.language("rust") {
        rust.name = RUST_LIGHT.into();
        rust.injections = Default::default();
        rust.injection_languages.clear();
        registry.register(RUST_LIGHT, &rust);
    }
    registry.register(
        JUST,
        &GrammarConfig::new(
            JUST,
            tree_sitter_just::LANGUAGE.into(),
            vec!["bash".into()],
            JUST_HIGHLIGHTS,
            JUST_INJECTIONS,
            "",
        ),
    );
}

// The language a file of `len` bytes is highlighted as.
fn highlighted_as(lang: Lang, len: usize) -> &'static str {
    match lang {
        Lang::Rust if len >= LIGHT_FROM => RUST_LIGHT,
        lang => name(lang),
    }
}

fn name(lang: Lang) -> &'static str {
    match lang {
        Lang::Bash => "bash",
        Lang::Css => "css",
        Lang::Html => "html",
        Lang::Java => "java",
        Lang::JavaScript => "javascript",
        Lang::Json => "json",
        Lang::Just => JUST,
        Lang::Kotlin => "kotlin",
        Lang::Markdown => "markdown",
        Lang::Php => "php",
        Lang::Python => "python",
        Lang::Rust => "rust",
        Lang::Toml => "toml",
        Lang::Tsx => "tsx",
        Lang::TypeScript => "typescript",
        Lang::Yaml => "yaml",
        Lang::Plain => "text",
    }
}

#[cfg(test)]
mod tests {
    use corvo_domain::Lang;
    use gpui_kit::component::highlighter::{HighlightTheme, SyntaxHighlighter};
    use tree_sitter::{Language, Parser, Query, QueryCursor, StreamingIterator as _};

    use super::{
        JUST, JUST_HIGHLIGHTS, JUST_INJECTIONS, LIGHT_FROM, RUST_LIGHT, Rope, highlighted_as,
    };

    const JUSTFILE: &str = r#"set dotenv-load
jobs := "4"

# Builds it all.
[private]
build target="debug":
    cargo build -j {{jobs}} --profile {{target}}

dev: build
    cargo run
"#;

    // What each capture of `query` takes in `text`, as (capture, text) pairs.
    fn captures(query: &str, text: &str) -> Vec<(String, String)> {
        let grammar: Language = tree_sitter_just::LANGUAGE.into();
        let mut parser = Parser::new();
        parser.set_language(&grammar).unwrap();
        let tree = parser.parse(text, None).unwrap();
        assert!(!tree.root_node().has_error(), "{}", tree.root_node());
        let query = Query::new(&grammar, query).unwrap();
        let mut cursor = QueryCursor::new();
        let mut matches = cursor.matches(&query, tree.root_node(), text.as_bytes());
        let mut found = Vec::new();
        while let Some(found_match) = matches.next() {
            for capture in found_match.captures {
                let name = query.capture_names()[capture.index as usize];
                found.push((name.to_owned(), text[capture.node.byte_range()].to_owned()));
            }
        }
        found
    }

    #[test]
    fn long_rust_is_highlighted_without_injections() {
        assert_eq!(highlighted_as(Lang::Rust, LIGHT_FROM - 1), "rust");
        assert_eq!(highlighted_as(Lang::Rust, LIGHT_FROM), RUST_LIGHT);
    }

    #[test]
    fn other_languages_keep_their_injections_whatever_their_length() {
        assert_eq!(highlighted_as(Lang::Php, 10 * LIGHT_FROM), "php");
        assert_eq!(highlighted_as(Lang::Markdown, 10 * LIGHT_FROM), "markdown");
    }

    // gpui-component reads the injections and the highlights as one query, and one pattern the
    // grammar has no node for leaves a justfile with no colours at all.
    #[test]
    fn the_queries_of_just_fit_its_grammar() {
        let grammar: Language = tree_sitter_just::LANGUAGE.into();
        Query::new(&grammar, &format!("{JUST_INJECTIONS}{JUST_HIGHLIGHTS}")).unwrap();
    }

    #[test]
    fn a_justfile_is_coloured_by_what_each_part_is() {
        let found = captures(JUST_HIGHLIGHTS, JUSTFILE);
        let has = |capture: &str, text: &str| {
            found
                .iter()
                .any(|(name, taken)| name == capture && taken == text)
        };
        assert!(has("keyword", "dotenv-load"));
        assert!(has("variable", "jobs"));
        assert!(has("string", "\"4\""));
        assert!(has("comment", "# Builds it all."));
        assert!(has("attribute", "private"));
        assert!(has("function", "build"));
        assert!(has("function", "dev"));
        assert!(has("variable", "target"));
    }

    // The whole way an editor takes: the language registered by name, its queries read by
    // gpui-component as it reads them, and bash read in the recipes.
    #[test]
    fn the_editor_colours_a_justfile() {
        super::init();
        let mut highlighter = SyntaxHighlighter::new(JUST);
        assert_eq!(highlighter.language().as_ref(), JUST);
        highlighter.update(None, &Rope::from(JUSTFILE), None);

        let theme = HighlightTheme::default_dark();
        let styles = highlighter.styles(&(0..JUSTFILE.len()), &*theme);
        let style_of = |text: &str| {
            let start = JUSTFILE.find(text).unwrap();
            styles
                .iter()
                .find(|(range, _)| range.start == start && range.end == start + text.len())
                .map(|(_, style)| *style)
        };
        assert_eq!(style_of("dev"), theme.style("function"));
        assert_eq!(style_of("# Builds it all."), theme.style("comment"));
        // `cargo` is no part of just's own grammar: only bash tells it is a command.
        assert_eq!(style_of("cargo"), theme.style("function"));
    }

    #[test]
    fn the_bodies_of_recipes_are_read_as_bash() {
        let bodies: Vec<String> = captures(JUST_INJECTIONS, JUSTFILE)
            .into_iter()
            .filter(|(name, _)| name == "injection.content")
            .map(|(_, body)| body.trim().to_owned())
            .collect();
        assert_eq!(
            bodies,
            ["cargo build -j {{jobs}} --profile {{target}}", "cargo run"]
        );
    }
}
