use std::{collections::{HashMap, HashSet}, ops::{Deref, DerefMut}};

use bimap::BiMap;
use lazy_static::lazy_static;
use maplit::hashmap;
use rust_decimal::prelude::*;

use super::{
    machine::{Action, Minter, StateMachine, Transition},
    SourceLocation,
};

#[derive(Debug, Clone, Copy)]
pub struct Token<'s> {
    pub loc: SourceLocation,
    pub repr: &'s str,
    pub inner: TokenInner<'s>,
}

// #[derive(Debug, Clone, Copy, PartialEq, Eq)]
// enum Base {
//     Hexadecimal,
//     Decimal,
//     Binary,
// }

// impl Base {
//     fn radix(&self) -> usize {
//         match self {
//             Base::Hexadecimal => 16,
//             Base::Decimal => 10,
//             Base::Binary => 2,
//         }
//     }
// }

#[derive(Debug, Clone, Copy)]
pub enum TokenInner<'s> {
    Ident(&'s str),
    Keyword(Keyword),
    Punctuation(Punctuation),
    Operator(Operator),
    Literal { field: Field, value: Decimal },
    LineEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Integer,
    Real,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LiteralSubstate {
    Initial,
    Standard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Punctuation {
    LeftParen,
    RightParen,
    LeftBrace,
    RightBrace,
    Comma,
}

lazy_static! {
    static ref PUNCTUATION: BiMap<Punctuation, &'static str> = {
        let mut map = BiMap::new();
        map.insert(Punctuation::LeftParen, "(");
        map.insert(Punctuation::RightParen, ")");
        map.insert(Punctuation::LeftBrace, "{");
        map.insert(Punctuation::RightBrace, "}");
        map.insert(Punctuation::Comma, ",");
        map
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Operator {
    Addition,
    Equals,
}

lazy_static! {
    static ref OPERATORS: Vec<(Operator, &'static [&'static str])> =
        vec![(Operator::Addition, &["+"]), (Operator::Equals, &["="])];
}

fn match_operator(input: &str) -> Option<Operator> {
    for &(op, reprs) in OPERATORS.iter() {
        for repr in reprs {
            if *repr == input {
                return Some(op);
            }
        }
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Keyword {
    Function,
}

lazy_static! {
    static ref KEYWORDS: BiMap<Keyword, &'static str> = {
        let mut map = BiMap::new();
        map.insert(Keyword::Function, "fn");
        map
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Ident,

    Literal {
        substate: LiteralSubstate,
        base: bool,
        field: Field,
        scientific: bool,
    },

    Punctuation(Punctuation),
    SymOperator(Operator),

    Default,
    Newline,
    Skip,
}

impl Default for State {
    fn default() -> Self {
        Self::Default
    }
}

impl<'s> Minter<'s> for State {
    type Token = Token<'s>;

    fn mint_token(&self, input: &'s str, loc: SourceLocation) -> Option<Token<'s>> {
        dbg!(self, input);

        let inner = match self {
            State::Ident => {
                if let Some(kw) = KEYWORDS.get_by_right(input) {
                    TokenInner::Keyword(*kw)
                } else {
                    TokenInner::Ident(input)
                }
            }
            State::SymOperator(op) => TokenInner::Operator(*op),
            State::Punctuation(sym) => TokenInner::Punctuation(*sym),
            State::Newline => TokenInner::LineEnd,
            State::Literal {
                base,
                field,
                scientific,
                ..
            } => {
                let (base, rest) = if *base {
                    let (base, rest) = input.split_once('\'').expect("base?");

                    (base.parse::<u32>().expect("base?"), rest)
                } else {
                    (DEFAULT_BASE, input)
                };

                let value = if *scientific {
                    let (body, exp) = rest.split_once('"').expect("exp?");

                    let num = Decimal::from_str_radix(body, base).expect("body parse?");
                    let exp = exp.parse::<i64>().expect("exp parse?");

                    num.powi(exp)
                } else {
                    Decimal::from_str_radix(rest, base).expect("body parse?")
                };

                TokenInner::Literal {
                    field: *field,
                    value,
                }
            }
            State::Default | State::Skip => return None,
        };

        Some(Token {
            loc,
            repr: input,
            inner,
        })
    }
}

const CONTEXT_LEN: usize = 1;
const DEFAULT_BASE: u32 = 10;

const DIGIT_STR: &str = "0123456789abcdefghijklmnopqrstuvwxyz";
lazy_static! {
    static ref DIGITS: HashSet<char> = DIGIT_STR.chars().collect();
    static ref DIGITS_LST: Vec<char> = DIGIT_STR.chars().collect();
}

fn _lex(ctx: &str, state: State) -> Result<Action<State>, ()> {
    let char = ctx.chars().next().unwrap();

    dbg!(state, ctx);

    let (advance, state) = match state {
        State::Newline => (0, State::Default),

        _ if char == '\r' => (1, State::Skip),
        _ if char == '\n' => (1, State::Newline),

        State::Skip => (0, State::Default),

        State::Default if char.is_whitespace() => (1, State::Default),
        State::Default
            if matches!(
                char,
                '0' | '1' | '2' | '3' | '4' | '5' | '6' | '7' | '8' | '9'
            ) =>
        {
            (
                0,
                State::Literal {
                    substate: LiteralSubstate::Standard,
                    base: false,
                    field: Field::Integer,
                    scientific: false,
                },
            )
        }
        State::Default if char == '.' => (
            1,
            State::Literal {
                substate: LiteralSubstate::Standard,
                base: false,
                field: Field::Real,
                scientific: false,
            },
        ),
        State::Default if PUNCTUATION.contains_right(&ctx[..1]) => (
            1,
            State::Punctuation(*PUNCTUATION.get_by_right(&ctx[..1]).unwrap()),
        ),
        State::Default if match_operator(&ctx[..1]).is_some() => {
            (1, State::SymOperator(match_operator(&ctx[..1]).unwrap()))
        }
        State::Default if char.is_alphabetic() => (0, State::Ident),

        State::Punctuation(..) => (0, State::Default),
        State::SymOperator(..) => (0, State::Default),

        State::Ident if !char.is_alphanumeric() => (0, State::Default),
        State::Ident if char.is_alphanumeric() => (1, State::Ident),

        State::Literal {
            substate: LiteralSubstate::Standard,
            base: false,
            field: Field::Integer,
            scientific: false,
        } if char == '\'' => (
            1,
            State::Literal {
                substate: LiteralSubstate::Initial,
                base: true,
                field: Field::Integer,
                scientific: false,
            },
        ),

        State::Literal {
            substate: LiteralSubstate::Initial,
            base,
            field,
            scientific,
        } if DIGITS.contains(&char) => (
            1,
            State::Literal {
                substate: LiteralSubstate::Standard,
                base,
                field,
                scientific,
            },
        ),

        State::Literal {
            substate: LiteralSubstate::Standard,
            base,
            field,
            scientific,
        } if DIGITS.contains(&char) => (
            1,
            State::Literal {
                substate: LiteralSubstate::Standard,
                base,
                field,
                scientific,
            },
        ),

        State::Literal {
            substate: LiteralSubstate::Standard,
            base,
            field,
            scientific: false,
        } if char == '"' => (
            1,
            State::Literal {
                substate: LiteralSubstate::Initial,
                base,
                field,
                scientific: true,
            },
        ),

        State::Literal {
            substate,
            base,
            field: Field::Integer,
            scientific: false,
        } if char == '.' => (
            1,
            State::Literal {
                substate,
                base,
                field: Field::Real,
                scientific: false,
            },
        ),

        State::Literal {
            substate: LiteralSubstate::Standard,
            ..
        } if char.is_whitespace() => (1, State::Default),

        _ => panic!(),
    };

    Ok(Action {
        advance,
        action: Transition::State(state),
    })
}

pub struct Tokens<'s> {
    inner: Vec<Token<'s>>,
    ptr: usize,
}

impl<'s> Tokens<'s> {
    pub fn new() -> Self {
        Self {
            inner: Vec::new(),
            ptr: 0,
        }
    }

    #[inline]
    pub fn remain(&self) -> usize {
        self.inner.len() - self.ptr
    }

    pub fn peek(&self) -> Option<Token<'s>> {
        self.inner.get(self.ptr).copied()
    }

    pub fn next(&mut self) -> Option<Token<'s>> {
        if let Some(token) = self.peek() {
            self.ptr += 1;
            Some(token)
        } else {
            None
        }
    }

    pub fn next_if<F: FnOnce(TokenInner) -> bool>(&mut self, pred: F) -> Option<Token<'s>> {
        if let Some(tok) = self.peek().filter(|&tok| pred(tok.inner)) {
            self.next();

            Some(tok)
        } else {
            None
        }
    }

    pub fn peek_n<const N: usize>(&self) -> Option<&'s [Token<'s>; N]> {
        if self.remain() >= N {
            let slice = &self.inner[self.ptr..self.ptr + N];

            // SAFETY: we checked that there are enough remaining elements
            // in the vector, and sliced it to the right size
            let slice = unsafe { &*(slice.as_ptr() as *const [_; N]) };

            Some(slice)
        } else {
            None
        }
    }

    pub fn next_n<const N: usize>(&mut self) -> Option<&[Token<'s>; N]> {
        if let Some(slice) = self.peek_n::<N>() {
            self.ptr += N;
            Some(slice)
        } else {
            None
        }
    }
}

impl<'s> Deref for Tokens<'s> {
    type Target = Vec<Token<'s>>;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl<'s> DerefMut for Tokens<'s> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

pub fn lex(input: &str) -> Tokens {
    let mut machine = StateMachine::new(input, CONTEXT_LEN);
    let mut tokens = Tokens::new();

    while let Some(ctx) = machine.next() {
        let res = _lex(ctx, machine.state());

        match res {
            Ok(action) => {
                if let Some(tok) = machine.accept(action) {
                    tokens.push(tok);
                }
            }
            Err(_) => todo!(),
        };
    }

    tokens
}
