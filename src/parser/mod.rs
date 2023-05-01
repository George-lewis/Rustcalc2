use core::panic;
use std::{
    borrow::Borrow,
    cmp::Ordering,
    fmt::{Debug, Display},
    iter::{self, Chain, Map},
    num::NonZeroU32,
    ops::{Add, Div, Mul, Sub},
    slice::Iter,
    str::FromStr,
};

use crate::{lexer::{Matchable, SourceLocation, SourceRepr, Symbol, Token, TokenInner, Tokens}, model::Unit};

use num_traits::{identities::One, PrimInt};

use itertools::Itertools;
use rug::{
    ops::{CompleteRound, Pow},
    Complete, Complex, Float, Integer, Rational,
};

use super::eval::Units;

use Symbol::*;
use TokenInner::*;

macro_rules! consume_if_repr_matches {
    ($tokens:ident, $repr:expr) => {
        if $tokens.peek().unwrap().repr == $repr {
            $tokens.next();

            true
        } else {
            false
        }
    };
}

macro_rules! peek {
    ($tokens:ident) => {
        $tokens.peek().unwrap()
    };
}

macro_rules! next {
    ($tokens:ident) => {
        $tokens.next().unwrap()
    };
}

impl<'s> Matchable<'s, TokenInner> for TokenInner {
    fn match_(&self, tok: &Token<'s, TokenInner>) -> bool {
        *self == tok.kind
    }
}

impl<'s, S> Matchable<'s, TokenInner> for S
where
    S: Borrow<str>,
{
    fn match_(&self, tok: &Token<'s, TokenInner>) -> bool {
        self.borrow() == tok.repr()
    }
}

impl<'s> Matchable<'s, TokenInner> for Symbol {
    fn match_(&self, tok: &Token<'s, TokenInner>) -> bool {
        match tok.kind {
            TokenInner::Sym(sym) => *self == sym,
            _ => false,
        }
    }
}

trait TokensExt<'s> {
    fn consume_ws(&mut self) -> usize;
    fn consume_ws_lf(&mut self) -> usize;
    fn peek_nth_no_ws(&self, n: usize) -> Option<&Token<TokenInner>>;
    fn expect_nth_no_ws<'x: 's>(&'x self, n: usize, mat: impl Matchable<'s, TokenInner>) -> bool;
}

impl<'s> TokensExt<'s> for Tokens<'s, TokenInner> {
    fn consume_ws(&mut self) -> usize {
        self.consume_any(&[&TokenInner::Whitespace, &TokenInner::Comment])
    }

    fn consume_ws_lf(&mut self) -> usize {
        self.consume_any(&[
            &TokenInner::Whitespace,
            &TokenInner::Comment,
            &TokenInner::Newline,
        ])
    }

    fn peek_nth_no_ws<'x>(&'x self, n: usize) -> Option<&'x Token<'s, TokenInner>> {
        use TokenInner::*;

        let mut count = 0;

        for i in 0.. {
            match self.peek_nth(i) {
                Some(Token {
                    kind: Whitespace | Comment,
                    ..
                }) => (),
                None => return None,
                token => {
                    if count == n {
                        return token;
                    } else {
                        count += 1;
                    }
                }
            }
        }

        None
    }

    fn expect_nth_no_ws<'x: 's>(&'x self, n: usize, mat: impl Matchable<'s, TokenInner>) -> bool {
        self.peek_nth_no_ws(n).map_or(false, |t| t.match_(mat))
    }

    // fn expect_nth_no_ws<'x: 's>(&'x self, n: usize, mat: impl Matchable<'s, TokenInner>) -> bool {
    //     let y = self.peek_nth_no_ws(n);
    //         y.map(|t| t.match_(mat))
    //         .unwrap_or(false)
    // }
}

#[derive(Debug, Clone, Copy)]
pub enum OperatorKind {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
}

impl FromStr for OperatorKind {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        use OperatorKind::*;

        Ok(match s {
            "+" | "plus" | "add" => Add,
            "-" | "sub" | "minus" => Sub,
            "*" | "times" | "mul" => Mul,
            "/" | "div" | "over" => Div,
            _ => return Err(()),
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Ident<'s> {
    pub loc: SourceRepr<'s>,
    // pub name: String,
}

impl<'s> Ident<'s> {
    pub fn name(&self) -> &str {
        self.loc.repr
    }
}

#[derive(Debug, Clone)]
pub struct Scope<'s> {
    pub stmts: Vec<Statement<'s>>,
}

#[derive(Debug, Clone)]
pub struct FnDecl<'s> {
    pub fn_keyword: SourceRepr<'s>,
    pub lparen: SourceRepr<'s>,
    pub rparen: SourceRepr<'s>,
    pub lbrace: SourceRepr<'s>,
    pub rbrace: SourceRepr<'s>,

    pub ident: Ident<'s>,
    // pub params: Vec<Ident<'s>>,
    pub params: Delimited<Ident<'s>, SourceRepr<'s>>,
    pub scope: Scope<'s>,
}

impl<'s> FnDecl<'s> {
    pub fn name(&self) -> &str {
        &self.ident.name()
    }
}

#[derive(Debug, Clone)]
pub struct Operator<'s> {
    loc: SourceRepr<'s>,

    op: OperatorKind,
}

#[derive(Debug, Clone)]
pub struct Binary<'s> {
    pub left: Box<Expr<'s>>,
    pub right: Box<Expr<'s>>,
    pub op: Operator<'s>,
}

impl<'s> Binary<'s> {
    pub fn op(&self) -> OperatorKind {
        self.op.op
    }
}

#[derive(Debug, Clone)]
pub struct FnCall<'s> {
    pub lparen: SourceRepr<'s>,
    pub rparen: SourceRepr<'s>,

    pub ident: Ident<'s>,
    // pub args: Vec<Expr<'s>>,
    pub args: Delimited<Expr<'s>, SourceRepr<'s>>,
}

impl<'s> FnCall<'s> {
    pub fn name(&self) -> &str {
        self.ident.name()
    }

    pub fn args(&self) -> &[Expr] {
        self.args.items()
    }
}

#[derive(Debug, Clone)]
pub enum Expr<'s> {
    Var(Ident<'s>),
    Number(Box<Number<'s>>),
    Binary(Binary<'s>),
    FnCall(FnCall<'s>),
}

#[derive(Debug, Clone)]
pub enum Statement<'s> {
    Assign(Assign<'s>),
    Expr(Expr<'s>),
}

#[derive(Debug)]
pub enum Item<'s> {
    FnDecl(FnDecl<'s>),
    Statement(Statement<'s>),
}

#[derive(Debug)]
pub struct Program<'s> {
    pub items: Vec<Item<'s>>,
}

#[derive(Debug)]
pub enum ParseError {
    None,
    Unexpected {
        loc: SourceLocation,
        expected: TokenInner,
        actual: TokenInner, // consider changing to Token<'s, TokenInner>
        msg: String,
    },
}

pub trait Ast<'s>: Sized {
    fn parse(tokens: &mut Tokens<'s, TokenInner>) -> Result<Self, ParseError>;
}

#[derive(Debug, Clone)]
pub struct Assign<'s> {
    pub eq: SourceRepr<'s>,

    pub target: Ident<'s>,
    pub value: Expr<'s>,
}

impl<'s> Ast<'s> for Operator<'s> {
    fn parse(tokens: &mut Tokens<'s, TokenInner>) -> Result<Self, ParseError> {
        let Some(tok) = tokens.peek() else {
            // return Err(ParseError::None)
            panic!()
        };

        let Ok(op) = OperatorKind::from_str(tok.repr()) else {
            // return Err(ParseError::None)
            panic!()
        };

        Ok(Self { loc: tok.repr, op })
    }
}

impl<'s> Ast<'s> for FnCall<'s> {
    fn parse(tokens: &mut Tokens<'s, TokenInner>) -> Result<Self, ParseError> {
        let ident = if tokens.expect(TokenInner::Ident) {
            Ident::parse(tokens)?
        } else {
            panic!()
        };

        tokens.consume_ws();

        let lparen = if tokens.expect("(") {
            next!(tokens)
        } else {
            panic!()
        };

        tokens.consume_ws_lf();

        let mut args = DelimitedBuilder::default();

        let (rparen, args) = if let Some(repr) = tokens.next_if_match(RParen) {
            (repr, args.empty())
        } else {
            loop {
                let expr = Expr::parse(tokens)?;

                tokens.consume_ws_lf();

                match tokens.next() {
                    Some(Token {
                        kind: Sym(Comma),
                        repr,
                        ..
                    }) => {
                        args.add_pair(expr, repr);
                    }
                    Some(Token {
                        kind: Sym(RParen),
                        repr,
                        ..
                    }) => break (repr, args.complete(expr)),
                    tok => panic!("expected param name followed by comma or right paren: {tok:?}"),
                }

                tokens.consume_ws_lf();
            }
        };

        let call = Self {
            ident,
            args,
            lparen: lparen.repr,
            rparen,
        };

        Ok(call)
    }
}

// https://chidiwilliams.com/post/on-recursive-descent-and-pratt-parsing/
// https://matklad.github.io/2020/04/13/simple-but-powerful-pratt-parsing.html
// https://en.wikipedia.org/wiki/Operator-precedence_parser
impl<'s> Expr<'s> {
    fn parse_operand(tokens: &mut Tokens<'s, TokenInner>) -> Result<Self, ParseError> {
        tokens.consume_ws();

        let Some(peek) = tokens.peek() else {
            panic!()
        };

        dbg!(&peek);

        let val = match peek {
            Token { kind: Ident, .. } => {
                if tokens.expect_nth_no_ws(1, LParen) {
                    Self::FnCall(FnCall::parse(tokens)?)
                } else {
                    Self::Var(Ident::parse(tokens)?)
                }
            }
            Token {
                kind: Number | Sym(Minus),
                ..
            } => Self::Number(Box::new(Number::parse(tokens)?)),
            Token {
                kind: Sym(LParen), ..
            } => {
                tokens.next();
                let expr = Self::parse(tokens)?;

                if tokens.expect(RParen) {
                    tokens.next();
                } else {
                    panic!("unbalanced")
                };

                expr
            }
            _ => panic!(), //return Err(ParseError::None),
        };

        Ok(val)
    }

    fn parse_add_sub(tokens: &mut Tokens<'s, TokenInner>) -> Result<Self, ParseError> {
        let mut a = Self::parse_mul_div(tokens)?;

        loop {
            tokens.consume_ws();

            let Some(peek) = tokens.peek() else {
                break
            };

            let op = match peek.repr() {
                "+" | "plus" | "add" => OperatorKind::Add,
                "-" | "sub" | "minus" => OperatorKind::Sub,
                _ => break,
            };

            let op = Operator {
                loc: next!(tokens).repr,
                op,
            };

            tokens.consume_ws();

            let b = Self::parse_mul_div(tokens)?;

            a = Self::Binary(Binary {
                left: Box::new(a),
                right: Box::new(b),
                op,
            })
        }

        Ok(a)
    }

    fn parse_mul_div(tokens: &mut Tokens<'s, TokenInner>) -> Result<Self, ParseError> {
        let mut a = Self::parse_operand(tokens)?;

        loop {
            tokens.consume_ws();

            let Some(peek) = tokens.peek() else {
                break
            };

            let op = match peek.repr() {
                "*" | "times" | "multiply" | "mul" => OperatorKind::Mul,
                "/" | "divide" | "div" | "over" => OperatorKind::Div,
                _ => break,
            };

            let op = {
                let tok = next!(tokens);

                Operator { loc: tok.repr, op }
            };

            tokens.consume_ws();

            let b = Self::parse_operand(tokens)?;

            a = Self::Binary(Binary {
                left: Box::new(a),
                right: Box::new(b),
                op,
            })
        }

        Ok(a)
    }
}

impl<'s> Ast<'s> for Expr<'s> {
    fn parse(tokens: &mut Tokens<'s, TokenInner>) -> Result<Self, ParseError> {
        Self::parse_add_sub(tokens)
    }
}

impl<'s> Ast<'s> for Assign<'s> {
    fn parse(tokens: &mut Tokens<'s, TokenInner>) -> Result<Self, ParseError> {
        let target = if tokens.expect(Ident) {
            Ident::parse(tokens)?
        } else {
            panic!("expected identifier")
        };

        tokens.consume_ws();

        let Some(eq) = tokens.next_if_match(Equals) else {
            panic!("missing =?")
        };

        tokens.consume_ws();

        let value = Expr::parse(tokens)?;

        let assign = Self { eq, target, value };

        Ok(assign)
    }
}

static DIGITS: &[char] = &[
    '.', '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h',
    'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's', 't', 'u', 'v', 'w', 'x', 'y', 'z',
];

pub fn digits_for_base(base: NonZeroU32) -> &'static [char] {
    let base = base.get() as usize;

    if base == 1 {
        // for base-1 it's typical to use '1' as the character
        &['1', '.']
    } else {
        // offset for .
        &DIGITS[..base + 1]
    }
}

pub fn split_number_base<'s>(
    tokens: &mut Tokens<'s, TokenInner>,
    base: NonZeroU32,
) -> Token<'s, TokenInner> {
    let digits = digits_for_base(base);

    let number = if matches!(
        tokens.peek(),
        Some(Token {
            kind: TokenInner::Number | TokenInner::Ident,
            ..
        })
    ) {
        peek!(tokens)
    } else {
        panic!()
    };

    let Some(pos) = number.repr().find(|c| !digits.contains(&c)) else {
        return next!(tokens);
    };

    let loc = number.repr;
    let repr = number.repr;

    let a = Token {
        repr: SourceRepr {
            loc: loc.loc,
            repr: &repr.repr[..pos],
        },
        kind: TokenInner::Number,
    };

    let b = Token {
        repr: SourceRepr {
            loc: SourceLocation {
                line: loc.loc.line,
                col: loc.loc.col,
                start: loc.loc.start + pos,
            },
            repr: &repr.repr[pos..],
        },
        kind: TokenInner::Ident,
    };

    tokens.replace(&[b]);

    a
}

impl<'s> Ast<'s> for NumberBase<'s> {
    fn parse(tokens: &mut Tokens<'s, TokenInner>) -> Result<Self, ParseError> {
        let Some(num) = tokens.next_if_match(Number) else {
            panic!()
        };

        let Some(apostrophe) = tokens.next_if_match("'") else {
            panic!()
        };

        let base = num.repr.parse().unwrap();

        let base = Self {
            apostrophe,
            num,
            base,
        };

        Ok(base)
    }
}

impl<'s> Ast<'s> for Scientific<'s> {
    fn parse(tokens: &mut Tokens<'s, TokenInner>) -> Result<Self, ParseError> {
        let Some(quote) = tokens.next_if_match("\"") else {
            panic!("missing \" ?")
        };

        let minus = tokens.next_if_match("-");

        let num = if tokens.expect(Number) {
            split_number_base(tokens, NonZeroU32::new(10).unwrap()).repr
        } else {
            panic!()
        };

        // let magnitude = {
        //     let parse: i32 = science.repr.parse().unwrap();

        //     if minus.is_some() {
        //         -parse
        //     } else {
        //         parse
        //     }
        // };

        // let base = base.as_ref().map_or(10, |b| b.base.get());
        // value = value * NumberValue::magnitude(base, magnitude);

        let science = Scientific {
            minus,
            quote,
            num,
            // magnitude,
        };

        Ok(science)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct UnitPow<'s> {
    pub hat: SourceRepr<'s>,
    pub minus: Option<SourceRepr<'s>>,
    pub exp: SourceRepr<'s>,
}

#[derive(Debug, Clone, Copy)]
pub struct UnitNode<'s> {
    pub unit: SourceRepr<'s>,
    pub pow: Option<UnitPow<'s>>,
}

#[derive(Debug, Clone)]
pub struct DelimitedBuilder<Item, Delimiter> {
    items: Vec<Item>,
    delimiters: Vec<Delimiter>,
    // done: bool,
}

#[derive(Debug, Clone)]
pub struct Delimited<Item, Delimiter> {
    items: Vec<Item>,
    delimiters: Vec<Delimiter>,
}

impl<Item, Delimiter: Debug> Delimited<Item, Delimiter> {
    pub fn iter(&self) -> impl Iterator<Item = (&Item, Option<&Delimiter>)> {
        let delim = self.delimiters.iter().map(Some).chain(iter::once(None));

        self.items.iter().zip(delim)
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn delimiters(&self) -> &[Delimiter] {
        &self.delimiters
    }
}

impl<Item, Delimiter> Default for DelimitedBuilder<Item, Delimiter> {
    fn default() -> Self {
        Self {
            items: Vec::default(),
            delimiters: Vec::default(),
        }
    }
}

impl<Item, Delimiter> DelimitedBuilder<Item, Delimiter> {
    pub fn add_pair(&mut self, item: Item, delimiter: Delimiter) {
        self.items.push(item);
        self.delimiters.push(delimiter);
    }

    pub fn complete(mut self, item: Item) -> Delimited<Item, Delimiter> {
        self.items.push(item);

        Delimited {
            items: self.items,
            delimiters: self.delimiters,
        }
    }

    pub fn empty(self) -> Delimited<Item, Delimiter> {
        Delimited {
            items: Vec::new(),
            delimiters: Vec::new(),
        }
    }
}

impl<'s> Ast<'s> for UnitPow<'s> {
    fn parse(tokens: &mut Tokens<'s, TokenInner>) -> Result<Self, ParseError> {
        let Some(hat) = tokens.next_if_match(Hat) else {
            panic!()
        };

        let minus = tokens.next_if_match(Minus);

        let Some(exp) = tokens.next_if_match(Number) else {
            panic!()
        };

        let pow = Self { hat, minus, exp };

        Ok(pow)
    }
}

impl<'s> Ast<'s> for UnitNode<'s> {
    fn parse(tokens: &mut Tokens<'s, TokenInner>) -> Result<Self, ParseError> {
        dbg!(tokens.peek());

        let Some(unit) = tokens.next_if_match(Ident) else {
            panic!()
        };

        let pow = if tokens.expect(Hat) {
            Some(UnitPow::parse(tokens)?)
        } else {
            None
        };

        let node = Self { unit, pow };

        Ok(node)
    }
}

#[derive(Debug, Clone)]
pub struct UnitsNode<'s> {
    items: Delimited<UnitNode<'s>, SourceRepr<'s>>,
}

impl<'s> UnitsNode<'s> {
    pub fn units(&self) -> &[UnitNode<'s>] {
        self.items.items()
    }
}

impl<'s> UnitsNode<'s> {
    pub fn empty() -> Self {
        Self {
            items: DelimitedBuilder::default().empty(),
        }
    }
}

impl<'s> Ast<'s> for UnitsNode<'s> {
    fn parse(tokens: &mut Tokens<'s, TokenInner>) -> Result<Self, ParseError> {
        let mut builder = DelimitedBuilder::default();

        loop {
            let unit = UnitNode::parse(tokens)?;

            let Some(delim) = tokens.next_if_match(SingleQuote) else {
                let units = builder.complete(unit);

                let node = Self {
                    items: units,
                };

                return Ok(node);
            };

            builder.add_pair(unit, delim);
        }
    }
}

static BASE_10: NonZeroU32 = unsafe { NonZeroU32::new_unchecked(10) };

impl<'s> Ast<'s> for Number<'s> {
    fn parse(tokens: &mut Tokens<'s, TokenInner>) -> Result<Self, ParseError> {
        let minus: Option<SourceRepr> = tokens.next_if_match("-");

        let base = if tokens.matches(&[&TokenInner::Number, &"'"]) {
            Some(NumberBase::parse(tokens)?)
        } else {
            None
        };

        let base_val = base.as_ref().map(|b| b.base).unwrap_or(BASE_10);
        let Token { repr: body, .. } = split_number_base(tokens, base_val);
        let body = NumberBody { repr: body };

        // dbg!("post split", &tokens);

        // let base_basic = base_val.get();
        // let mut value: NumberValue = if body.repr.contains('.') {
        //     Float::parse_radix(body.repr, base_basic as _)
        //         .unwrap()
        //         .complete(200)
        //         .into()
        // } else {
        //     Integer::parse_radix(body.repr, base_basic as _)
        //         .unwrap()
        //         .complete()
        //         .into()
        // };

        // if minus.is_some() {
        //     value = value * Integer::from(-1).into();
        // }

        let science = if tokens.expect("\"") {
            Some(Scientific::parse(tokens)?)
        } else {
            None
        };

        tokens.consume_ws();

        // let mut units = Units::default();
        // let mut unit_tokens = Vec::new();

        // loop {
        //     // dbg!(peek!(tokens));
        //     let Token {
        //         repr: unit_loc,
        //         repr: unit_repr,
        //         ..
        //     } =

        //     // if let Some(after) = after.take() {
        //     //     after
        //     // } else {
        //         {
        //         if !tokens.expect(TokenInner::Ident) {
        //             break;
        //         }

        //         next!(tokens)
        //     };
        //     // };

        //     let (prefix, unit) = if unit_repr == "kg" {
        //         (Prefix::None, Unit::Kilogram)
        //     } else {
        //         let (prefix, rest) = Prefix::starts_with(unit_repr);

        //         if let Ok(unit) = Unit::from_str(rest) {
        //             (prefix, unit)
        //         } else {
        //             (Prefix::None, Unit::from_str(unit_repr).unwrap())
        //         }
        //     };

        //     let (pow_token, pow, _hat, _neg) = if tokens.expect("^") {
        //         let hat = tokens.next();

        //         let (neg, mult) = if tokens.expect("-") {
        //             (tokens.next(), -1)
        //         } else {
        //             (None, 1)
        //         };

        //         let pow_token = next!(tokens);
        //         let pow: i64 = pow_token.repr.parse().unwrap();

        //         (Some(pow_token), pow * mult, hat, neg)
        //     } else {
        //         (None, 1, None, None)
        //     };

        //     let mag = prefix.magnitude();

        //     let mult = match mag.cmp(&0) {
        //         Ordering::Equal => Integer::one().into(),
        //         Ordering::Greater => Integer::from(10).pow(mag as u32).into(),
        //         Ordering::Less => Float::with_val(200, 10).pow(mag).into(),
        //     };

        //     value = value * mult;

        //     unit_tokens.push(SourceLocation {
        //         line: unit_loc.line,
        //         col: unit_loc.col,
        //         start: unit_loc.start,
        //         end: if let Some(tok) = pow_token {
        //             tok.repr.end
        //         } else {
        //             unit_loc.end
        //         },
        //     });

        //     units.entry(unit).and_modify(|x| *x += pow).or_insert(pow);

        //     if !tokens.expect("'") {
        //         break;
        //     }

        //     // consume '
        //     tokens.next();
        // }

        let units = if tokens.expect(Ident) {
            UnitsNode::parse(tokens)?
        } else {
            UnitsNode::empty()
        };

        let num = Self {
            minus,
            base,
            body,
            science,
            units,
        };

        Ok(num)
    }
}

impl<'s> Ast<'s> for Statement<'s> {
    fn parse(tokens: &mut Tokens<'s, TokenInner>) -> Result<Self, ParseError> {
        let stmt = {
            let equals = tokens.peek_nth_no_ws(1).map_or(false, |t| t.match_("="));

            dbg!("decide", equals, &tokens.peek());

            if equals {
                Self::Assign(Assign::parse(tokens)?)
            } else {
                Self::Expr(Expr::parse(tokens)?)
            }
        };

        Ok(stmt)
    }
}

impl<'s> Ast<'s> for Ident<'s> {
    fn parse(tokens: &mut Tokens<'s, TokenInner>) -> Result<Self, ParseError> {
        let Some(loc) = tokens.next_if_match(Ident) else {
            panic!("expected ident")
        };

        let ident = Self { loc };

        Ok(ident)
    }
}

impl<'s> Ast<'s> for Scope<'s> {
    fn parse(tokens: &mut Tokens<'s, TokenInner>) -> Result<Self, ParseError> {
        let mut stmts = Vec::new();

        // this makes sure that statements
        // are newline-delimited
        let mut saw_newline = true;

        loop {
            let Some(peek) = tokens.peek() else {
                panic!("unexpected eof while parsing scope")
            };

            match peek {
                Token {
                    kind: Sym(RBrace), ..
                } => break,
                Token {
                    kind: Whitespace | Comment,
                    ..
                } => {
                    tokens.next();
                }
                Token { kind: Newline, .. } => {
                    saw_newline = true;
                    tokens.next();
                }
                _ => {
                    if saw_newline {
                        stmts.push(Statement::parse(tokens)?);
                        saw_newline = false;
                    } else {
                        panic!("statements have to be newline-delimited")
                    }
                }
            }
        }

        Ok(Self { stmts })
    }
}

impl<'s> FnDecl<'s> {
    pub fn arity(&self) -> usize {
        self.params.items().len()
    }

    pub fn params(&self) -> &[Ident<'s>] {
        &self.params.items
    }
}

impl<'s> Ast<'s> for FnDecl<'s> {
    fn parse(tokens: &mut Tokens<'s, TokenInner>) -> Result<Self, ParseError> {
        // discard "fn" token
        let Some(fn_keyword) = tokens.next_if_match("fn") else {
            panic!("expected fn keyword")
        };

        tokens.consume_ws();

        let ident = if tokens.expect(Ident) {
            Ident::parse(tokens)?
        } else {
            panic!("expected fn name")
        };

        tokens.consume_ws();

        let Some(lparen) = tokens.next_if_match(LParen) else {
            panic!("expected lparen")
        };

        tokens.consume_ws_lf();

        // let mut params = Vec::new();
        let mut params = DelimitedBuilder::default();

        let (rparen, params) = if let Some(rparen) = tokens.next_if_match(RParen) {
            (rparen, params.empty())
        } else {
            loop {
                tokens.consume_ws_lf();

                let ident = if tokens.expect(Ident) {
                    Ident::parse(tokens)?
                } else {
                    panic!("expected param name")
                };

                tokens.consume_ws();

                match tokens.next() {
                    Some(Token {
                        kind: Sym(Comma), repr
                    }) => {
                        params.add_pair(ident, repr);
                    },
                    Some(Token {
                        kind: Sym(RParen), repr
                    }) => {
                        break (repr, params.complete(ident))
                    },
                    tok => panic!("expected param name to be followed by a comma or right paren, found: {tok:?}"),
                }
            }
        };
        tokens.consume_ws_lf();

        let Some(lbrace) = tokens.next_if_match(LBrace) else {
            panic!("expected lbrace to start scope")
        };

        tokens.consume_ws_lf();
        let scope = Scope::parse(tokens)?;
        tokens.consume_ws_lf();

        let Some(rbrace) = tokens.next_if_match(RBrace) else {
            panic!("expected rbrace to end scope")
        };

        Ok(Self {
            fn_keyword,
            lparen,
            rparen,
            lbrace,
            rbrace,

            ident,
            params,
            scope,
        })
    }
}

impl<'s> Ast<'s> for Program<'s> {
    fn parse(tokens: &mut Tokens<'s, TokenInner>) -> Result<Self, ParseError> {
        let mut items = Vec::new();

        while let Some(tok) = tokens.peek() {
            dbg!("begin item!!");

            let item = match tok.kind {
                Ident if tok.repr() == "fn" => Item::FnDecl(FnDecl::parse(tokens)?),
                Ident | Number | Sym(Minus) | Sym(LParen) => {
                    Item::Statement(Statement::parse(tokens)?)
                }
                Sym(sym) => panic!("unexpected sym: {sym:?}"),
                Whitespace | Newline | Comment => {
                    tokens.next();
                    continue;
                }
            };

            items.push(item);
        }

        let program = Self { items };

        Ok(program)
    }
}

pub fn parse<'s>(tokens: &mut Tokens<'s, TokenInner>) -> Result<Program<'s>, ParseError> {
    Program::parse(tokens)
}

#[derive(Debug, Clone, Copy)]
pub struct NumberBase<'s> {
    pub apostrophe: SourceRepr<'s>,
    pub num: SourceRepr<'s>,

    pub base: NonZeroU32,
}

#[derive(Debug, Clone, Copy)]
pub struct NumberBody<'s> {
    pub repr: SourceRepr<'s>,
}

#[derive(Debug, Clone, Copy)]
pub struct Scientific<'s> {
    pub minus: Option<SourceRepr<'s>>,
    pub quote: SourceRepr<'s>,
    pub num: SourceRepr<'s>,
}

#[derive(Debug, Clone)]
pub enum NumberValue {
    Integer(Integer),
    Rational(Rational),
    Float(Float),
    Complex(Complex),
}

impl NumberValue {
    pub fn magnitude(base: u32, pow: i32) -> Self {
        let base: Self = if pow > 0 {
            Integer::from(base).into()
        } else {
            Float::with_val(200, base).into()
        };

        base.pow(pow)
    }
}

impl From<i32> for NumberValue {
    fn from(value: i32) -> Self {
        Self::Integer(Integer::from(value))
    }
}

impl From<Integer> for NumberValue {
    fn from(value: Integer) -> Self {
        Self::Integer(value)
    }
}

impl From<Rational> for NumberValue {
    fn from(value: Rational) -> Self {
        Self::Rational(value)
    }
}

impl From<Float> for NumberValue {
    fn from(value: Float) -> Self {
        Self::Float(value)
    }
}

impl From<Complex> for NumberValue {
    fn from(value: Complex) -> Self {
        Self::Complex(value)
    }
}

impl Pow<i32> for NumberValue {
    type Output = Self;

    fn pow(self, rhs: i32) -> Self::Output {
        use NumberValue::*;

        match self {
            Integer(i) => Integer(i.pow(u32::try_from(rhs).unwrap())),
            Rational(r) => Rational(r.pow(rhs)),
            Float(f) => Float(f.pow(rhs)),
            Complex(c) => Complex(c.pow(rhs)),
        }
    }
}

impl Add for NumberValue {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        match (self, rhs) {
            (NumberValue::Integer(a), NumberValue::Integer(b)) => NumberValue::Integer(a + b),
            (NumberValue::Integer(a), NumberValue::Rational(b)) => NumberValue::Rational(a + b),
            (NumberValue::Integer(a), NumberValue::Float(b)) => NumberValue::Float(a + b),

            (NumberValue::Rational(a), NumberValue::Integer(b)) => NumberValue::Rational(a + b),
            (NumberValue::Rational(a), NumberValue::Rational(b)) => {
                let x = a + b;

                if x.is_integer() {
                    NumberValue::Integer(x.into_numer_denom().0)
                } else {
                    NumberValue::Rational(x)
                }
            }
            (NumberValue::Rational(a), NumberValue::Float(b)) => NumberValue::Float(a + b),

            (NumberValue::Float(a), NumberValue::Integer(b)) => NumberValue::Float(a + b),
            (NumberValue::Float(a), NumberValue::Rational(b)) => NumberValue::Float(a + b),
            (NumberValue::Float(a), NumberValue::Float(b)) => NumberValue::Float(a + b),

            (NumberValue::Complex(_), _) | (_, NumberValue::Complex(_)) => panic!(),
        }
    }
}

pub enum Either<L, R> {
    Left(L),
    Right(R),
}

pub trait TryToInteger {
    fn try_to_integer(self) -> Either<Rational, Integer>;
}

impl TryToInteger for Rational {
    fn try_to_integer(self) -> Either<Rational, Integer> {
        if self.is_integer() {
            Either::Right(self.into_numer_denom().0)
        } else {
            Either::Left(self)
        }
    }
}

impl Sub for NumberValue {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        match (self, rhs) {
            (NumberValue::Integer(a), NumberValue::Integer(b)) => NumberValue::Integer(a - b),
            (NumberValue::Integer(a), NumberValue::Rational(b)) => NumberValue::Rational(a - b),
            (NumberValue::Integer(a), NumberValue::Float(b)) => NumberValue::Float(a - b),

            (NumberValue::Rational(a), NumberValue::Integer(b)) => NumberValue::Rational(a - b),
            (NumberValue::Rational(a), NumberValue::Rational(b)) => {
                let x = a - b;

                if x.is_integer() {
                    NumberValue::Integer(x.into_numer_denom().0)
                } else {
                    NumberValue::Rational(x)
                }
            }
            (NumberValue::Rational(a), NumberValue::Float(b)) => NumberValue::Float(a - b),

            (NumberValue::Float(a), NumberValue::Integer(b)) => NumberValue::Float(a - b),
            (NumberValue::Float(a), NumberValue::Rational(b)) => NumberValue::Float(a - b),
            (NumberValue::Float(a), NumberValue::Float(b)) => NumberValue::Float(a - b),

            (NumberValue::Complex(_), _) | (_, NumberValue::Complex(_)) => panic!(),
        }
    }
}

impl Mul for NumberValue {
    type Output = Self;

    fn mul(self, rhs: Self) -> Self::Output {
        use NumberValue::*;
        match (self, rhs) {
            (Integer(a), Integer(b)) => Integer(a * b),
            (Integer(i), Rational(r)) | (Rational(r), Integer(i)) => {
                match (i * r).try_to_integer() {
                    Either::Left(r) => Self::Rational(r),
                    Either::Right(i) => Self::Integer(i),
                }
            }
            (Integer(i), Float(f)) | (Float(f), Integer(i)) => Float(i * f),
            (Rational(a), Rational(b)) => match (a * b).try_to_integer() {
                Either::Left(r) => Self::Rational(r),
                Either::Right(i) => Self::Integer(i),
            },
            (Rational(r), Float(f)) | (Float(f), Rational(r)) => Float(r * f),
            (Float(a), Float(b)) => Float(a * b),

            (Complex(_), _) | (_, Complex(_)) => panic!(),
        }
    }
}

impl Div for NumberValue {
    type Output = Self;

    fn div(self, rhs: Self) -> Self::Output {
        use NumberValue::*;
        match (self, rhs) {
            (Integer(a), Integer(b)) => {
                let r = rug::Rational::from((a, b));

                if r.is_integer() {
                    Integer(r.into_numer_denom().0)
                } else {
                    Rational(r)
                }
            }
            (Integer(i), Rational(r)) | (Rational(r), Integer(i)) => Rational(i / r),
            (Integer(i), Float(f)) | (Float(f), Integer(i)) => Float(i / f),
            (Rational(a), Rational(b)) => Rational(a / b),
            (Rational(r), Float(f)) | (Float(f), Rational(r)) => Float(r / f),
            (Float(a), Float(b)) => Float(a / b),

            (Complex(_), _) | (_, Complex(_)) => panic!(),
        }
    }
}

impl PartialEq for NumberValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Integer(a), Self::Integer(b)) => a == b,
            (Self::Rational(a), Self::Rational(b)) => a == b,
            (Self::Float(a), Self::Float(b)) => a == b,
            (Self::Complex(a), Self::Complex(b)) => a == b,
            _ => false,
        }
    }
}

impl PartialOrd for NumberValue {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        use NumberValue::*;

        match (self, other) {
            (Integer(a), Integer(b)) => a.partial_cmp(b),
            (Integer(a), Rational(b)) => a.partial_cmp(b),
            (Integer(a), Float(b)) => a.partial_cmp(b),
            // (Integer(a), Complex(b)) => a.partial_cmp(b),
            (Rational(a), Integer(b)) => a.partial_cmp(b),
            (Rational(a), Rational(b)) => a.partial_cmp(b),
            (Rational(a), Float(b)) => a.partial_cmp(b),
            // (Rational(a), Complex(b)) => a.partial_cmp(b),
            (Float(a), Integer(b)) => a.partial_cmp(b),
            (Float(a), Rational(b)) => a.partial_cmp(b),
            (Float(a), Float(b)) => a.partial_cmp(b),
            // (Float(a), Complex(b)) => a.partial_cmp(b),
            // (Complex(a), Integer(b)) => a.partial_cmp(b),
            // (Complex(a), Rational(b)) => a.partial_cmp(b),
            // (Complex(a), Float(b)) => a.partial_cmp(b),
            // (Complex(a), Complex(b)) => a.partial_cmp(b),
            _ => panic!(),
        }
    }
}

impl Display for NumberValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NumberValue::Integer(i) => <Integer as Display>::fmt(i, f),
            NumberValue::Rational(r) => <Rational as Display>::fmt(r, f),
            NumberValue::Float(f_) => <Float as Display>::fmt(f_, f),
            NumberValue::Complex(c) => <Complex as Display>::fmt(c, f),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ValueWithUnits {
    pub value: NumberValue,
    pub units: Units,
}

impl From<NumberValue> for ValueWithUnits {
    fn from(value: NumberValue) -> Self {
        Self {
            value,
            units: Units::default()
        }
    }
}

impl ValueWithUnits {
    pub fn map<F>(self, f: F) -> Self
    where
        F: Fn(NumberValue) -> NumberValue,
    {
        Self {
            value: f(self.value),
            units: self.units,
        }
    }

    pub fn has_unit(&self, unit: &Unit) -> bool {
        self.units.has_unit(unit)
    }

    pub fn unitless(&self) -> bool {
        self.units.is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct Number<'s> {
    pub minus: Option<SourceRepr<'s>>,
    pub base: Option<NumberBase<'s>>,
    pub body: NumberBody<'s>,
    pub science: Option<Scientific<'s>>,
    pub units: UnitsNode<'s>,
    // pub value: ValueWithUnits,
}

impl<'s> Number<'s> {
    pub fn units(&self) -> &[UnitNode<'s>] {
        self.units.units()
    }
}
