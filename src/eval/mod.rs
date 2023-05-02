mod builtin;

use std::{
    collections::HashMap,
    fmt::{Debug, Display},
    ops::{Add, Deref, DerefMut, Div, Mul, Sub},
    str::FromStr,
};

use itertools::Itertools;

use num_traits::{One, Zero};
use rug::{
    ops::{CompleteRound, Pow},
    Complete, Float, Integer,
};

use crate::{
    lexer::SourceRepr,
    model::{Prefix, Unit},
    parser::OperatorKind,
};

use self::builtin::{BuiltinFunction, COS, GCD, PRINT, READINT, SIN, TAN};

use super::parser::{
    Assign, Binary, Expr, FnCall, FnDecl, Item, Number, NumberValue, Program, Scope, Statement,
    ValueWithUnits,
};

// #[derive(Debug, Clone, Copy)]
// pub struct UnitWithPrefix {
//   prefix: Prefix,
//   unit: Unit
// }

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Units(HashMap<Unit, i64>);

impl Units {
    pub fn has_unit(&self, unit: &Unit) -> bool {
        if let Some(pow) = self.0.get(unit) {
            *pow != 0
        } else {
            false
        }
    }
}

impl Deref for Units {
    type Target = HashMap<Unit, i64>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for Units {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl Units {
    fn merge(&mut self, other: Units, negative: bool) {
        for (unit, mag) in other.0 {
            let mag = if negative { -mag } else { mag };

            let val = self.entry(unit).and_modify(|m| *m += mag).or_insert(mag);

            if *val == 0 {
                self.remove(&unit);
            }
        }
    }
}

// #[derive(Debug, Clone)]
// pub struct Value {
//     pub value: Decimal,
//     pub units: Units,
// }

// impl Value {
//     fn pow(self, other: Decimal) -> Self {
//         Self {
//             value: self.value.powd(other),
//             units: self.units,
//         }
//     }
// }

impl Mul for ValueWithUnits {
    type Output = Self;

    fn mul(self, other: Self) -> Self::Output {
        let mut units = self.units;
        units.merge(other.units, false);

        Self {
            value: self.value * other.value,
            units,
        }
    }
}

impl Mul<NumberValue> for ValueWithUnits {
    type Output = Self;

    fn mul(self, rhs: NumberValue) -> Self::Output {
        Self {
            value: self.value * rhs,
            units: self.units,
        }
    }
}

impl Div for ValueWithUnits {
    type Output = Self;

    fn div(self, other: Self) -> Self::Output {
        let mut units = self.units;
        units.merge(other.units, true);

        Self {
            value: self.value / other.value,
            units,
        }
    }
}

impl Div<NumberValue> for ValueWithUnits {
    type Output = Self;

    fn div(self, rhs: NumberValue) -> Self::Output {
        Self {
            value: self.value / rhs,
            units: self.units,
        }
    }
}

impl Add for ValueWithUnits {
    type Output = Option<Self>;

    fn add(self, rhs: Self) -> Self::Output {
        if self.units == rhs.units {
            Some(Self {
                value: self.value + rhs.value,
                units: self.units,
            })
        } else {
            None
        }
    }
}

impl Add<NumberValue> for ValueWithUnits {
    type Output = Self;

    fn add(self, rhs: NumberValue) -> Self::Output {
        Self {
            value: self.value + rhs,
            units: self.units,
        }
    }
}

impl Sub for ValueWithUnits {
    type Output = Option<Self>;

    fn sub(self, rhs: Self) -> Self::Output {
        if self.units == rhs.units {
            Some(Self {
                value: self.value - rhs.value,
                units: self.units,
            })
        } else {
            None
        }
    }
}

impl Sub<NumberValue> for ValueWithUnits {
    type Output = Self;

    fn sub(self, rhs: NumberValue) -> Self::Output {
        Self {
            value: self.value - rhs,
            units: self.units,
        }
    }
}

impl Pow<i32> for ValueWithUnits {
    type Output = Self;

    fn pow(self, rhs: i32) -> Self::Output {
        Self {
            value: self.value.pow(rhs),
            units: self.units,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Callable<'s> {
    User(&'s FnDecl<'s>),
    Builtin(&'static BuiltinFunction),
}

impl<'s> Callable<'s> {
    pub fn call(&self, args: &[ValueWithUnits], ctx: &mut Context) -> Option<ValueWithUnits> {
        match self {
            Callable::User(fun) => {
                if fun.params().len() != args.len() {
                    panic!()
                }

                let iter = fun.params().iter().map(|p| p.name()).zip(args);

                for (name, value) in iter {
                    ctx.set_var(name.to_string(), value.clone());
                }

                fun.scope.eval(ctx)
            }
            Callable::Builtin(builtin) => builtin.call(args, ctx),
        }
    }
}

#[derive(Debug)]
pub struct Context<'s> {
    fns: HashMap<String, Callable<'s>>,
    scopes: Vec<HashMap<String, ValueWithUnits>>,
}

impl<'s> Default for Context<'s> {
    fn default() -> Self {
        // We always have at least one scope, the global scope
        Self {
            fns: HashMap::new(),
            scopes: vec![HashMap::new()],
        }
    }
}

impl<'s> Context<'s> {
    fn enter_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn leave_scope(&mut self) {
        if self.scopes.len() > 1 {
            self.scopes.pop();
        }

        dbg!(&self.scopes);
    }

    fn fun(&self, query: &str) -> Option<Callable<'s>> {
        self.fns.get(query).copied()
    }

    fn var(&self, query: &str) -> Option<ValueWithUnits> {
        for scope in self.scopes.iter().rev() {
            if let Some(value) = scope.get(query) {
                return Some(value.clone());
            }
        }

        None
    }

    fn set_var(&mut self, id: String, val: ValueWithUnits) {
        let table = 'table: {
            for scope in self.scopes.iter_mut().rev() {
                if scope.contains_key(&id) {
                    break 'table scope;
                }
            }

            // `self.scopes` is never empty
            // because we always have at least the global scope
            self.scopes.last_mut().unwrap()
        };

        table.insert(id, val);
    }
}

pub trait Eval {
    type Result;

    fn eval(&self, ctx: &mut Context) -> Self::Result;
}

impl<'s> Eval for Assign<'s> {
    type Result = ();

    fn eval(&self, ctx: &mut Context) {
        let val = self.value.eval(ctx);
        ctx.set_var(self.target.name().to_string(), val);
    }
}

impl<'s> Eval for Binary<'s> {
    type Result = ValueWithUnits;

    fn eval(&self, ctx: &mut Context) -> Self::Result {
        let left = self.left.eval(ctx);
        let right = self.right.eval(ctx);

        dbg!(&left, &right, self.op());

        match self.op() {
            OperatorKind::Add => (left + right).expect("units didn't match"),
            OperatorKind::Mul => left * right,
            OperatorKind::Sub => (left - right).expect("units didn't match"),
            OperatorKind::Div => left / right,
            OperatorKind::Pow => {
                let right = match right.value {
                    NumberValue::Integer(i) => i,
                    _ => panic!(),
                };

                left.pow(right.to_i32().unwrap())
            }
        }
    }
}

impl<'s> Eval for FnCall<'s> {
    type Result = Option<ValueWithUnits>;

    fn eval(&self, ctx: &mut Context) -> Self::Result {
        let args = self
            .args()
            .iter()
            .map(|expr| (expr.eval(ctx)))
            .collect_vec();

        ctx.enter_scope();

        let fun = ctx.fun(self.ident.name()).unwrap();

        let result = fun.call(&args, ctx);

        ctx.leave_scope();

        result
    }
}

pub fn parse_integer_radix(repr: &str, radix: i32) -> Integer {
    match radix {
        2..=36 => Integer::parse_radix(repr, radix).unwrap().complete(),
        1 | 37.. => {
            let mut value = Integer::zero();
            let mut base = Integer::one();

            for c in repr.chars().rev() {
                let val = match c {
                    '_' => continue,
                    '0' => 0,
                    '1' => 1,
                    '2' => 2,
                    '3' => 3,
                    '4' => 4,
                    '5' => 5,
                    '6' => 6,
                    '7' => 7,
                    '8' => 8,
                    '9' => 9,
                    'a' | 'A' => 10,
                    'b' | 'B' => 11,
                    'c' | 'C' => 12,
                    'd' | 'D' => 13,
                    'e' | 'E' => 14,
                    'f' | 'F' => 15,
                    'g' | 'G' => 16,
                    'h' | 'H' => 17,
                    'i' | 'I' => 18,
                    'j' | 'J' => 19,
                    'k' | 'K' => 20,
                    'l' | 'L' => 21,
                    'm' | 'M' => 22,
                    'n' | 'N' => 23,
                    'o' | 'O' => 24,
                    'p' | 'P' => 25,
                    'q' | 'Q' => 26,
                    'r' | 'R' => 27,
                    's' | 'S' => 28,
                    't' | 'T' => 29,
                    'u' | 'U' => 30,
                    'v' | 'V' => 31,
                    'w' | 'W' => 32,
                    'x' | 'X' => 33,
                    'y' | 'Y' => 34,
                    'z' | 'Z' => 35,
                    _ => panic!(),
                };

                value += base.clone() * val;
                base *= radix;
            }

            value
        }
        _ => panic!(),
    }
}

impl<'s> Eval for Number<'s> {
    type Result = ValueWithUnits;

    fn eval(&self, _ctx: &mut Context) -> Self::Result {
        let base = if let Some(base) = self.base {
            base.base.get() as _
        } else {
            10
        };

        let repr = self.body.repr.repr;

        let mut value: NumberValue = if repr.contains('.') {
            Float::parse_radix(repr, base).unwrap().complete(200).into()
        } else {
            parse_integer_radix(repr, base).into()
        };

        if self.minus.is_some() {
            value = value * Integer::from(-1).into();
        }

        if let Some(science) = self.science {
            let mag = science.num.repr.parse().unwrap();
            let mut mag = NumberValue::magnitude(base as _, mag);

            if science.minus.is_some() {
                mag = mag * Integer::from(-1).into();
            }

            value = value * mag;
        }

        let mut units = Units::default();

        for unit in self.units() {
            let pow = if let Some(pow) = unit.pow {
                let Ok(exp) = pow.exp.repr.parse::<i64>() else {
                    panic!("failed to parse exponent")
                };

                if pow.minus.is_some() {
                    -exp
                } else {
                    exp
                }
            } else {
                1
            };

            let SourceRepr { repr, .. } = unit.unit;

            let unit = if repr == "kg" {
                Unit::Kilogram
            } else {
                let (prefix, rest) = Prefix::starts_with(repr);

                if let Ok(unit) = Unit::from_str(rest) {
                    value = value * NumberValue::magnitude(10, prefix.magnitude());

                    unit
                } else if let Ok(unit) = Unit::from_str(repr) {
                    unit
                } else {
                    panic!("couldn't parse unit; {repr}")
                }
            };

            units.entry(unit).and_modify(|x| *x += pow).or_insert(pow);
        }

        ValueWithUnits { value, units }
    }
}

impl<'s> Eval for Expr<'s> {
    type Result = ValueWithUnits;

    fn eval(&self, ctx: &mut Context) -> Self::Result {
        match self {
            Expr::Var(ident) => ctx.var(ident.name()).unwrap(),
            Expr::Number(num) => num.eval(ctx),
            Expr::Binary(binary) => binary.eval(ctx),
            Expr::FnCall(fun) => fun.eval(ctx).unwrap(),
        }
    }
}

impl<'s> Eval for Scope<'s> {
    type Result = Option<ValueWithUnits>;

    fn eval(&self, ctx: &mut Context) -> Self::Result {
        let mut val = None;
        for stmt in &self.stmts {
            val = stmt.eval(ctx);
        }

        val
    }
}

impl<'s> Eval for Statement<'s> {
    type Result = Option<ValueWithUnits>;

    fn eval(&self, ctx: &mut Context) -> Self::Result {
        match self {
            Statement::Expr(expr) => Some(expr.eval(ctx)),
            Statement::Assign(assign) => {
                assign.eval(ctx);
                None
            }
        }
    }
}

impl Display for ValueWithUnits {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut value = self.value.clone();

        let mut units: Vec<(Prefix, Unit, i64)> = self
            .units
            .0
            .iter()
            .map(|(unit, mag)| (Prefix::None, *unit, *mag))
            .collect_vec();

        if !units.is_empty() {
            loop {
                if value < Integer::one().into() {
                    let u = units
                        .iter_mut()
                        .find_or_first(|x| x.0.smaller().is_some() && x.2 > 0)
                        .unwrap();

                    dbg!(&u, &value);
                    let Some((pre, diff)) = u.0.smaller() else {
                        break;
                    };

                    value = value * NumberValue::magnitude(10, diff);
                    u.0 = pre;

                    continue;
                }

                if value > Integer::from(1000).into() {
                    let u = units
                        .iter_mut()
                        .find_or_first(|x| x.0.larger().is_some() && x.2 > 0)
                        .unwrap();

                    let (pre, diff) = u.0.larger().unwrap();

                    let mult = NumberValue::magnitude(10, diff.abs());

                    value = value / mult;
                    u.0 = pre;

                    continue;
                }

                break;
            }
        }

        write!(
            f,
            "{value} {}",
            units
                .into_iter()
                .sorted_by_key(|(_, _, x)| *x)
                .rev()
                .map(|(pre, u, mag)| if mag != 1 {
                    format!("{pre}{u}^{mag}")
                } else {
                    format!("{pre}{u}")
                })
                .join("*")
        )
    }
}

pub enum Error {
    IncompatibleTypes(Units, Units),
}

pub fn eval(prog: &Program) -> Option<ValueWithUnits> {
    let mut ctx = Context::default();

    for item in &prog.items {
        if let Item::FnDecl(fun) = item {
            ctx.fns.insert(fun.name().to_owned(), Callable::User(fun));
        }
    }

    // todo: make this better
    ctx.fns.insert("sin".to_string(), Callable::Builtin(&SIN));
    ctx.fns.insert("cos".to_string(), Callable::Builtin(&COS));
    ctx.fns.insert("tan".to_string(), Callable::Builtin(&TAN));
    ctx.fns.insert("gcd".to_string(), Callable::Builtin(&GCD));
    ctx.fns
        .insert("print".to_string(), Callable::Builtin(&PRINT));
    ctx.fns
        .insert("readint".to_string(), Callable::Builtin(&READINT));

    let mut val = None;

    for item in &prog.items {
        if let Item::Statement(stmt) = item {
            val = stmt.eval(&mut ctx);
        }
    }

    val
}
