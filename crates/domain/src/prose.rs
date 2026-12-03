use std::path::Path;

use crate::chat::image_mime;

const SHELLS: [&str; 4] = ["bash", "sh", "zsh", "shell"];
const PROMPT: &str = "$ ";
const SCHEMES: [&str; 2] = ["https://", "http://"];

pub fn links(text: &str) -> Vec<&str> {
    let mut found: Vec<&str> = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find("http").map(|at| from + at) {
        let rest = &text[at..];
        from = at + 4;
        let Some(scheme) = SCHEMES.iter().find(|scheme| rest.starts_with(**scheme)) else {
            continue;
        };
        let end = rest.find(ends_link).unwrap_or(rest.len());
        let link = rest[..end].trim_end_matches(['.', ',', ';', ':', '!', '?']);
        from = at + end;
        if link.len() > scheme.len() && !found.contains(&link) {
            found.push(link);
        }
    }
    found
}

pub fn images(text: &str) -> Vec<&str> {
    let mut found: Vec<&str> = Vec::new();
    for word in text.split(ends_path) {
        let word = word.trim_end_matches(['.', ',', ';', ':', '!', '?']);
        if word.contains("://") || found.contains(&word) {
            continue;
        }
        if image_mime(Path::new(word)).is_some() {
            found.push(word);
        }
    }
    found
}

pub fn shell(lang: Option<&str>, code: &str) -> Option<String> {
    let lang = lang?.trim().to_lowercase();
    let command = if SHELLS.contains(&lang.as_str()) {
        code.trim().to_owned()
    } else if lang == "console" {
        code.lines()
            .filter_map(|line| line.trim_start().strip_prefix(PROMPT))
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        return None;
    };
    (!command.is_empty()).then_some(command)
}

fn ends_link(c: char) -> bool {
    c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | '`' | ')' | ']' | '}')
}

fn ends_path(c: char) -> bool {
    c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | '`' | '(' | ')' | '[' | ']')
}
