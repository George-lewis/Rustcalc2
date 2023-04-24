use itertools::Itertools;
use pest_derive::Parser;
use rug::Rational;
use rust_decimal::Decimal;

use pest::Parser;

mod manual;
mod eval;
mod parser;
fn main() {
    let filename = std::env::args().nth(1).unwrap();

    println!("reading {filename}");

    let input = std::fs::read_to_string(filename).unwrap();
    // let program = parser::parse(&input);

    // dbg!(&program);

    // let e = eval::eval(&program);

    // dbg!(e.unwrap());

    let mut x = manual::lex(&input);

    dbg!(&x);

    let parse = manual::parse(&mut x);

    dbg!(&parse);
    
    let x = manual::eval(&parse.unwrap());

    dbg!(x);

    // let a = NumberValue::Rational(Rational::from((3, 2)));
    // let b = NumberValue::Rational(Rational::from((3, 2)));

    // dbg!(a + b);
}
