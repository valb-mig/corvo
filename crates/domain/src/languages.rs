use std::collections::HashMap;
use std::path::Path;

use crate::port::Fs;
use crate::scan;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Share {
    name: &'static str,
    files: usize,
}

impl Share {
    pub(crate) fn new(name: &'static str, files: usize) -> Self {
        Self { name, files }
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    pub fn files(&self) -> usize {
        self.files
    }
}

const LANGUAGES: &[(&[&str], &str)] = &[
    (&["rs"], "Rust"),
    (&["ts", "tsx", "mts", "cts"], "TypeScript"),
    (&["js", "jsx", "mjs", "cjs"], "JavaScript"),
    (&["py", "pyi"], "Python"),
    (&["java"], "Java"),
    (&["kt", "kts"], "Kotlin"),
    (&["php"], "PHP"),
    (&["go"], "Go"),
    (&["rb"], "Ruby"),
    (&["swift"], "Swift"),
    (&["dart"], "Dart"),
    (&["c", "h"], "C"),
    (&["cpp", "cc", "cxx", "hpp", "hh", "hxx"], "C++"),
    (&["cs"], "C#"),
    (&["vue"], "Vue"),
    (&["svelte"], "Svelte"),
    (&["astro"], "Astro"),
    (&["html", "htm"], "HTML"),
    (&["css", "scss", "sass", "less"], "CSS"),
    (&["sh", "bash", "zsh", "fish"], "Shell"),
    (&["lua"], "Lua"),
    (&["sql"], "SQL"),
    (&["ex", "exs"], "Elixir"),
    (&["zig"], "Zig"),
    (&["scala"], "Scala"),
    (&["hs"], "Haskell"),
];

pub fn language(name: &str) -> Option<&'static str> {
    let (_, ext) = name.rsplit_once('.')?;
    let ext = ext.to_ascii_lowercase();
    LANGUAGES
        .iter()
        .find(|(exts, _)| exts.contains(&ext.as_str()))
        .map(|(_, name)| *name)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Census {
    pub shares: Vec<Share>,
    pub whole: bool,
}

pub fn languages(fs: &dyn Fs, root: &Path) -> Vec<Share> {
    census(fs, root).shares
}

pub fn census(fs: &dyn Fs, root: &Path) -> Census {
    let mut counts: HashMap<usize, usize> = HashMap::new();
    let whole = scan::files(fs, root, |node| {
        let Some((_, ext)) = node.name().rsplit_once('.') else {
            return;
        };
        let ext = ext.to_ascii_lowercase();
        if let Some(ix) = LANGUAGES
            .iter()
            .position(|(exts, _)| exts.contains(&ext.as_str()))
        {
            *counts.entry(ix).or_default() += 1;
        }
    });
    let mut shares: Vec<Share> = counts
        .into_iter()
        .map(|(ix, files)| Share {
            name: LANGUAGES[ix].1,
            files,
        })
        .collect();
    shares.sort_by(|a, b| b.files.cmp(&a.files).then(a.name.cmp(b.name)));
    Census { shares, whole }
}
