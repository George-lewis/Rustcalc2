mod lib;
mod model;

pub use model::{Symbol, TokenInner};

use lib::Lexer;

pub use lib::{SourceLocation, Token, Tokens, Matchable};

fn transition(tok: TokenInner, ctx: &str) -> Result<(usize, TokenInner), ()> {
    use TokenInner::*;

    if ctx == "//" {
        return Ok((2, Comment));
    }

    if ctx == "\r\n" {
        return Ok((2, Newline));
    }

    let c = ctx.chars().next().unwrap();
    let (adv, tok) = match (tok, c) {
        (
            Whitespace | Newline | Sym(_),
            'a'..='z' | 'A'..='Z' | '_',
        ) => (false, TokenInner::Ident),
        (Whitespace | Newline | Sym(_), '0'..='9') => {
            (false, Number)
        }
        (Number, '0'..='9' | 'a'..='z' | 'A'..='Z' | '.') => (true, Number),
        (Ident, '0'..='9' | 'a'..='z' | 'A'..='Z' | '_' | '.') => (true, Ident),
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
    let mut lexer = Lexer::new(text, 2, transition);

    lexer.run()
}
