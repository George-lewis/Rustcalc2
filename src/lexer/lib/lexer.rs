use std::{collections::VecDeque, fmt::Debug};

use super::{SourceLocation, SourceRepr};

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
    pub repr: SourceRepr<'s>,

    pub kind: State,
}

impl<'s, State> Token<'s, State>
where
    State: Copy + Default + Debug,
{
    pub fn match_(&self, mat: impl Matchable<'s, State>) -> bool {
        mat.match_(self)
    }

    pub fn start(&self) -> usize {
        self.repr.start()
    }

    pub fn end(&self) -> usize {
        self.repr.end()
    }

    pub fn repr(&self) -> &str {
        self.repr.repr
    }
}

#[derive(Debug, Clone)]
pub struct Tokens<'s, Kind>(VecDeque<Token<'s, Kind>>)
where
    Kind: Copy + Default + Debug;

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
        self.0.pop_front()
    }

    pub fn next_if_match(&mut self, mat: impl Matchable<'s, Kind>) -> Option<SourceRepr<'s>> {
        if self.expect(mat) {
            self.next().map(|t| t.repr)
        } else {
            None
        }
    }

    pub fn iterator(&self) -> impl Iterator<Item = &Token<'s, Kind>> {
        self.0.iter()
    }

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
        self.peek_nth(n).map(|t| mat.match_(t))
    }

    pub fn expect_nth(&self, n: usize, mat: impl Matchable<'s, Kind>) -> bool {
        matches!(self.match_nth(n, mat), Some(true))
    }

    pub fn expect(&self, mat: impl Matchable<'s, Kind>) -> bool {
        matches!(self.match_(mat), Some(true))
    }

    pub fn matches(&self, mats: &[&dyn Matchable<'s, Kind>]) -> bool {
        if self.0.len() < mats.len() {
            return false;
        }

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
}

pub struct Lexer<'s, State>
where
    State: Copy + Default + Debug,
{
    input: &'s str,

    start: SourceLocation,
    cursor: SourceLocation,

    ctxlen: usize,
    
    transition: TransitionFn<State>,
    state: State,
    tokens: VecDeque<Token<'s, State>>,
}

impl<'s, State> Lexer<'s, State>
where
    State: Copy + Default + PartialEq + Debug,
{
    pub fn new(input: &'s str, ctxlen: usize, fun: TransitionFn<State>) -> Self {
        let loc = SourceLocation {
            line: 1,
            col: 1,
            pos: 0,
        };

        Self {
            input,
            cursor: loc,

            ctxlen,

            transition: fun,

            start: loc,
            state: State::default(),

            tokens: VecDeque::new(),
        }
    }

    fn mint(&mut self) {
        let repr = SourceRepr {
            loc: self.start,
            repr: &self.input[self.start.pos..self.cursor.pos],
        };

        let tok = Token {
            repr,
            kind: self.state,
        };

        self.tokens.push_back(tok);
    }

    pub fn step(&mut self) {
        let until = (self.cursor.pos + self.ctxlen).min(self.input.len());
        let c = &self.input[self.cursor.pos..until];

        let fn_ = self.transition;
        let (advance, state) = fn_(self.state, c).unwrap();

        if state != self.state {
            if self.cursor != self.start {
                self.mint();
            }

            self.state = state;
            self.start = self.cursor;
        }

        self.cursor.pos += advance;

        if c.starts_with('\n') || c == "\r\n" {
            self.cursor.line += 1;
            self.cursor.col = 1;
        } else {
            self.cursor.col += advance;
        }
    }

    pub fn run(mut self) -> Tokens<'s, State> {
        while self.cursor.pos < self.input.len() {
            self.step()
        }

        // mint the last token
        self.mint();

        Tokens(self.tokens)
    }
}
