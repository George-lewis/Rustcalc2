#![allow(dead_code)]

use std::fmt::Display;
use std::str::FromStr;
use std::{fmt::Debug, ops::Deref};

use std::collections::HashMap;

use bimap::BiMap;
use itertools::Itertools;
use lazy_static::lazy_static;
use pest::pratt_parser::PrattParser;
use pest::{
    iterators::{Pair, Pairs},
    Parser,
};
use pest_derive::Parser;
use rust_decimal::{prelude::FromPrimitive, Decimal, MathematicalOps};

lazy_static! {
    static ref PRATT: PrattParser<Rule> = {
        use pest::pratt_parser::{Assoc::*, Op};
        use Rule::*;

        PrattParser::new()
            .op(Op::infix(add, Left) | Op::infix(sub, Right))
            .op(Op::infix(mul, Left) | Op::infix(div, Left))
            .op(Op::infix(pow, Right))
    };
}

#[derive(Parser)]
#[grammar = "grammar.pest"]
struct MyParser;

pub trait Parse {
    fn parse(pair: Pair<Rule>) -> Self;
}

#[derive(Debug)]
pub enum Field {
    Integer,
    Real,
}

#[derive(Debug)]
pub struct Ident {
    pub name: String,
}

impl Parse for Ident {
    fn parse(pair: Pair<Rule>) -> Self {
        assert!(pair.as_rule() == Rule::ident);

        Self {
            name: pair.as_str().to_string(),
        }
    }
}

// #[derive(Debug)]
// pub struct VarRef {
//     ident: Ident,
// }

#[derive(Debug)]
pub struct FuncCall {
    pub ident: ParseNode<Ident>,
    pub args: ParseNode<ArgList>,
}

#[derive(Debug)]
pub struct UnitSignedInteger {
    value: i64,
}

impl Parse for UnitSignedInteger {
    fn parse(pair: Pair<Rule>) -> Self {
        let mut children = pair.children();
        dbg!(&children);

        let minus = if children.next_is(Rule::minus) {
            Some(ParseNode::<Minus>::from_pair(children.next().unwrap()))
        } else {
            None
        };

        let mut value = children.next().unwrap().as_str().parse().unwrap();

        if minus.is_some() {
            value *= -1;
        }

        Self { value }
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

impl OperatorKind {
    pub fn binding_power(&self) -> (u8, u8) {
        use OperatorKind::*;

        match self {
            Add | Sub => (5, 6),
            Mul | Div => (7, 8),
            Pow => todo!(),
        }
    }
}

#[derive(Debug)]
pub struct Operator {
    pub op: OperatorKind,
}

#[derive(Debug)]
pub struct BinOp {
    pub left: Box<ParseNode<Expr>>,
    pub right: Box<ParseNode<Expr>>,
    pub op: ParseNode<Operator>,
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

impl Parse for Prefix {
    fn parse(pair: Pair<Rule>) -> Self {
        match pair.child().unwrap().as_rule() {
            Rule::deca => Self::Deca,
            Rule::hecto => Self::Hecto,
            Rule::kilo => Self::Kilo,
            Rule::mega => Self::Mega,
            Rule::giga => Self::Giga,
            Rule::tera => Self::Tera,
            Rule::peta => Self::Peta,
            Rule::exa => Self::Exa,
            Rule::deci => Self::Deci,
            Rule::centi => Self::Centi,
            Rule::milli => Self::Milli,
            Rule::micro => Self::Micro,
            Rule::nano => Self::Nano,
            Rule::pico => Self::Pico,
            Rule::femto => Self::Femto,
            rule => panic!("{rule:?}"),
        }
    }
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
                dbg!(repr, s);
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

#[derive(Debug)]
pub struct UnitNode {
    unit: Unit,
}

impl Parse for UnitNode {
    fn parse(pair: Pair<Rule>) -> Self {
        let unit = Unit::parse(pair);

        Self { unit }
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

impl Parse for Unit {
    fn parse(pair: Pair<Rule>) -> Self {
        match pair.child().unwrap().as_rule() {
            Rule::second => Self::Second,
            Rule::meter => Self::Meter,
            Rule::gram => Self::Gram,
            Rule::ampere => Self::Ampere,
            Rule::kelvin => Self::Kelvin,
            Rule::mol => Self::Mol,
            Rule::candela => Self::Candela,
            Rule::radian => Self::Radian,
            Rule::hertz => Self::Hertz,
            Rule::newton => Self::Newton,
            Rule::pascal => Self::Pascal,
            Rule::joule => Self::Joule,
            Rule::watt => Self::Watt,
            Rule::volt => Self::Volt,
            Rule::celsius => Self::Celsius,
            Rule::minute => Self::Minute,
            Rule::hour => Self::Hour,
            Rule::day => Self::Day,
            Rule::degree => Self::Degree,
            Rule::litre => Self::Litre,
            rule => panic!("{rule:?}"),
        }
    }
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

            _ => return Err(())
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

#[derive(Debug)]
pub struct UnitUnit {
    pub prefix: Option<ParseNode<Prefix>>,
    pub unit: ParseNode<UnitNode>,
    pub exp: Option<ParseNode<UnitSignedInteger>>,
}

impl UnitUnit {
    pub fn exp(&self) -> i64 {
        self.exp.as_ref().map_or(1, |si| si.value)
    }

    pub fn unit(&self) -> Unit {
        self.unit.unit
    }
}

#[derive(Debug)]
pub struct NumberBase {
    base: u32,
}

#[derive(Debug)]
pub enum NumberBody {
    Integer(Decimal),
    Real(Decimal),
}

impl NumberBody {
    pub fn value(&self) -> &Decimal {
        match self {
            NumberBody::Integer(val) => val,
            NumberBody::Real(val) => val,
        }
    }

    pub fn field(&self) -> Field {
        match self {
            NumberBody::Integer(_) => Field::Integer,
            NumberBody::Real(_) => Field::Real,
        }
    }
}

#[derive(Debug)]
pub struct Science {
    magnitude: i64,
}

#[derive(Debug)]
pub struct Number {
    minus: Option<ParseNode<Minus>>,
    base: Option<ParseNode<NumberBase>>,
    body: ParseNode<NumberBody>,
    science: Option<ParseNode<Science>>,
    pub units: Vec<ParseNode<UnitUnit>>,

    pub value: Decimal,
}

#[derive(Debug)]
pub enum Expr {
    VarRef(Ident),
    BinOp(BinOp),
    FuncCall(FuncCall),
    Number(Box<Number>),
}

#[derive(Debug)]
pub struct Scope {
    pub stmts: Vec<ParseNode<Statement>>,
}

#[derive(Debug)]
pub struct FuncDecl {
    pub ident: ParseNode<Ident>,
    pub params: ParseNode<ParamList>,
    pub scope: ParseNode<Scope>,
}

pub enum Item {
    FuncDecl(FuncDecl),
    Statement(Statement),
}

impl Debug for Item {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Item::FuncDecl(funcdecl) => funcdecl.fmt(f),
            Item::Statement(stmt) => stmt.fmt(f),
        }
    }
}

#[derive(Debug)]
pub struct Program {
    pub children: Vec<ParseNode<Item>>,
}

#[derive(Debug)]
pub struct Assign {
    pub target: ParseNode<Ident>,
    pub value: ParseNode<Expr>,
}

#[derive(Debug)]
pub enum Statement {
    Expr(Expr),
    Assign(Assign),
}

pub struct SourceRepr {
    pub start: usize,
    pub end: usize,
    pub repr: String,
}

// #[derive(Debug)]
pub struct ParseNode<NodeTy> {
    pub repr: SourceRepr,
    pub inner: NodeTy,
}

impl<T: Debug> Debug for ParseNode<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.inner.fmt(f)
    }
}

impl<T: Parse> ParseNode<T> {
    fn from_pair(pair: Pair<Rule>) -> Self {
        let span = pair.as_span();
        Self {
            repr: SourceRepr {
                start: span.start(),
                end: span.end(),
                repr: pair.as_str().to_string(),
            },

            inner: T::parse(pair),
        }
    }
}

impl Parse for Operator {
    fn parse(pair: Pair<Rule>) -> Self {
        // let pair = pair.child().unwrap();

        let op = match pair.as_rule() {
            Rule::add => OperatorKind::Add,
            Rule::sub => OperatorKind::Sub,
            Rule::mul => OperatorKind::Mul,
            Rule::div => OperatorKind::Div,
            Rule::pow => OperatorKind::Pow,
            rule => panic!("{rule:?}"),
        };

        Self { op }
    }
}

// impl Parse for BinOp {
// fn parse(pair: Pair<Rule>) -> Self {
//     use Rule::*;

//     let x = PRATT
//         .map_primary(|prim| match prim.as_rule() {
//             operand => ParseNode::from_pair(pair),
//             _ => unreachable!()
//         })
//         // .map_prefix(|op, rhs| {})
//         // .map_postfix()
//         .map_infix(|left, op, right| {
//             Expr::BinOp(Self {
//                 left: Box::new(left),
//                 op: ParseNode::from_pair(op),
//                 right: Box::new(right)
//             })
//         })
//         .parse(pair.children());

// todo!()

// let mut children = pair.children();

// dbg!(&children);

// let left = ParseNode::from_pair(children.next().unwrap());
// let op = ParseNode::from_pair(children.next().unwrap());
// let right = ParseNode::from_pair(children.next().unwrap());

// let mut binop = Self {
//     left: Box::new(left),
//     right: Box::new(right),
//     op,
// };

// while children.next().is_some() {
//     let op = ParseNode::from_pair(children.next().unwrap());
//     let right = ParseNode::from_pair(children.next().unwrap());

//     binop = Self {
//         left: Box::new(Expr::BinOp(binop)),
//         right: Box::new(right),
//         op,
//     }
// }

// binop
// }
// }

impl Parse for NumberBase {
    fn parse(pair: Pair<Rule>) -> Self {
        let repr = pair.as_str();
        let base = repr[..repr.len() - 1].parse().unwrap();

        Self { base }
    }
}

#[derive(Debug)]
pub struct Minus;

impl Parse for Minus {
    fn parse(pair: Pair<Rule>) -> Self {
        Self
    }
}

// cant implement Parse because needs to know the base
impl NumberBody {
    fn parse(pair: Pair<Rule>, base: u32) -> Self {
        let child = pair.child().unwrap();

        // same for both integer and real
        let value = Decimal::from_str_radix(child.as_str(), base).unwrap();

        match child.as_rule() {
            Rule::integer | Rule::integer_no_base => Self::Integer(value),
            Rule::real | Rule::real_no_base => Self::Real(value),
            rule => panic!("{rule:?}"),
        }
    }
}

impl Parse for Science {
    fn parse(pair: Pair<Rule>) -> Self {
        let magnitude = pair.as_str()[1..].parse().unwrap();

        Self { magnitude }
    }
}

impl Parse for UnitUnit {
    fn parse(pair: Pair<Rule>) -> Self {
        let mut pairs = pair.children();

        let has_prefix = pairs.peek().map(|p| p.as_rule() == Rule::prefix).unwrap();

        let prefix = if has_prefix {
            Some(ParseNode::from_pair(pairs.next().unwrap()))
        } else {
            None
        };

        let unit = ParseNode::<UnitNode>::from_pair(pairs.next().unwrap());

        let exp = if pairs.next_is(Rule::signed_integer) {
            Some(ParseNode::<UnitSignedInteger>::from_pair(
                pairs.next().unwrap(),
            ))
        } else {
            None
        };

        let is_kilo = prefix
            .as_ref()
            .map_or(false, |pre| matches!(pre.inner, Prefix::Kilo));
        let is_gram = matches!(unit.inner.unit, Unit::Gram);

        // introducing... the only si base unit with a prefix
        if is_kilo && is_gram {
            Self {
                prefix: None,
                unit: ParseNode {
                    inner: UnitNode {
                        unit: Unit::Kilogram,
                    },
                    ..unit
                },
                exp,
            }
        } else {
            Self { prefix, unit, exp }
        }
    }
}

impl Parse for Number {
    fn parse(pair: Pair<Rule>) -> Self {
        let mut pairs = pair.children();

        let minus = if pairs.next_is(Rule::minus) {
            Some(ParseNode::<Minus>::from_pair(pairs.next().unwrap()))
        } else {
            None
        };

        let base = if pairs.next_is(Rule::number_base) {
            Some(ParseNode::<NumberBase>::from_pair(pairs.next().unwrap()))
        } else {
            None
        };

        let base_ = base.as_ref().map(|b| b.base).unwrap_or(10);

        let body = {
            // ignore `number_general` and `number_no_base` rules
            let pair = pairs.next().unwrap();
            let span = pair.as_span();

            ParseNode {
                repr: SourceRepr {
                    start: span.start(),
                    end: span.end(),
                    repr: pair.as_str().to_string(),
                },

                inner: NumberBody::parse(pair, base_),
            }
        };

        let science = if pairs
            .peek()
            .map_or(false, |p| p.as_rule() == Rule::scientific)
        {
            Some(ParseNode::<Science>::from_pair(pairs.next().unwrap()))
        } else {
            None
        };

        let units = parse_nodes(pairs);

        let mut value = *body.value();

        if let Some(science) = &science {
            let pow = Decimal::from_u32(base_).unwrap().powi(science.magnitude);
            value *= pow;
        }

        if minus.is_some() {
            value *= Decimal::from_i8(-1).unwrap();
        }

        Self {
            minus,
            base,
            body,
            science,
            units,
            value,
        }
    }
}

impl Parse for FuncCall {
    fn parse(pair: Pair<Rule>) -> Self {
        let mut pairs = pair.children();

        let ident = parse_next(&mut pairs);
        let args = parse_next(&mut pairs);

        Self { ident, args }
    }
}

impl Parse for Expr {
    fn parse(mut pair: Pair<Rule>) -> Self {
        if pair.as_rule() == Rule::expr {
            pair = pair.child().unwrap();
        }

        match pair.as_rule() {
            Rule::binary => {
                let x = PRATT
                    .map_primary(|prim| match prim.as_rule() {
                        Rule::operand => ParseNode::from_pair(prim),
                        rule => panic!("{rule:?}"),
                    })
                    // .map_prefix(|op, rhs| {})
                    // .map_postfix()
                    .map_infix(|left, op, right| ParseNode {
                        repr: SourceRepr {
                            start: left.repr.start,
                            end: right.repr.end,
                            repr: "".to_string(),
                        },

                        inner: Expr::BinOp(BinOp {
                            left: Box::new(left),
                            op: ParseNode::from_pair(op),
                            right: Box::new(right),
                        }),
                    })
                    .parse(pair.children());

                x.inner
            }
            Rule::operand => {
                let pair = pair.child().unwrap();

                match pair.as_rule() {
                    Rule::ident => Self::VarRef(Ident::parse(pair)),
                    Rule::number => Self::Number(Box::new(Number::parse(pair))),
                    Rule::funccall => Self::FuncCall(FuncCall::parse(pair)),
                    Rule::expr => Self::parse(pair),
                    rule => panic!("{rule:?}"),
                }
            }
            rule => panic!("{rule:?}"),
        }
    }
}

fn parse_next<T: Parse>(pairs: &mut Pairs<Rule>) -> ParseNode<T> {
    ParseNode::from_pair(pairs.next().unwrap())
}

pub trait PairExt<'s> {
    fn child(self) -> Option<Pair<'s, Rule>>;
    fn children(self) -> Pairs<'s, Rule>;
}

impl<'s> PairExt<'s> for Pair<'s, Rule> {
    fn child(self) -> Option<Pair<'s, Rule>> {
        self.children().next()
    }

    fn children(self) -> Pairs<'s, Rule> {
        self.into_inner()
    }
}

pub trait PairsExt<'s> {
    fn next_is(&self, rule: Rule) -> bool;
}

impl<'s> PairsExt<'s> for Pairs<'s, Rule> {
    fn next_is(&self, rule: Rule) -> bool {
        self.peek().as_ref().map_or(false, |p| p.as_rule() == rule)
    }
}

impl Parse for Assign {
    fn parse(pair: Pair<Rule>) -> Self {
        let mut pairs = pair.children();
        let target = parse_next(&mut pairs);
        let value = parse_next(&mut pairs);

        Self { target, value }
    }
}

impl Parse for Statement {
    fn parse(pair: Pair<Rule>) -> Self {
        let pair = pair.child().unwrap();
        match pair.as_rule() {
            Rule::expr => Statement::Expr(Expr::parse(pair)),
            Rule::assign => Statement::Assign(Assign::parse(pair)),
            rule => panic!("{:?}", rule),
        }
    }
}

impl Parse for Scope {
    fn parse(pair: Pair<Rule>) -> Self {
        let stmts = pair.children().map(ParseNode::from_pair).collect();

        Self { stmts }
    }
}

pub fn parse_nodes2<T: Parse>(pair: Pair<Rule>) -> Vec<ParseNode<T>> {
    parse_nodes(pair.into_inner())
}

pub fn parse_nodes<T: Parse>(pairs: Pairs<Rule>) -> Vec<ParseNode<T>> {
    pairs.map(|pair| ParseNode::from_pair(pair)).collect()
}

#[derive(Debug)]
pub struct ParamList {
    pub params: Vec<ParseNode<Ident>>,
}

impl Parse for ParamList {
    fn parse(pair: Pair<Rule>) -> Self {
        let params = parse_nodes2(pair);

        Self { params }
    }
}

#[derive(Debug)]
pub struct ArgList {
    pub args: Vec<ParseNode<Expr>>,
}

impl Parse for ArgList {
    fn parse(pair: Pair<Rule>) -> Self {
        let args = parse_nodes2(pair);

        Self { args }
    }
}

impl Parse for FuncDecl {
    fn parse(pair: Pair<Rule>) -> Self {
        let mut pairs = pair.children();

        let ident = parse_next(&mut pairs);
        let params = parse_next(&mut pairs);
        let scope = parse_next(&mut pairs);

        Self {
            ident,
            params,
            scope,
        }
    }
}

impl<T> Deref for ParseNode<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl Parse for Item {
    fn parse(pair: Pair<Rule>) -> Self {
        match pair.as_rule() {
            Rule::stmt => Self::Statement(Statement::parse(pair)),
            Rule::fndef => Self::FuncDecl(FuncDecl::parse(pair)),
            rule => panic!("No rule for {rule:?}"),
        }
    }
}

impl Parse for Program {
    fn parse(pair: Pair<Rule>) -> Self {
        let children = pair
            .children()
            .filter(|pair| pair.as_rule() != Rule::EOI)
            .map(ParseNode::from_pair)
            .collect();

        Self { children }
    }
}

pub fn parse(text: &str) -> Program {
    let mut res = MyParser::parse(Rule::program, text).unwrap();
    Program::parse(res.next().unwrap())
}
