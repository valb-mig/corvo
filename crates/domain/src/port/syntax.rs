use std::ops::Range;

use crate::{Lang, Symbol};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    Items,
    Locals,
}

pub trait Syntax {
    fn outlines(&self, lang: Lang) -> bool;
    fn outline(&self, lang: Lang, text: &str, depth: Depth) -> Vec<Symbol>;
    fn mentions(
        &self,
        lang: Lang,
        text: &str,
        name: &str,
        within: Range<usize>,
    ) -> Vec<Range<usize>>;
}
