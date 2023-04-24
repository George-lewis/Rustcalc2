mod lexer;
mod parser;
mod eval;

pub use lexer::lex;
pub use parser::parse;
pub use eval::eval;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceLocation {
    line: usize,
    col: usize,

    start: usize,
    end: usize,
}

