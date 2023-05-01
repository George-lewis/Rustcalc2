mod lexer;

pub use lexer::{Lexer, Matchable, Token, Tokens};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceLocation {
    pub line: usize,
    pub col: usize,

    pub pos: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceRepr<'s> {
    pub loc: SourceLocation,
    pub repr: &'s str,
}

impl<'s> SourceRepr<'s> {
    pub fn start(&self) -> usize {
        self.loc.pos
    }

    pub fn end(&self) -> usize {
        self.start() + self.repr.len()
    }
}
