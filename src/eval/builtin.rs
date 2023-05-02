use rug::{float::Constant, Float, Integer};

use crate::{
    lexer::lex,
    model::Unit,
    parser::{self, Ast, NumberValue, ValueWithUnits},
};

use std::fmt::Debug;

use super::{Context, Eval};

type FuncType = fn(&[ValueWithUnits], &mut Context) -> Option<ValueWithUnits>;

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
    pub fn call(&self, args: &[ValueWithUnits], ctx: &mut Context) -> Option<ValueWithUnits> {
        if args.len() != self.arity {
            return None;
        }

        let fun = self.implementation;

        fun(args, ctx)
    }
}

fn trig(values: &[ValueWithUnits], fun: fn(Float) -> Float) -> Option<ValueWithUnits> {
    let val = values.first().unwrap().clone();

    if val.units.len() > 1 {
        return None;
    }

    let value = if val.has_unit(&Unit::Radian) {
        val
    } else if val.has_unit(&Unit::Degree) || val.unitless() {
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

    let val: NumberValue = fun(float).into();
    let val: ValueWithUnits = val.into();

    Some(val)
}

pub static SIN: BuiltinFunction = BuiltinFunction {
    name: "sin",
    arity: 1,
    implementation: |values, _| trig(values, Float::sin),
};

pub static COS: BuiltinFunction = BuiltinFunction {
    name: "cos",
    arity: 1,
    implementation: |values, _| trig(values, Float::cos),
};

pub static TAN: BuiltinFunction = BuiltinFunction {
    name: "tan",
    arity: 1,
    implementation: |values, _| trig(values, Float::tan),
};

pub static GCD: BuiltinFunction = BuiltinFunction {
    name: "gcd",
    arity: 2,
    implementation: |values, _| {
        let a = &values[0];

        if !a.unitless() {
            return None;
        }

        let NumberValue::Integer(a) = &a.value else {
            return None;
        };

        let b = &values[1];

        if !b.unitless() {
            return None;
        }

        let NumberValue::Integer(b) = &b.value else {
            return None;
        };

        let value: NumberValue = a.clone().gcd(b).into();
        let value: ValueWithUnits = value.into();

        Some(value)
    },
};

pub static PRINT: BuiltinFunction = BuiltinFunction {
    name: "print",
    arity: 1,
    implementation: |values, _| {
        let value = &values[0];

        // this builtin has a side effect!
        // maybe in the future we could support strings or something
        // and then this could have richer support
        println!("print: {value}");

        let value: NumberValue = 1.into();
        let value: ValueWithUnits = value.into();
        Some(value)
    },
};

pub static READINT: BuiltinFunction = BuiltinFunction {
    name: "readint",
    arity: 0,
    implementation: |_values, ctx| {
        let mut input = String::new();
        std::io::stdin().read_line(&mut input).unwrap();

        let mut tokens = lex(&input);
        let num = parser::Program::parse(&mut tokens).unwrap();
        let eval = match &num.items[0] {
            parser::Item::FnDecl(_) => {
                // ctx.fns.insert(decl.name().to_string(), super::Callable::User(decl));

                // let value: NumberValue = 0.into();
                // let value: ValueWithUnits = value.into();

                // Some(value)

                // there's some lifetime problems here
                // the FnDecl borrows from the textual input
                // but here the input coming from stdin, and is short-lived
                // may need to make FnDecl owned or something
                // or possibly figure out some other representation,
                // maybe without a SourceRepr
                todo!()
            }
            parser::Item::Statement(s) => s.eval(ctx),
        };

        eval
    },
};
