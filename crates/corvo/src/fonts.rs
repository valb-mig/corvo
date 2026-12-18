use std::sync::OnceLock;

const OURS: [(&str, &str); 2] = [
    ("ZED_FONTS_GAMMA", "2.2"),
    ("ZED_FONTS_GRAYSCALE_ENHANCED_CONTRAST", "0.5"),
];

static SET: OnceLock<Vec<&'static str>> = OnceLock::new();

pub fn set() {
    let mut set = Vec::new();
    for (var, value) in OURS {
        if std::env::var_os(var).is_none_or(|value| value.is_empty()) {
            unsafe { std::env::set_var(var, value) };
            set.push(var);
        }
    }
    let _ = SET.set(set);
}

pub fn own() -> &'static [&'static str] {
    SET.get().map_or(&[], Vec::as_slice)
}
