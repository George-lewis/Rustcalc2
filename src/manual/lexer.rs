use itertools::Itertools;

use super::SourceLocation;

use std::{borrow::Borrow, fmt::Debug, num::NonZeroUsize, collections::VecDeque};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Token {
    loc: SourceLocation,
    inner: TokenInner,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Symbol {
    SingleQuote,
    DoubleQuote,

    Comma,

    LParen,
    RParen,

    LBrace,
    RBrace,

    Plus,
    Minus,
    Asterisk,
    FSlash,
    Hat,
    Equals,
}

impl TryFrom<char> for Symbol {
    type Error = ();

    fn try_from(value: char) -> Result<Self, Self::Error> {
        let variant = match value {
            '\'' => Self::SingleQuote,
            '"' => Self::DoubleQuote,
            '(' => Self::LParen,
            ')' => Self::RParen,
            '{' => Self::LBrace,
            '}' => Self::RBrace,
            '+' => Self::Plus,
            '-' => Self::Minus,
            '*' => Self::Asterisk,
            '/' => Self::FSlash,
            '^' => Self::Hat,
            ',' => Self::Comma,
            '=' => Self::Equals,
            _ => return Err(()),
        };

        Ok(variant)
    }
}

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

#[derive(Debug)]
pub struct ParseToken<'s> {
    pub loc: SourceLocation,
    pub inner: TokenInner,
    pub repr: &'s str,
}

#[derive(Debug, Default)]
pub struct Tokens<'s> {
    text: &'s str,
    tokens: VecDeque<Token>,
}

// pub enum Count {
//     Exactly(usize),
//     Between(usize, usize),
// }

pub trait Matchable {
    fn match_(&self, tok: &ParseToken) -> bool;

    // fn count(&self) -> Count {
    //     Count::Exactly(1)
    // }
}

impl<S> Matchable for S
where
    S: Borrow<str>,
{
    fn match_(&self, tok: &ParseToken) -> bool {
        tok.repr == self.borrow()
    }
}

impl Matchable for Symbol {
    fn match_(&self, tok: &ParseToken) -> bool {
        match tok.inner {
            TokenInner::Sym(sym) => sym == *self,
            _ => false,
        }
    }
}

impl Matchable for TokenInner {
    fn match_(&self, tok: &ParseToken) -> bool {
        match (self, tok.inner) {
            (TokenInner::Ident, TokenInner::Ident) => true,
            (TokenInner::Number, TokenInner::Number) => true,
            (TokenInner::Whitespace, TokenInner::Whitespace) => true,
            (TokenInner::Newline, TokenInner::Newline) => true,
            (TokenInner::Comment, TokenInner::Comment) => true,

            (TokenInner::Sym(_), _) => panic!(),
            _ => false,
        }
    }
}

impl<'s> ParseToken<'s> {
    pub fn match_<T: Matchable>(&self, mat: T) -> bool {
       mat.match_(self) 
    }
}

impl<'s> Tokens<'s> {
    fn map(&self, token: Token) -> ParseToken<'s> {
        let Token { loc, inner } = token;

        ParseToken {
            loc,
            inner,
            repr: &self.text[loc.start..loc.end],
        }
    }

    pub fn peek_nth(&self, i: usize) -> Option<ParseToken<'s>> {
        self.tokens.get(i).copied().map(|tok| self.map(tok))
    }

    pub fn peek_nth_no_ws(&self, i: usize) -> Option<ParseToken<'s>> {
        use TokenInner::*;

        let mut count = 0;

        for token in &self.tokens {
            if matches!(token.inner, Whitespace | Comment) {
                continue;
            }

            if count == i {
                return Some(self.map(*token));
            }

            count += 1;
        }

        None
    }

    pub fn iterator<'S>(&'S self) -> impl Iterator<Item = ParseToken<'s>> + 'S {
        self.tokens
            .iter()
            .copied()
            .map(|t| self.map(t))
    }

    pub fn match_<T: Matchable>(&self, mat: T) -> Option<bool> {
        self.peek().map(|t| t.match_(mat))
    }

    pub fn match_nth<T: Matchable>(&self, n: usize, mat: T) -> Option<bool> {
        self.peek_nth(n).map(|t| mat.match_(&t))
    }

    pub fn match_nth_no_ws<T: Matchable>(&self, n: usize, mat: T) -> Option<bool> {
        self.peek_nth_no_ws(n).map(|t| mat.match_(&t))
    }


    pub fn expect_nth<T: Matchable>(&mut self, n: usize, mat: T) -> bool {
        matches!(self.match_nth(n, mat), Some(true))
    }

    pub fn expect_nth_no_ws<T: Matchable>(&mut self, n: usize, mat: T) -> bool {
        matches!(self.match_nth_no_ws(n, mat), Some(true))
    }

    pub fn matches(&self, mat: &[&dyn Matchable]) -> Option<bool> {
        for (i, mat) in mat.iter().enumerate() {
            if !mat.match_(&self.peek_nth(i)?) {
                return Some(false);
            }
        }

        Some(true)
    }

    pub fn expect<T: Matchable>(&mut self, mat: T) -> bool {
        matches!(self.match_(mat), Some(true))
    }

    pub fn consume(&mut self, mat: impl Matchable) -> bool {
        if self.expect(mat) {
            self.next();

            true
        } else {
            false
        }
    }

    pub fn peek(&self) -> Option<ParseToken<'s>> {
        self.peek_nth(0)
    }

    pub fn next(&mut self) -> Option<ParseToken<'s>> {
        self.tokens.pop_front().map(|tok| self.map(tok))
    }

    pub fn peek_up_to(&mut self, n: usize) -> Vec<ParseToken<'s>> {
        self.iterator()
            .collect()
    }

    pub fn next_non_ws(&mut self) -> Option<ParseToken<'s>> {
        while let Some(tok) = self.next() {
            if matches!(
                tok.inner,
                TokenInner::Whitespace | TokenInner::Newline | TokenInner::Comment
            ) {
                continue;
            }

            return Some(tok);
        }
        None
    }

    pub fn consume_ws(&mut self) {
        loop {
            let Some(peek) = self.peek() else {
                return
            };

            if !matches!(
                peek.inner,
                TokenInner::Whitespace | TokenInner::Comment
            ) {
                return;
            }

            self.next();
        }
    }

    pub fn consume_ws_lf(&mut self) {
        loop {
            let Some(peek) = self.peek() else {
                return
            };

            if !matches!(
                peek.inner,
                TokenInner::Whitespace | TokenInner::Comment | TokenInner::Newline
            ) {
                return;
            }

            self.next();
        }
    }
}

fn transition(tok: TokenInner, ctx: &str) -> Result<(usize, TokenInner), ()> {
    if ctx == "//" {
        return Ok((2, TokenInner::Comment));
    }

    if ctx == "\r\n" {
        return Ok((2, TokenInner::Newline));
    }

    let c = ctx.chars().next().unwrap();
    let (adv, tok) = match (tok, c) {
        (TokenInner::Sym(Symbol::SingleQuote), _) => (false, TokenInner::Number),
        (TokenInner::Sym(Symbol::DoubleQuote), _) => (false, TokenInner::Number),
        (
            TokenInner::Whitespace | TokenInner::Newline | TokenInner::Sym(_),
            'a'..='z' | 'A'..='Z' | '_',
        ) => (false, TokenInner::Ident),
        (TokenInner::Whitespace | TokenInner::Newline | TokenInner::Sym(_), '0'..='9') => {
            (false, TokenInner::Number)
        }
        (TokenInner::Number, '0'..='9' | 'a'..='z' | 'A'..='Z' | '.') => (true, TokenInner::Number),
        (TokenInner::Ident, '0'..='9' | 'a'..='z' | 'A'..='Z' | '_') => (true, TokenInner::Ident),
        (_, '\n') => (true, TokenInner::Newline),
        (TokenInner::Comment, _) => (true, TokenInner::Comment),
        (_, ' ') => (true, TokenInner::Whitespace),
        _ => {
            if let Ok(sym) = Symbol::try_from(c) {
                (true, TokenInner::Sym(sym))
            } else {
                panic!("{tok:?}, {c}");
            }
        }
    };

    Ok((adv as usize, tok))
}

type TransitionFn<T> = fn(T, &str) -> Result<(usize, T), ()>;

pub struct Lexer<'s, Token: Copy + Default> {
    input: &'s str,
    cursor: usize,

    ctxlen: usize,

    line: usize,
    col: usize,

    transition: TransitionFn<Token>,

    start: usize,
    cur: Token,

    tokens: Vec<(SourceLocation, Token)>,
}

impl<'s, Token: Copy + Default + PartialEq + Debug> Lexer<'s, Token> {
    pub fn new(input: &'s str, ctxlen: usize, fun: TransitionFn<Token>) -> Self {
        Self {
            input,
            cursor: 0,

            ctxlen,

            line: 0,
            col: 0,

            transition: fun,

            start: 0,
            cur: Token::default(),

            tokens: Vec::new(),
        }
    }

    fn mint(&mut self) {
        let loc = SourceLocation {
            line: self.line,
            col: self.col,
            start: self.start,
            end: self.cursor,
        };

        self.tokens.push((loc, self.cur));
    }

    pub fn step(&mut self) {
        let c = &self.input[self.cursor..(self.cursor + self.ctxlen).min(self.input.len())];

        let (advance, state) = (self.transition)(self.cur, c).unwrap();

        dbg!(state);

        if state != self.cur {
            if self.cursor != self.start {
                self.mint();
            }

            self.cur = state;
            self.start = self.cursor;
        }

        self.cursor += advance;

        if c.starts_with('\n') {
            self.line += 1;
            self.col = 0;
        } else {
            self.col += 1;
        }
    }

    pub fn run(&mut self) {
        while self.cursor < self.input.len() {
            self.step()
        }

        self.mint();
    }
}

pub fn lex(text: &str) -> Tokens {
    let mut lexer = Lexer::new(text, 2, transition);

    lexer.run();

    let tokens = lexer
        .tokens
        .into_iter()
        .map(|(loc, inner)| Token { loc, inner })
        .collect();

    Tokens {
        text,
        tokens,
    }
}
