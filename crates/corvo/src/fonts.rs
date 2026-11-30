// How gpui draws text: the gamma it blends glyphs with, and how much it thickens light text on a
// dark ground. gpui reads both from the environment when it makes a window's renderer, and has no
// other way in, so corvo puts its own values there before anything else runs.

use std::sync::OnceLock;

const OURS: [(&str, &str); 2] = [
    // gpui's is 1.8; at 2.2 the strokes come out thinner.
    ("ZED_FONTS_GAMMA", "2.2"),
    // gpui's is 1.0; at 0.5 light text on dark thickens half as much.
    ("ZED_FONTS_GRAYSCALE_ENHANCED_CONTRAST", "0.5"),
];

// The ones corvo set itself, because the environment it started in had none of them.
static SET: OnceLock<Vec<&'static str>> = OnceLock::new();

// Puts corvo's values where the dev set none; what the dev set wins. The environment is shared by
// every thread and nothing guards it, so this runs first thing in main, before there are others.
pub fn set() {
    let mut set = Vec::new();
    for (var, value) in OURS {
        if std::env::var_os(var).is_none() {
            // SAFETY: called first in main, while this is the only thread.
            unsafe { std::env::set_var(var, value) };
            set.push(var);
        }
    }
    let _ = SET.set(set);
}

// What corvo set for itself, for what it starts to go without: a gpui app opened from corvo's
// terminal draws its text as it would anywhere else.
pub fn own() -> &'static [&'static str] {
    SET.get().map_or(&[], Vec::as_slice)
}
