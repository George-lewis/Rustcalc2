use core::panic;
use std::{
    borrow::Borrow,
    cmp::Ordering,
    fmt::{Debug, Display},
    num::NonZeroU32,
    ops::{Add, Div, Mul, Sub},
    str::FromStr,
};

use crate::lexer::{Matchable, SourceLocation, Symbol, Token, TokenInner, Tokens};

use num_traits::identities::One;

use itertools::Itertools;
use rug::{
    ops::{CompleteRound, Pow},
    Complete, Complex, Float, Integer, Rational,
};

use super::eval::Units;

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
        self.borrow() == tok.repr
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
                Some(Token { kind: Whitespace | Comment, .. }) => (),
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Prefix {
    None,

    Deca,
    Hecto,
    Kilo,
    Mega,
    Giga,
    Tera,
    Peta,
    Exa,

    Deci,
    Centi,
    Milli,
    Micro,
    Nano,
    Pico,
    Femto,
}

impl Prefix {
    pub fn magnitude(&self) -> i32 {
        match self {
            Prefix::None => 0,
            Prefix::Deca => 1,
            Prefix::Hecto => 2,
            Prefix::Kilo => 3,
            Prefix::Mega => 6,
            Prefix::Giga => 9,
            Prefix::Tera => 12,
            Prefix::Peta => 15,
            Prefix::Exa => 18,
            Prefix::Deci => -1,
            Prefix::Centi => -2,
            Prefix::Milli => -3,
            Prefix::Micro => -6,
            Prefix::Nano => -9,
            Prefix::Pico => -12,
            Prefix::Femto => -15,
        }
    }

    pub fn smaller(&self) -> Option<(Self, i32)> {
        let pre = match self {
            Prefix::None => Self::Deci,
            Prefix::Deca => Self::None,
            Prefix::Hecto => Self::Deca,
            Prefix::Kilo => Self::Hecto,
            Prefix::Mega => Self::Kilo,
            Prefix::Giga => Self::Mega,
            Prefix::Tera => Self::Giga,
            Prefix::Peta => Self::Tera,
            Prefix::Exa => Self::Exa,
            Prefix::Deci => Self::Centi,
            Prefix::Centi => Self::Milli,
            Prefix::Milli => Self::Micro,
            Prefix::Micro => Self::Nano,
            Prefix::Nano => Self::Pico,
            Prefix::Pico => Self::Femto,
            Prefix::Femto => return None,
        };

        let diff = self.magnitude() - pre.magnitude();

        Some((pre, diff))
    }

    pub fn larger(&self) -> Option<(Self, i32)> {
        let pre = match self {
            Prefix::None => Self::Deca,
            Prefix::Deca => Self::Hecto,
            Prefix::Hecto => Self::Kilo,
            Prefix::Kilo => Self::Mega,
            Prefix::Mega => Self::Giga,
            Prefix::Giga => Self::Tera,
            Prefix::Tera => Self::Peta,
            Prefix::Peta => Self::Exa,
            Prefix::Exa => return None,
            Prefix::Deci => Self::None,
            Prefix::Centi => Self::Deci,
            Prefix::Milli => Self::Centi,
            Prefix::Micro => Self::Milli,
            Prefix::Nano => Self::Micro,
            Prefix::Pico => Self::Nano,
            Prefix::Femto => Self::Pico,
        };

        let diff = self.magnitude() - pre.magnitude();

        Some((pre, diff))
    }

    pub fn iterator() -> impl Iterator<Item = Self> {
        use Prefix::*;

        [
            None, Deca, Hecto, Kilo, Mega, Giga, Tera, Peta, Exa, Deci, Centi, Milli, Micro, Nano,
            Pico, Femto,
        ]
        .iter()
        .copied()
    }

    pub fn repr(&self) -> &'static [&'static str] {
        use Prefix::*;

        match self {
            None => &[""],

            Deca => &["deca", "da"],
            Hecto => &["hecto", "h"],
            Kilo => &["kilo", "k"],
            Mega => &["mega", "M"],
            Giga => &["giga", "G"],
            Tera => &["tera", "T"],
            Peta => &["peta", "P"],
            Exa => &["exa", "E"],

            Deci => &["deci", "d"],
            Centi => &["centi", "c"],
            Milli => &["milli", "m"],
            Micro => &["micro"],
            Nano => &["nano", "n"],
            Pico => &["pico", "p"],
            Femto => &["femto", "f"],
        }
    }

    pub fn starts_with(s: &str) -> (Self, &str) {
        for prefix in Self::iterator() {
            if prefix == Self::None {
                continue;
            }

            for repr in prefix.repr() {
                if let Some(rest) = s.strip_prefix(repr) {
                    return (prefix, rest);
                }
            }
        }

        (Prefix::None, s)
    }
}

impl FromStr for Prefix {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "deca" | "da" => Prefix::Deca,
            "hecto" | "h" => Prefix::Hecto,
            "kilo" | "k" => Prefix::Kilo,
            "mega" | "M" => Prefix::Mega,
            "giga" | "G" => Prefix::Giga,
            "tera" | "T" => Prefix::Tera,
            "peta" | "P" => Prefix::Peta,
            "exa" | "E" => Prefix::Exa,

            "deci" | "d" => Prefix::Deci,
            "centi" | "c" => Prefix::Centi,
            "milli" | "m" => Prefix::Milli,
            "micro" => Prefix::Micro,
            "nano" | "n" => Prefix::Nano,
            "pico" | "p" => Prefix::Pico,
            "femto" | "f" => Prefix::Femto,

            _ => return Err(()),
        })
    }
}

impl Display for Prefix {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let prefix = match self {
            Prefix::None => "",
            Prefix::Deca => "da",
            Prefix::Hecto => "h",
            Prefix::Kilo => "k",
            Prefix::Mega => "M",
            Prefix::Giga => "G",
            Prefix::Tera => "T",
            Prefix::Peta => "P",
            Prefix::Exa => "E",
            Prefix::Deci => "d",
            Prefix::Centi => "c",
            Prefix::Milli => "m",
            Prefix::Micro => "μ",
            Prefix::Nano => "n",
            Prefix::Pico => "p",
            Prefix::Femto => "f",
        };

        write!(f, "{}", prefix)
    }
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

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Eq, Ord, Hash)]
pub enum Unit {
    Second,
    Meter,
    Kilogram,
    Gram,
    Ampere,
    Kelvin,
    Mol,
    Candela,
    Radian,
    Hertz,
    Newton,
    Pascal,
    Joule,
    Watt,
    Volt,
    Celsius,
    Minute,
    Hour,
    Day,
    Degree,
    Litre,
}

impl FromStr for Unit {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        use Unit::*;

        let unit = match s {
            "seconds" | "s" => Second,
            "meters" | "m" => Meter,
            "grams" | "g" => Gram,
            "amperes" | "amps" | "A" => Ampere,
            "kelvin" | "K" => Kelvin,
            "mols" => Mol,
            "candelas" | "cd" => Candela,

            "radians" | "rad" => Radian,
            "hertz" | "Hz" => Hertz,
            "newton" | "N" => Newton,
            "pascals" | "Pa" => Pascal,
            "joules" | "J" => Joule,
            "watts" | "W" => Watt,
            "volts" | "V" => Volt,

            "celscius" | "C" => Celsius,

            "minutes" | "min" => Minute,
            "hours" | "h" => Hour,
            "days" | "d" => Day,

            "degrees" | "deg" => Degree,

            "liter" | "litre" | "L" => Litre,

            _ => return Err(()),
        };

        Ok(unit)
    }
}

impl Display for Unit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Unit::Second => "s",
            Unit::Meter => "m",
            Unit::Kilogram => "Kg",
            Unit::Gram => "g",
            Unit::Ampere => "A",
            Unit::Kelvin => "K",
            Unit::Mol => "mol",
            Unit::Candela => "cd",
            Unit::Radian => "rad",
            Unit::Hertz => "Hz",
            Unit::Newton => "N",
            Unit::Pascal => "Pa",
            Unit::Joule => "J",
            Unit::Watt => "W",
            Unit::Volt => "V",
            Unit::Celsius => "C",
            Unit::Minute => "m",
            Unit::Hour => "h",
            Unit::Day => "d",
            Unit::Degree => "deg",
            Unit::Litre => "L",
        };

        write!(f, "{}", s)
    }
}

#[derive(Debug)]
pub enum Derivation {
    Irreducible,
    Derivation(&'static [(Unit, i64)]),
}

impl Unit {
    pub fn derivation(&self) -> Derivation {
        match self {
            Unit::Second => Derivation::Irreducible,
            Unit::Meter => Derivation::Irreducible,
            Unit::Kilogram => Derivation::Irreducible,
            Unit::Gram => Derivation::Irreducible,
            Unit::Ampere => Derivation::Irreducible,
            Unit::Kelvin => Derivation::Irreducible,
            Unit::Mol => Derivation::Irreducible,
            Unit::Candela => Derivation::Irreducible,

            Unit::Radian => Derivation::Irreducible,
            Unit::Hertz => Derivation::Derivation(&[(Unit::Second, -1)]),
            Unit::Newton => {
                Derivation::Derivation(&[(Unit::Kilogram, 1), (Unit::Meter, 1), (Unit::Second, -2)])
            }
            Unit::Pascal => Derivation::Derivation(&[
                (Unit::Kilogram, 1),
                (Unit::Meter, -1),
                (Unit::Second, -2),
            ]),
            Unit::Joule => {
                Derivation::Derivation(&[(Unit::Kilogram, 1), (Unit::Meter, 2), (Unit::Second, -2)])
            }
            Unit::Watt => {
                Derivation::Derivation(&[(Unit::Kilogram, 1), (Unit::Meter, 2), (Unit::Second, -3)])
            }
            Unit::Volt => Derivation::Derivation(&[
                (Unit::Kilogram, 1),
                (Unit::Meter, 2),
                (Unit::Second, -3),
                (Unit::Ampere, -1),
            ]),
            Unit::Celsius => Derivation::Irreducible,
            Unit::Minute => Derivation::Irreducible,
            Unit::Hour => Derivation::Irreducible,
            Unit::Day => Derivation::Irreducible,
            Unit::Degree => Derivation::Irreducible,
            Unit::Litre => Derivation::Irreducible,
        }
    }
}
#[derive(Debug, Clone)]
pub struct Ident {
    pub loc: SourceLocation,
    pub name: String,
}

#[derive(Debug)]
pub struct Scope {
    pub stmts: Vec<Statement>,
}

#[derive(Debug)]
pub struct FnDecl {
    pub fn_keyword: SourceLocation,

    pub ident: Ident,
    pub params: Vec<Ident>,
    pub scope: Scope,
}

impl FnDecl {
    pub fn name(&self) -> &str {
        &self.ident.name
    }
}

#[derive(Debug, Clone)]
pub struct Operator {
    loc: SourceLocation,

    op: OperatorKind,
}

#[derive(Debug, Clone)]
pub struct Binary {
    pub left: Box<Expr>,
    pub right: Box<Expr>,
    pub op: Operator,
}

impl Binary {
    pub fn op(&self) -> OperatorKind {
        self.op.op
    }
}

#[derive(Debug, Clone)]
pub struct FnCall {
    pub lparen: SourceLocation,
    pub rparen: SourceLocation,

    pub ident: Ident,
    pub args: Vec<Expr>,
}

#[derive(Debug, Clone)]
pub enum Expr {
    Var(Ident),
    Number(Number),
    Binary(Binary),
    FnCall(FnCall),
}

#[derive(Debug)]
pub enum Statement {
    Assign(Assign),
    Expr(Expr),
}

#[derive(Debug)]
pub enum Item {
    FnDecl(FnDecl),
    Statement(Statement),
}

#[derive(Debug)]
pub struct Program {
    pub items: Vec<Item>,
}

#[derive(Debug)]
pub enum ParseError {
    None
}

pub trait Ast: Sized {
    fn parse(tokens: &mut Tokens<TokenInner>) -> Result<Self, ParseError>;
}

#[derive(Debug)]
pub struct Assign {
    pub eq: SourceLocation,

    pub target: Ident,
    pub value: Expr,
}

impl Ast for Operator {
    fn parse(tokens: &mut Tokens<TokenInner>) -> Result<Self, ParseError> {
        let Some(tok) = tokens.peek() else {
            return Err(ParseError::None)
        };

        let Ok(op) = OperatorKind::from_str(tok.repr) else {
            return Err(ParseError::None)
        };

        Ok(Self { loc: tok.loc, op })
    }
}

impl Ast for FnCall {
    fn parse(tokens: &mut Tokens<TokenInner>) -> Result<Self, ParseError> {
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

        let mut args = Vec::new();

        let rparen = if tokens.expect(")") {
            next!(tokens)
        } else {
            loop {
                println!("parse argument expr");
                dbg!(&tokens);
                let ident = Expr::parse(tokens)?;

                args.push(ident);

                tokens.consume_ws_lf();

                dbg!(&tokens.peek());

                match tokens.peek() {
                    Some(Token { repr: ",", .. }) => {
                        next!(tokens);
                    }
                    Some(Token { repr: ")", .. }) => break next!(tokens),
                    tok => panic!("expected param name followed by comma or right paren: {tok:?}"),
                }

                tokens.consume_ws_lf();
            }
        };

        let call = Self {
            ident,
            args,
            lparen: lparen.loc,
            rparen: rparen.loc,
        };

        Ok(call)
    }
}

// https://chidiwilliams.com/post/on-recursive-descent-and-pratt-parsing/
// https://matklad.github.io/2020/04/13/simple-but-powerful-pratt-parsing.html
// https://en.wikipedia.org/wiki/Operator-precedence_parser
impl Expr {
    fn parse_operand(tokens: &mut Tokens<TokenInner>) -> Result<Self, ParseError> {
        tokens.consume_ws();

        let Some(peek) = tokens.peek() else {
            panic!()
        };

        let val = match peek {
            Token { kind: TokenInner::Ident, .. } => {
                tokens.consume_ws();

                match tokens.peek_nth(1) {
                    Some(Token { repr: "(", .. }) => Self::FnCall(FnCall::parse(tokens)?),
                    _ => Self::Var(Ident::parse(tokens)?),
                    // None => panic!("end of input?")
                }
            },
            Token { kind: TokenInner::Number, .. } | Token { repr: "-", .. } => {
                Self::Number(Number::parse(tokens)?)
            },
            Token { repr: "(", .. } => {
                tokens.next();
                let expr = Self::parse(tokens)?;

                if tokens.expect(")") {
                    tokens.next();
                } else {
                    panic!("unbalanced")
                };

                expr
            }
            _ => return Err(ParseError::None)
        };

        // let val = if tokens.expect(TokenInner::Ident) {
        //     tokens.consume_ws();

        //     if tokens.expect_nth_no_ws(1, "(") {
        //         Self::FnCall(FnCall::parse(tokens)?)
        //     } else {
        //         Self::Var(Ident::parse(tokens)?)
        //     }
        // } else if tokens.expect(TokenInner::Number) || tokens.expect("-") {
        //     Self::Number(Number::parse(tokens)?)
        // } else if tokens.consume("(") {
        //     println!("SUB EXPR");
        //     let x = Self::parse(tokens);

        //     if !tokens.consume(")") {
        //         panic!("unbalanced");
        //     }

        //     x?
        // } else {
        //     return Err(ParseError::None);
        // };

        Ok(val)
    }

    fn parse_add_sub(tokens: &mut Tokens<TokenInner>) -> Result<Self, ParseError> {
        let mut a = Self::parse_mul_div(tokens)?;

        loop {
            tokens.consume_ws();

            let Some(peek) = tokens.peek() else {
                break
            };

            let op = match peek.repr {
                "+" | "plus" | "add" => OperatorKind::Add,
                "-" | "sub" | "minus" => OperatorKind::Sub,
                _ => break,
            };

            let op = Operator {
                loc: next!(tokens).loc,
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

    fn parse_mul_div(tokens: &mut Tokens<TokenInner>) -> Result<Self, ParseError> {
        let mut a = Self::parse_operand(tokens)?;

        loop {
            tokens.consume_ws();

            let Some(peek) = tokens.peek() else {
                break
            };

            let op = match peek.repr {
                "*" | "times" | "multiply" | "mul" => OperatorKind::Mul,
                "/" | "divide" | "div" | "over" => OperatorKind::Div,
                _ => break,
            };

            let op = {
                let tok = next!(tokens);

                Operator { loc: tok.loc, op }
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

    // fn parse_binop(tokens: &mut Tokens, min: u8) -> Result<Expr, ParseError> {
    //     let a = Self::parse_operand(tokens)?;

    //     let mut bin: Option<Binary> = None;

    //     loop {
    //         tokens.consume_ws();

    //         let Some(peek) = tokens.peek() else {
    //             return Ok(a)
    //         };

    //         let Ok(op) = OperatorKind::from_str(peek.repr) else {
    //             return Ok(a)
    //         };

    //         let (lpow, rpow) = op.binding_power();

    //         if lpow < min {
    //             return Ok(a);
    //         }

    //         let op = Operator { loc: peek.loc, op };

    //         tokens.next();

    //         tokens.consume_ws();

    //         let b = Self::parse_binop(tokens, rpow)?;

    //         if let Some(bx) = bin {
    //             bin = Some(Binary {
    //                 left: Box::new(Expr::Binary(bx)),
    //                 right: Box::new(b),
    //                 op,
    //             })
    //         } else {
    //             bin = Some(Binary {
    //                 left: Box::new(a.clone()),
    //                 right: Box::new(b),
    //                 op,
    //             });
    //         }
    //     }

    //     Ok(Expr::Binary(bin.unwrap()))
    // }
}

impl Ast for Expr {
    fn parse(tokens: &mut Tokens<TokenInner>) -> Result<Self, ParseError> {
        dbg!("parse expr!", &tokens.peek());
        Self::parse_add_sub(tokens)
    }
}

impl Ast for Assign {
    fn parse(tokens: &mut Tokens<TokenInner>) -> Result<Self, ParseError> {
        let target = if tokens.expect(TokenInner::Ident) {
            Ident::parse(tokens)?
        } else {
            panic!("expected identifier")
        };

        tokens.consume_ws();

        let eq = if tokens.expect("=") {
            next!(tokens)
        } else {
            panic!("missing =")
        };

        tokens.consume_ws();

        let value = Expr::parse(tokens)?;

        let assign = Self {
            eq: eq.loc,
            target,
            value,
        };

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

    let number = if matches!(tokens.peek(), Some(Token { kind: TokenInner::Number | TokenInner::Ident, .. })) {
        peek!(tokens)
    } else {
        panic!()
    };

    let Some(pos) = number.repr.find(|c| !digits.contains(&c)) else {
        return next!(tokens);
    };

    let loc = number.loc;
    let repr = number.repr;

    let a = Token {
        loc: SourceLocation {
            line: loc.line,
            col: loc.col,
            start: loc.start,
            end: loc.start + pos,
        },
        repr: &repr[..pos],
        kind: TokenInner::Number,
    };

    let b = Token {
        loc: SourceLocation {
            line: loc.line,
            col: loc.col,
            start: loc.start + pos,
            end: loc.end,
        },
        repr: &repr[pos..],
        kind: TokenInner::Ident,
    };

    tokens.replace(&[b]);

    a
}

impl Ast for NumberBase {
    fn parse(tokens: &mut Tokens<TokenInner>) -> Result<Self, ParseError> {
        let Token {
            loc: num_loc, repr, ..
        } = next!(tokens);
        let Token {
            loc: apostrophe_loc,
            ..
        } = next!(tokens);

        let base = repr.parse().unwrap();

        let base = Self {
            apostrophe_loc,
            num_loc,
            base,
        };

        Ok(base)
    }
}

impl Ast for Scientific {
    fn parse(tokens: &mut Tokens<TokenInner>) -> Result<Self, ParseError> {
        let quote = next!(tokens);

        let minus = if tokens.expect("-") {
            Some(next!(tokens))
        } else {
            None
        };

        let science = if tokens.expect(TokenInner::Number) {
            split_number_base(tokens, NonZeroU32::new(10).unwrap())
        } else {
            panic!()
        };

        let magnitude = {
            let parse: i32 = science.repr.parse().unwrap();

            if minus.is_some() {
                -parse
            } else {
                parse
            }
        };

        // let base = base.as_ref().map_or(10, |b| b.base.get());
        // value = value * NumberValue::magnitude(base, magnitude);

        let science = Scientific {
            minus_loc: minus.map(|t| t.loc),
            quote_loc: quote.loc,
            num_loc: science.loc,
            magnitude,
        };

        Ok(science)
    }
}

static BASE_10: NonZeroU32 = unsafe { NonZeroU32::new_unchecked(10) };

impl Ast for Number {
    fn parse(tokens: &mut Tokens<TokenInner>) -> Result<Self, ParseError> {
        let minus = if tokens.expect("-") {
            Some(next!(tokens).loc)
        } else {
            None
        };

        let base = if tokens
            .matches(&[&TokenInner::Number, &"'"])
        {
            Some(NumberBase::parse(tokens)?)
        } else {
            None
        };

        let base_val = base.as_ref().map(|b| b.base).unwrap_or(BASE_10);

        let body = split_number_base(tokens, base_val);

        dbg!("post split", &tokens);

        let base_basic = base_val.get();
        let mut value: NumberValue = if body.repr.contains('.') {
            Float::parse_radix(body.repr, base_basic as _)
                .unwrap()
                .complete(200)
                .into()
        } else {
            Integer::parse_radix(body.repr, base_basic as _)
                .unwrap()
                .complete()
                .into()
        };

        if minus.is_some() {
            value = value * Integer::from(-1).into();
        }

        let science = if tokens.expect("\"") {
            Some(Scientific::parse(tokens)?)
        } else {
            None
        };

        tokens.consume_ws();

        let mut units = Units::default();
        let mut unit_tokens = Vec::new();

        loop {
            // dbg!(peek!(tokens));
            let Token {
                loc: unit_loc,
                repr: unit_repr,
                ..
            } = 
            
            // if let Some(after) = after.take() {
            //     after
            // } else {
                {
                if !tokens.expect(TokenInner::Ident) {
                    break;
                }

                next!(tokens)
            };
            // };

            let (prefix, unit) = if unit_repr == "kg" {
                (Prefix::None, Unit::Kilogram)
            } else {
                let (prefix, rest) = Prefix::starts_with(unit_repr);

                if let Ok(unit) = Unit::from_str(rest) {
                    (prefix, unit)
                } else {
                    (Prefix::None, Unit::from_str(unit_repr).unwrap())
                }
            };

            let (pow_token, pow, _hat, _neg) = if tokens.expect("^") {
                let hat = tokens.next();
                
                let (neg, mult) = if tokens.expect("-") {
                    (tokens.next(), -1)
                } else {
                    (None, 1)
                };

                let pow_token = next!(tokens);
                let pow: i64 = pow_token.repr.parse().unwrap();

                (Some(pow_token), pow * mult, hat, neg)
            } else {
                (None, 1, None, None)
            };

            let mag = prefix.magnitude();

            let mult = match mag.cmp(&0) {
                Ordering::Equal => Integer::one().into(),
                Ordering::Greater => Integer::from(10).pow(mag as u32).into(),
                Ordering::Less => Float::with_val(200, 10).pow(mag).into(),
            };

            value = value * mult;

            unit_tokens.push(SourceLocation {
                line: unit_loc.line,
                col: unit_loc.col,
                start: unit_loc.start,
                end: if let Some(tok) = pow_token {
                    tok.loc.end
                } else {
                    unit_loc.end
                },
            });

            units.entry(unit).and_modify(|x| *x += pow).or_insert(pow);

            if !tokens.expect("'") {
                break;
            }

            // consume '
            tokens.next();
        }

        Ok(Self {
            minus,
            base,
            body: NumberBody { loc: body.loc },
            science,
            units: unit_tokens,
            value: ValueWithUnits { value, units },
        })
    }
}

impl Ast for Statement {
    fn parse(tokens: &mut Tokens<TokenInner>) -> Result<Self, ParseError> {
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

impl Ast for Ident {
    fn parse(tokens: &mut Tokens<TokenInner>) -> Result<Self, ParseError> {
        let Token { loc, repr, .. } = next!(tokens);

        let ident = Self {
            loc,
            name: repr.to_owned(),
        };

        Ok(ident)
    }
}

impl Ast for Scope {
    fn parse(tokens: &mut Tokens<TokenInner>) -> Result<Self, ParseError> {
        let mut stmts = Vec::new();
        'outer: loop {
            stmts.push(Statement::parse(tokens)?);

            tokens.consume_ws();

            if !tokens.expect(TokenInner::Newline) {
                break;
            }

            let mut saw_newline = false;
            loop {
                match tokens.peek() {
                    Some(Token {
                        kind: TokenInner::Whitespace,
                        ..
                    }) => {
                        next!(tokens);
                    }
                    Some(Token {
                        kind: TokenInner::Newline,
                        ..
                    }) => {
                        saw_newline = true;
                        next!(tokens);
                    }
                    Some(Token { repr: "}", .. }) => break 'outer,
                    Some(_) => break,
                    None => panic!("unexpected end of scope (missing '}}')"),
                }
            }

            if !saw_newline {
                panic!("statements must be newline-delimited");
            }
        }

        Ok(Self { stmts })
    }
}

impl Ast for FnDecl {
    fn parse(tokens: &mut Tokens<TokenInner>) -> Result<Self, ParseError> {
        // discard "fn" token
        
        let fn_tok = if tokens.expect("fn") {
            next!(tokens)
        } else {
            panic!()
        };

        tokens.consume_ws();

        let ident = if tokens.expect(TokenInner::Ident) {
            Ident::parse(tokens)?
        } else {
            panic!("expected fn name")
        };

        tokens.consume_ws();

        if !tokens.consume("(") {
            panic!("expected left paren");
        }

        tokens.consume_ws_lf();

        let mut params = Vec::new();

        if !tokens.consume(")") {
            loop {
                tokens.consume_ws_lf();

                let ident = if tokens.expect(TokenInner::Ident) {
                    Ident::parse(tokens)?
                } else {
                    panic!("expected param name")
                };

                params.push(ident);

                tokens.consume_ws();

                match tokens.next() {
                    Some(Token { repr: ",", .. }) => (),
                    Some(Token { repr: ")", .. }) => break,
                    tok => panic!("expected param name followed by comma or right paren: {tok:?}"),
                }
            }
        }

        tokens.consume_ws_lf();

        if !tokens.consume("{") {
            panic!("expected start of scope, {:?}", peek!(tokens));
        }

        dbg!("start scope");

        tokens.consume_ws_lf();
        let scope = Scope::parse(tokens)?;
        tokens.consume_ws_lf();

        dbg!(&tokens);

        if !tokens.consume("}") {
            panic!("expected right brace")
        }

        Ok(Self {
            fn_keyword: fn_tok.loc,

            ident,
            params,
            scope,
        })
    }
}

impl Ast for Program {
    fn parse(tokens: &mut Tokens<TokenInner>) -> Result<Self, ParseError> {
        use Symbol::*;
        use TokenInner::*;

        let mut items = Vec::new();

        while let Some(tok) = tokens.peek() {
            dbg!("begin item!!");

            let item = match tok.kind {
                Ident if tok.repr == "fn" => Item::FnDecl(FnDecl::parse(tokens)?),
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

pub fn parse(tokens: &mut Tokens<TokenInner>) -> Result<Program, ParseError> {
    Program::parse(tokens)
}

#[derive(Debug, Clone)]
pub struct NumberBase {
    apostrophe_loc: SourceLocation,
    num_loc: SourceLocation,

    base: NonZeroU32,
}

#[derive(Debug, Clone)]
pub struct NumberBody {
    loc: SourceLocation,
}

#[derive(Debug, Clone)]
pub struct Scientific {
    minus_loc: Option<SourceLocation>,
    quote_loc: SourceLocation,
    num_loc: SourceLocation,

    magnitude: i32,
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
}

#[derive(Debug, Clone)]
pub struct Number {
    minus: Option<SourceLocation>,
    base: Option<NumberBase>,
    body: NumberBody,
    science: Option<Scientific>,
    units: Vec<SourceLocation>,

    pub value: ValueWithUnits,
}
