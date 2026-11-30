// What the dev set of corvo itself, kept between runs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Settings {
    pub code_size: CodeSize,
}

// How big the code is set, in pixels: in the editor, the diffs and the terminal. It goes a pixel
// at a time, from `SMALLEST` to `BIGGEST`; 13 to begin with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CodeSize(f32);

impl CodeSize {
    pub const SMALLEST: f32 = 8.;
    pub const BIGGEST: f32 = 32.;
    const FIRST: f32 = 13.;

    // The size on the nearest pixel within the bounds; what is no number takes the first size.
    pub fn new(px: f32) -> Self {
        if !px.is_finite() {
            return Self::default();
        }
        Self(px.round().clamp(Self::SMALLEST, Self::BIGGEST))
    }

    pub fn px(self) -> f32 {
        self.0
    }

    pub fn bigger(self) -> Self {
        Self::new(self.0 + 1.)
    }

    pub fn smaller(self) -> Self {
        Self::new(self.0 - 1.)
    }
}

impl Default for CodeSize {
    fn default() -> Self {
        Self(Self::FIRST)
    }
}
