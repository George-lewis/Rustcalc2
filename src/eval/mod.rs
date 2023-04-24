use std::{
    collections::HashMap,
    fmt::{Debug, Display},
    ops::{Add, AddAssign, Deref, DerefMut, Div, Mul, Sub},
};

use itertools::Itertools;
use lazy_static::lazy_static;
use rust_decimal::{
    prelude::{FromPrimitive, One, Signed, Zero},
    Decimal, MathematicalOps,
};

use super::parser::{
    Assign, BinOp, Expr, FuncCall, FuncDecl, Item, Number, OperatorKind, ParseNode, Prefix,
    Program, Scope, Statement, Unit,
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

#[derive(Debug, Clone)]
pub struct Value {
    value: Decimal,
    units: Units,
}

impl Value {
    fn pow(self, other: Decimal) -> Self {
        Self {
            value: self.value.powd(other),
            units: self.units,
        }
    }
}

impl Mul for Value {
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

impl Div for Value {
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

impl Add for Value {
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

impl Sub for Value {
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

#[derive(Debug, Clone, Copy, Default, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct ScopeID(usize);

impl ScopeID {
    pub fn next(&self) -> Self {
        Self(self.0 + 1)
    }
}

type FuncType = fn(&[Value]) -> Option<Value>;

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
    pub fn call(&self, args: &[Value]) -> Option<Value> {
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
        let val = values.first().unwrap();

        if val.units.len() > 1 {
            return None;
        }

        let value = if val.units.contains_key(&Unit::Radian) {
            val.value
        } else if val.units.contains_key(&Unit::Degree) || val.units.is_empty() {
            val.value * Decimal::PI / Decimal::from_u8(180).unwrap()
        } else {
            return None;
        };

        Some(Value {
            value: value.sin(),
            units: Units::default(),
        })
    },
};

static GCD: BuiltinFunction = BuiltinFunction {
    name: "gcd",
    arity: 2,
    implementation: |values| {
        let mut a = values[0].value;
        let mut b = values[1].value;

        while !b.is_zero() {
            (a, b) = (b, a % b);
        }

        Some(Value {
            value: a,
            units: Units::default(),
        })
    },
};

#[derive(Debug, Clone, Copy)]
pub enum Callable<'s> {
    User(&'s FuncDecl),
    Builtin(&'static BuiltinFunction),
}

impl<'s> Callable<'s> {
    pub fn call(&self, args: &[Value], ctx: &mut Context) -> Option<Value> {
        match self {
            Callable::User(fun) => {
                let params = fun
                    .params
                    .params
                    .iter()
                    .map(|param| param.name.clone())
                    .collect_vec();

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
    globals: HashMap<String, Value>,
    vars: HashMap<ScopeID, HashMap<String, Value>>,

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

    fn var(&self, query: &str) -> Option<Value> {
        for id in self.scopes.iter().rev() {
            let vars = self.vars.get(id).unwrap();

            dbg!("check table for scope", id, &vars, query);

            if vars.contains_key(query) {
                return vars.get(query).cloned();
            }
        }

        self.globals.get(query).cloned()
    }

    fn set_var(&mut self, id: &str, val: Value) {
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

impl Eval for BinOp {
    type Result = Value;

    fn eval(&self, ctx: &mut Context) -> Self::Result {
        let left = self.left.eval(ctx);
        let right = self.right.eval(ctx);

        match self.op.inner.op {
            OperatorKind::Add => (left + right).expect("units didn't match"),
            OperatorKind::Mul => left * right,
            OperatorKind::Sub => (left - right).expect("units didn't match"),
            OperatorKind::Div => left / right,
            OperatorKind::Pow => left.pow(right.value),
        }
    }
}

impl Eval for FuncCall {
    type Result = Option<Value>;

    fn eval(&self, ctx: &mut Context) -> Self::Result {
        let args = self
            .args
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
    type Result = Value;

    fn eval(&self, ctx: &mut Context) -> Self::Result {
        let mut value = self.value;

        let mut units = Units::default();
        for unit in &self.units {
            if let Some(prefix) = &unit.prefix {
                value *= Decimal::from_u8(10).unwrap().powi(prefix.magnitude() as i64);
            }

            // match unit.unit().derivation() {
            // crate::parser::Derivation::Irreducible => {
            units
                .entry(unit.unit())
                .and_modify(|a| *a += unit.exp())
                .or_insert(unit.exp());
            // },
            //     crate::parser::Derivation::Derivation(d) => {
            //         for &(u, x) in d {
            //             units.entry(u).and_modify(|a| *a += x).or_insert(x);
            //         }
            //     },
            // }
        }

        Value { value, units }
    }
}

impl Eval for Expr {
    type Result = Value;

    fn eval(&self, ctx: &mut Context) -> Self::Result {
        match self {
            Expr::VarRef(ident) => ctx.var(&ident.name).unwrap(),
            Expr::BinOp(binop) => binop.eval(ctx),
            Expr::FuncCall(fun) => fun.eval(ctx).unwrap(),
            Expr::Number(num) => num.eval(ctx),
        }
    }
}

impl Eval for Scope {
    type Result = Option<Value>;

    fn eval(&self, ctx: &mut Context) -> Self::Result {
        let mut val = None;
        for stmt in &self.stmts {
            val = stmt.eval(ctx);
        }

        val
    }
}

impl Eval for Statement {
    type Result = Option<Value>;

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

impl<T: Eval> Eval for ParseNode<T> {
    type Result = T::Result;

    fn eval(&self, ctx: &mut Context) -> Self::Result {
        self.inner.eval(ctx)
    }
}

impl Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut value = self.value;

        let mut units: Vec<(Prefix, Unit, i64)> = self
            .units
            .0
            .iter()
            .map(|(unit, mag)| (Prefix::None, *unit, *mag))
            .collect_vec();

        if !units.is_empty() {
            loop {
                if value < Decimal::one() {
                    let u = units
                        .iter_mut()
                        .find_or_first(|x| x.0.smaller().is_some() && x.2 > 0)
                        .unwrap();

                    let (pre, diff) = u.0.smaller().unwrap();

                    value *= Decimal::from_u8(10).unwrap().powi(diff as i64);
                    u.0 = pre;

                    continue;
                }

                if value > Decimal::from_u32(1000).unwrap() {
                    let u = units
                        .iter_mut()
                        .find_or_first(|x| x.0.larger().is_some() && x.2 > 0)
                        .unwrap();

                    let (pre, diff) = u.0.larger().unwrap();

                    value *= Decimal::from_u8(10).unwrap().powi(diff as i64);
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

pub fn eval(prog: &Program) -> Option<Value> {
    let mut ctx = Context::default();

    for item in &prog.children {
        if let Item::FuncDecl(fun) = &item.inner {
            ctx.fns.insert(fun.ident.name.clone(), Callable::User(fun));
        }
    }

    ctx.fns.insert("sin".to_string(), Callable::Builtin(&SIN));
    ctx.fns.insert("gcd".to_string(), Callable::Builtin(&GCD));

    let mut val = None;

    for item in &prog.children {
        if let Item::Statement(stmt) = &item.inner {
            val = stmt.eval(&mut ctx);
        }
    }

    val
}
