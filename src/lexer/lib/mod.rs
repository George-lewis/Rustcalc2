mod lexer;
mod matchable;

pub use lexer::{Lexer, Token, Tokens, Matchable};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceLocation {
    pub line: usize,
    pub col: usize,

    pub start: usize,
    pub end: usize,
}
