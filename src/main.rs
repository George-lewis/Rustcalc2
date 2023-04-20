use itertools::Itertools;
use pest_derive::Parser;
use rust_decimal::Decimal;

use pest::Parser;

mod eval;
mod parser;
mod sample;
mod utils;

fn main() {
    let filename = std::env::args().nth(1).unwrap();

    println!("reading {filename}");

    let input = std::fs::read_to_string(filename).unwrap();
    let program = parser::parse(&input);

    dbg!(&program);

    let e = eval::eval(&program);

    dbg!(e.unwrap());
}
