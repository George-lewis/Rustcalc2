use itertools::Itertools;
use rug::Rational;

mod lexer;
mod parser;
mod eval;

fn main() {
    let filename = std::env::args().nth(1).unwrap();

    println!("reading {filename}");

    let input = std::fs::read_to_string(filename).unwrap();
    // let program = parser::parse(&input);

    // dbg!(&program);

    // let e = eval::eval(&program);

    // dbg!(e.unwrap());

    let mut x = lexer::lex(&input);

    dbg!(&x);

    let parse = parser::parse(&mut x);

    dbg!(&parse);
    
    let x = eval::eval(&parse.unwrap());

    dbg!(&x);

    println!("{}", x.unwrap());

    // let a = NumberValue::Rational(Rational::from((3, 2)));
    // let b = NumberValue::Rational(Rational::from((3, 2)));

    // dbg!(a + b);
}
