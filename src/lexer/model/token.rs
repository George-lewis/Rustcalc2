use super::{symbol::Symbol};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TokenInner {
    Ident,
    Number,
    Sym(Symbol),
    Whitespace,
    Newline,
    Comment,
}

impl Default for TokenInner {
    fn default() -> Self {
        Self::Whitespace
    }
}
