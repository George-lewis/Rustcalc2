mod machine;
mod lexer;

pub use lexer::*;

#[derive(Debug, Clone, Copy)]
pub struct SourceLocation {
    line: usize,
    col: usize,
}

