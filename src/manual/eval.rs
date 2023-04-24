use std::{
    collections::HashMap,
    fmt::{Debug, Display},
    ops::{Add, AddAssign, Deref, DerefMut, Div, Mul, Sub},
};

use itertools::Itertools;
use lazy_static::lazy_static;
use rug::{float::Constant, Float, Integer, ops::Pow};
use rust_decimal::{
    prelude::{FromPrimitive, One, Signed, Zero},
    Decimal, MathematicalOps,
};

use crate::parser::{OperatorKind, Prefix, Unit};

use super::parser::{
    Binary, Expr, FnDecl, Item, Number, NumberValue, Program, Scope, Statement, ValueWithUnits, Assign, FnCall,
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
            dbg!(&self.units, &rhs.units);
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

#[derive(Debug, Clone, Copy, Default, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct ScopeID(usize);

impl ScopeID {
    pub fn next(&self) -> Self {
        Self(self.0 + 1)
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

        Some(value)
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
            _ => return None,
        };

        Some(ValueWithUnits {
            value: a.clone().gcd(b).into(),
            units: Units::default(),
        })
    },
};

#[derive(Debug, Clone, Copy)]
pub enum Callable<'s> {
    User(&'s FnDecl),
    Builtin(&'static BuiltinFunction),
}

impl<'s> Callable<'s> {
    pub fn call(&self, args: &[ValueWithUnits], ctx: &mut Context) -> Option<ValueWithUnits> {
        match self {
            Callable::User(fun) => {
                let params = fun.params.iter().map(|param| param.name.clone()).collect_vec();

                for (name, value) in params.iter().zip(args) {
                    dbg!("setting param", name, &value);
                    ctx.set_var(name, value.clone());
                }

                // let fun = ctx.fns.get(&self.ident.name).unwrap();

                fun.scope.eval(ctx)
            }
            Callable::Builtin(builtin) => builtin.call(args),
        }
    }
}

#[derive(Debug, Default)]
pub struct Context<'s> {
    fns: HashMap<String, Callable<'s>>,
    globals: HashMap<String, ValueWithUnits>,
    vars: HashMap<ScopeID, HashMap<String, ValueWithUnits>>,

    scopes: Vec<ScopeID>,

    scope_id: ScopeID,
}

impl<'s> Context<'s> {
    fn enter_scope(&mut self) {
        self.vars.insert(self.scope_id, Default::default());
        self.scopes.push(self.scope_id);

        self.scope_id = self.scope_id.next();
    }

    fn leave_scope(&mut self) {
        if let Some(id) = self.scopes.pop() {
            self.vars.remove(&id);
        }
    }

    fn fun(&self, query: &str) -> Option<Callable<'s>> {
        self.fns.get(query).copied()
    }

    fn var(&self, query: &str) -> Option<ValueWithUnits> {
        for id in self.scopes.iter().rev() {
            let vars = self.vars.get(id).unwrap();

            dbg!("check table for scope", id, &vars, query);

            if vars.contains_key(query) {
                return vars.get(query).cloned();
            }
        }

        self.globals.get(query).cloned()
    }

    fn set_var(&mut self, id: &str, val: ValueWithUnits) {
        let table = if let Some(scope) = self.scopes.last() {
            self.vars.get_mut(scope).unwrap()
        } else {
            &mut self.globals
        };

        table.insert(id.to_string(), val);
    }
}

pub trait Eval {
    type Result;

    fn eval(&self, ctx: &mut Context) -> Self::Result;
}

impl Eval for Assign {
    type Result = ();

    fn eval(&self, ctx: &mut Context) {
        let val = self.value.eval(ctx);
        ctx.set_var(&self.target.name, val);
    }
}

impl Eval for Binary {
    type Result = ValueWithUnits;

    fn eval(&self, ctx: &mut Context) -> Self::Result {
        let left = self.left.eval(ctx);
        let right = self.right.eval(ctx);

        match self.op() {
            OperatorKind::Add => (left + right).expect("units didn't match"),
            OperatorKind::Mul => left * right,
            OperatorKind::Sub => (left - right).expect("units didn't match"),
            OperatorKind::Div => left / right,
            OperatorKind::Pow => {
                let right = match right.value {
                    NumberValue::Integer(i) => i,
                    _ => panic!()
                };

                left.pow(right.to_i32().unwrap())
            },
        }
    }
}

impl Eval for FnCall {
    type Result = Option<ValueWithUnits>;

    fn eval(&self, ctx: &mut Context) -> Self::Result {
        let args = self
            .args
            .iter()
            .map(|expr| (expr.eval(ctx)))
            .collect_vec();

        ctx.enter_scope();

        let fun = ctx.fun(&self.ident.name).unwrap();

        let result = fun.call(&args, ctx);

        ctx.leave_scope();

        result
    }
}

impl Eval for Number {
    type Result = ValueWithUnits;

    fn eval(&self, ctx: &mut Context) -> Self::Result {
        self.value.clone()
        // let mut units = Units::default();
        // for (&unit, &exp) in self.value.units.deref() {
        //     // if let Some(prefix) = &unit.prefix {
        //     //     value = value * NumberValue::magnitude(10, prefix)
        //     // }

        //     // match unit.unit().derivation() {
        //     // crate::parser::Derivation::Irreducible => {
        //     units
        //         .entry(unit)
        //         .and_modify(|a| *a += exp)
        //         .or_insert(exp);
        //     // },
        //     //     crate::parser::Derivation::Derivation(d) => {
        //     //         for &(u, x) in d {
        //     //             units.entry(u).and_modify(|a| *a += x).or_insert(x);
        //     //         }
        //     //     },
        //     // }
        // }

        // ValueWithUnits {
        //     value: self.value,
        //     units,
        // }
    }
}

impl Eval for Expr {
    type Result = ValueWithUnits;

    fn eval(&self, ctx: &mut Context) -> Self::Result {
        match self {
            Expr::Var(ident) => ctx.var(&ident.name).unwrap(),
            Expr::Number(num) => num.eval(ctx),
            Expr::Binary(binary) => binary.eval(ctx),
            Expr::FnCall(fun) => fun.eval(ctx).unwrap(),
        }
    }
}

impl Eval for Scope {
    type Result = Option<ValueWithUnits>;

    fn eval(&self, ctx: &mut Context) -> Self::Result {
        let mut val = None;
        for stmt in &self.stmts {
            val = stmt.eval(ctx);
        }

        val
    }
}

impl Eval for Statement {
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

                    let (pre, diff) = u.0.smaller().unwrap();

                    value = value * NumberValue::magnitude(10, pre.magnitude());
                    u.0 = pre;

                    continue;
                }

                if value > Integer::from(1000).into() {
                    let u = units
                        .iter_mut()
                        .find_or_first(|x| x.0.larger().is_some() && x.2 > 0)
                        .unwrap();

                    let (pre, diff) = u.0.larger().unwrap();

                    value = value * NumberValue::magnitude(10, diff);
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
    dbg!(prog);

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
