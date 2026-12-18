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
