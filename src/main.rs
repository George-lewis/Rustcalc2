use itertools::Itertools;
use pest_derive::Parser;
use rust_decimal::Decimal;

use pest::Parser;

mod eval;
mod parser;
mod utils;
mod sample;

fn main() {
    let input = std::fs::read_to_string("samples/test.rc").unwrap();

    let program = parser::parse(&input);

    let e = eval::eval(&program);

    dbg!(e.unwrap());
}
