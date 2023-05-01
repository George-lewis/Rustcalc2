use std::{
    collections::HashMap,
    fmt::{Debug, Display},
    ops::{Add, Deref, DerefMut, Div, Mul, Sub}, num::NonZeroU32,
};

use itertools::Itertools;

use num_traits::One;
use rug::{float::Constant, ops::{Pow, CompleteRound}, Float, Integer, Complete};

use crate::{parser::{OperatorKind}, model::{Unit, Prefix}};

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
            value: self.value * rhs,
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

type FuncType = fn(&[ValueWithUnits]) -> Option<ValueWithUnits>;

// #[derive(Debug)]
pub struct BuiltinFunction {
    pub name: &'static str,
    pub arity: usize,
    pub implementation: FuncType,
}

impl Debug for BuiltinFunction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BuiltinFunction")
            .field("name", &self.name)
            .field("arity", &self.arity)
            .field("implementation", &"[opaque]")
            .finish()
    }
}

impl BuiltinFunction {
    pub fn call(&self, args: &[ValueWithUnits]) -> Option<ValueWithUnits> {
        if args.len() != self.arity {
            return None;
        }

        let fun = self.implementation;

        fun(args)
    }
}

static SIN: BuiltinFunction = BuiltinFunction {
    name: "sin",
    arity: 1,
    implementation: |values| {
        let val = values.first().unwrap().clone();

        if val.units.len() > 1 {
            return None;
        }

        let value = if val.units.contains_key(&Unit::Radian) {
            val
        } else if val.units.contains_key(&Unit::Degree) || val.units.is_empty() {
            let pi = Float::with_val(200, Constant::Pi);
            val * NumberValue::from(pi) / NumberValue::from(Integer::from(180))
        } else {
            panic!();
        };

        let float = match value.value {
            NumberValue::Integer(i) => Float::with_val(200, i),
            NumberValue::Rational(r) => Float::with_val(200, r),
            NumberValue::Float(f) => f,
            NumberValue::Complex(_) => panic!(),
        };

        Some(ValueWithUnits {
            value: float.sin().into(),
            units: Units::default(),
        })
    },
};

static GCD: BuiltinFunction = BuiltinFunction {
    name: "gcd",
    arity: 2,
    implementation: |values| {
        let a = &values[0].value;
        let b = &values[1].value;

        let (a, b) = match (a, b) {
            (NumberValue::Integer(a), NumberValue::Integer(b)) => (a, b),
            _ => {
                println!("GCD only accepts integers");
                return Some(ValueWithUnits {
                    value: Integer::from(-1).into(),
                    units: Default::default(),
                });
            }
        };

        Some(ValueWithUnits {
            value: a.clone().gcd(b).into(),
            units: Units::default(),
        })
    },
};

#[derive(Debug, Clone, Copy)]
pub enum Callable<'s> {
    User(&'s FnDecl<'s>),
    Builtin(&'static BuiltinFunction),
}

impl<'s> Callable<'s> {
    pub fn call(&self, args: &[ValueWithUnits], ctx: &mut Context) -> Option<ValueWithUnits> {
        match self {
            Callable::User(fun) => {
                let iter = fun.params().iter().map(|p| p.name()).zip(args);

                for (name, value) in iter {
                    ctx.set_var(name.to_string(), value.clone());
                }

                fun.scope.eval(ctx)
            }
            Callable::Builtin(builtin) => builtin.call(args),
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

        dbg!(&left, &right);

        let out = match self.op() {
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
        };

        // dbg!(&out);

        // match &out.value {
        //     NumberValue::Rational(r) => {
        //         dbg!(r.is_integer());
        //     },
        //     _ => {}
        // }

        out
    }
}

impl<'s> Eval for FnCall<'s> {
    type Result = Option<ValueWithUnits>;

    fn eval(&self, ctx: &mut Context) -> Self::Result {
        let args = self.args().iter().map(|expr| (expr.eval(ctx))).collect_vec();

        ctx.enter_scope();

        let fun = ctx.fun(&self.ident.name()).unwrap();

        let result = fun.call(&args, ctx);

        ctx.leave_scope();

        result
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
            Float::parse_radix(repr, base)
                .unwrap()
                .complete(200)
                .into()
        } else {
            Integer::parse_radix(repr, base)
                .unwrap()
                .complete()
                .into()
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

        // self.units.u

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

        ValueWithUnits {
            value,
            units,
        }
    }
}

impl<'s> Eval for Expr<'s> {
    type Result = ValueWithUnits;

    fn eval(&self, ctx: &mut Context) -> Self::Result {
        match self {
            Expr::Var(ident) => ctx.var(&ident.name()).unwrap(),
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

// impl<T: Eval> Eval for ParseNode<T> {
//     type Result = T::Result;

//     fn eval(&self, ctx: &mut Context) -> Self::Result {
//         self.inner.eval(ctx)
//     }
// }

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

    ctx.fns.insert("sin".to_string(), Callable::Builtin(&SIN));
    ctx.fns.insert("gcd".to_string(), Callable::Builtin(&GCD));

    let mut val = None;

    for item in &prog.items {
        if let Item::Statement(stmt) = item {
            val = stmt.eval(&mut ctx);
        }
    }

    val
}
