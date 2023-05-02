mod lib;
mod model;

pub use model::{Symbol, TokenInner};

use lib::Lexer;

pub use lib::{Matchable, SourceLocation, SourceRepr, Token, Tokens};

fn transition(tok: TokenInner, ctx: &str) -> Result<(usize, TokenInner), ()> {
    use TokenInner::*;
    use Symbol::*;

    if ctx == "//" {
        return Ok((2, Comment));
    }

    if ctx == "\r\n" {
        return Ok((2, Newline));
    }

    let c = ctx.chars().next().unwrap();
    let (adv, tok) = match (tok, c) {
        (Sym(SingleQuote), '0'..='9' | 'a'..='z' | 'A'..='Z') => (true, Number),
        (Sym(DoubleQuote), '0'..='9') => (true, Number),
        (Whitespace | Newline | Sym(_), 'a'..='z' | 'A'..='Z' | '_') => (true, Ident),
        (Whitespace | Newline | Sym(_), '0'..='9') => (true, Number),
        (Number, '0'..='9' | 'a'..='z' | 'A'..='Z' | '_' | '.') => (true, Number),
        (Ident, '0'..='9' | 'a'..='z' | 'A'..='Z' | '_') => (true, Ident),
        (_, '\n') => (true, Newline),
        (Comment, _) => (true, Comment),
        (_, ' ') => (true, Whitespace),
        (Sym(_), _) => (false, Whitespace),
        _ => {
            if let Ok(sym) = Symbol::try_from(c) {
                (true, Sym(sym))
            } else {
                panic!("{tok:?}, {c}");
            }
        }
    };

    Ok((adv as usize, tok))
}

pub fn lex(text: &str) -> Tokens<TokenInner> {
    let lexer = Lexer::new(text, 2, transition);

    lexer.run()
}
