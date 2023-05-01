use rug::{float::Constant, Float, Integer};

use crate::{
    model::Unit,
    parser::{NumberValue, ValueWithUnits},
};

use std::fmt::Debug;

use super::Units;

type FuncType = fn(&[ValueWithUnits]) -> Option<ValueWithUnits>;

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
    implementation: |values| trig(values, Float::sin),
};

pub static COS: BuiltinFunction = BuiltinFunction {
    name: "cos",
    arity: 1,
    implementation: |values| trig(values, Float::cos),
};

pub static TAN: BuiltinFunction = BuiltinFunction {
    name: "tan",
    arity: 1,
    implementation: |values| trig(values, Float::tan),
};

pub static GCD: BuiltinFunction = BuiltinFunction {
    name: "gcd",
    arity: 2,
    implementation: |values| {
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
