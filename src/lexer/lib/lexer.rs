use std::{collections::VecDeque, fmt::Debug, ops::DerefMut};

use super::SourceLocation;

pub trait Matchable<'s, Kind>
where
    Kind: Copy + Default + Debug,
{
    fn match_(&self, tok: &Token<'s, Kind>) -> bool;
}

type TransitionFn<State> = fn(State, &str) -> Result<(usize, State), ()>;

#[derive(Debug, Clone, Copy)]
pub struct Token<'s, State>
where
    State: Copy + Default + Debug,
{
    pub loc: SourceLocation,
    pub repr: &'s str,

    pub kind: State,
}

impl<'s, State> Token<'s, State>
where
    State: Copy + Default + Debug,
{
    pub fn match_(&self, mat: impl Matchable<'s, State>) -> bool {
        mat.match_(self)
    }
}

#[derive(Debug, Clone)]
pub struct Tokens<'s, Kind>(VecDeque<Token<'s, Kind>>)
where
    Kind: Copy + Default + Debug;

// impl<'s, Kind> Tokens<'s, Kind>
// where Kind: Copy + Default + Debug {
//     pub fn match_(&self, mat: impl Matchable<'s, Kind>) -> Option<bool> {
//         self.peek().map(|t| mat.match_(t))
//     }

//     pub fn match_nth(&self, idx: usize, kind: Kind) -> Option<bool> {
//         self.peek_nth(idx).map(|t| t.kind == kind)
//     }

//     pub fn consume(&mut self, kind: Kind) -> Option<Token<'s, Kind>> {
//         match self.match_(kind) {
//             Some(true) => self.0.pop_front(),
//             _ => None,
//         }
//     }
// }

impl<'s, Kind> Tokens<'s, Kind>
where
    Kind: Copy + Default + Debug,
{
    pub fn peek_nth(&self, idx: usize) -> Option<&Token<'s, Kind>> {
        self.0.get(idx)
    }

    pub fn peek(&self) -> Option<&Token<'s, Kind>> {
        self.0.get(0)
    }

    pub fn next(&mut self) -> Option<Token<'s, Kind>> {
        // dbg!(&self.0);
        self.0.pop_front()
    }

    pub fn iterator<'x>(&'x self) -> impl Iterator<Item = &'x Token<'s, Kind>> + 'x {
        self.0.iter()
    }

    // pub fn peek_nth_no_ws(&self, i: usize) -> Option<ParseToken<'s>> {
    //     use TokenInner::*;

    //     let mut count = 0;

    //     for token in &self.tokens {
    //         if matches!(token.inner, Whitespace | Comment) {
    //             continue;
    //         }

    //         if count == i {
    //             return Some(self.map(*token));
    //         }

    //         count += 1;
    //     }

    //     None
    // }

    pub fn replace(&mut self, toks: &[Token<'s, Kind>]) {
        self.0.pop_front();

        for tok in toks.iter().rev() {
            self.0.push_front(*tok);
        }
    }

    pub fn match_(&self, mat: impl Matchable<'s, Kind>) -> Option<bool> {
        self.peek().map(|t| t.match_(mat))
    }

    pub fn match_nth(&self, n: usize, mat: impl Matchable<'s, Kind>) -> Option<bool> {
        self.peek_nth(n).map(|t| mat.match_(&t))
    }

    pub fn expect(&self, mat: impl Matchable<'s, Kind>) -> bool {
        matches!(self.match_(mat), Some(true))
    }

    pub fn matches(&self, mats: &[&dyn Matchable<'s, Kind>]) -> bool {
        for (mat, tok) in mats.iter().zip(&self.0) {
            if !mat.match_(tok) {
                return false;
            }
        }

        true
    }

    pub fn consume(&mut self, mat: impl Matchable<'s, Kind>) -> bool {
        if self.expect(mat) {
            self.next();

            true
        } else {
            false
        }
    }

    pub fn consume_any(&mut self, any_of: &[&dyn Matchable<'s, Kind>]) -> usize {
        let mut count = 0;

        'outer: while let Some(token) = self.peek() {
            for mat in any_of {
                if mat.match_(token) {
                    self.next();
                    count += 1;

                    continue 'outer;
                }
            }

            break;
        }

        count
    }

    // pub fn match_nth_no_ws<T: Matchable>(&self, n: usize, mat: T) -> Option<bool> {
    //     self.peek_nth_no_ws(n).map(|t| mat.match_(&t))
    // }

    // pub fn expect_nth<T: Matchable>(&mut self, n: usize, mat: T) -> bool {
    //     matches!(self.match_nth(n, mat), Some(true))
    // }

    // pub fn expect_nth_no_ws<T: Matchable>(&mut self, n: usize, mat: T) -> bool {
    //     matches!(self.match_nth_no_ws(n, mat), Some(true))
    // }

    // pub fn matches(&self, mat: &[&dyn Matchable]) -> Option<bool> {
    //     for (i, mat) in mat.iter().enumerate() {
    //         if !mat.match_(&self.peek_nth(i)?) {
    //             return Some(false);
    //         }
    //     }

    //     Some(true)
    // }

    // pub fn expect<T: Matchable>(&mut self, mat: T) -> bool {
    //     matches!(self.match_(mat), Some(true))
    // }

    // pub fn consume(&mut self, mat: impl Matchable) -> bool {
    //     if self.expect(mat) {
    //         self.next();

    //         true
    //     } else {
    //         false
    //     }
    // }

    // pub fn peek(&self) -> Option<ParseToken<'s>> {
    //     self.peek_nth(0)
    // }

    // pub fn peek_up_to(&mut self, n: usize) -> Vec<ParseToken<'s>> {
    //     self.iterator()
    //         .collect()
    // }

    // pub fn next_non_ws(&mut self) -> Option<ParseToken<'s>> {
    //     while let Some(tok) = self.next() {
    //         if matches!(
    //             tok.inner,
    //             TokenInner::Whitespace | TokenInner::Newline | TokenInner::Comment
    //         ) {
    //             continue;
    //         }

    //         return Some(tok);
    //     }
    //     None
    // }

    // pub fn consume_ws(&mut self) {
    //     loop {
    //         let Some(peek) = self.peek() else {
    //             return
    //         };

    //         if !matches!(
    //             peek.inner,
    //             TokenInner::Whitespace | TokenInner::Comment
    //         ) {
    //             return;
    //         }

    //         self.next();
    //     }
    // }

    // pub fn consume_ws_lf(&mut self) {
    //     loop {
    //         let Some(peek) = self.peek() else {
    //             return
    //         };

    //         if !matches!(
    //             peek.inner,
    //             TokenInner::Whitespace | TokenInner::Comment | TokenInner::Newline
    //         ) {
    //             return;
    //         }

    //         self.next();
    //     }
    // }
}

pub struct Lexer<'s, State>
where
    State: Copy + Default + Debug,
{
    input: &'s str,
    cursor: usize,

    ctxlen: usize,

    line: usize,
    col: usize,

    transition: TransitionFn<State>,

    start: usize,
    state: State,

    tokens: VecDeque<Token<'s, State>>,
}

impl<'s, State> Lexer<'s, State>
where
    State: Copy + Default + PartialEq + Debug,
{
    pub fn new(input: &'s str, ctxlen: usize, fun: TransitionFn<State>) -> Self {
        Self {
            input,
            cursor: 0,

            ctxlen,

            line: 1,
            col: 0,

            transition: fun,

            start: 0,
            state: State::default(),

            tokens: VecDeque::new(),
        }
    }

    fn mint(&mut self) {
        let loc = SourceLocation {
            line: self.line,
            col: self.col,
            start: self.start,
            end: self.cursor,
        };

        let tok = Token {
            loc,
            repr: &self.input[loc.start..loc.end],
            kind: self.state,
        };

        self.tokens.push_back(tok);
    }

    pub fn step(&mut self) {
        let c = &self.input[self.cursor..(self.cursor + self.ctxlen).min(self.input.len())];

        let (advance, state) = (self.transition)(self.state, c).unwrap();

        dbg!(state);

        if state != self.state {
            if self.cursor != self.start {
                self.mint();
            }

            self.state = state;
            self.start = self.cursor;
        }

        self.cursor += advance;

        if c.starts_with('\n') || c == "\r\n" {
            self.line += 1;
            self.col = 0;
        } else {
            self.col += 1;
        }
    }

    pub fn run(mut self) -> Tokens<'s, State> {
        while self.cursor < self.input.len() {
            self.step()
        }

        self.mint();

        Tokens(self.tokens)
    }
}
