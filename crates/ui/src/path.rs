// A path cut at the front to fit `most` characters, whole folders at a time, so its end, which
// tells it apart, stays: `…/src/home`.
pub fn tail(path: &str, most: usize) -> String {
    if path.chars().count() <= most {
        return path.to_owned();
    }
    let parts: Vec<&str> = path.split('/').collect();
    for start in 1..parts.len() {
        let rest = parts[start..].join("/");
        if rest.chars().count() + 2 <= most {
            return format!("…/{rest}");
        }
    }
    format!("…/{}", parts.last().copied().unwrap_or_default())
}

// How many folders at the front of a chain give way so the rest fit `most` characters, each
// with the room of the separator before it; the last one always stays.
pub fn dropped<S: AsRef<str>>(folders: &[S], most: usize) -> usize {
    let width = |folders: &[S]| -> usize {
        folders
            .iter()
            .map(|folder| folder.as_ref().chars().count() + 3)
            .sum()
    };
    let mut from = 0;
    while folders.len() - from > 1 && width(&folders[from..]) > most {
        from += 1;
    }
    from
}
