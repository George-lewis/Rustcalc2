mod lexer;

pub use lexer::{Lexer, Matchable, Token, Tokens};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceLocation {
    pub line: usize,
    pub col: usize,

    pub start: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceRepr<'s> {
    pub loc: SourceLocation,
    pub repr: &'s str,
}

impl<'s> SourceRepr<'s> {
    pub fn start(&self) -> usize {
        self.loc.start
    }

    pub fn end(&self) -> usize {
        self.start() + self.repr.len()
    }
}
