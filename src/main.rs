

mod model;
mod lexer;
mod parser;
mod eval;

use itertools::Itertools;
use parser::DelimitedBuilder;

fn main() {
    let filename = std::env::args().nth(1).unwrap();
    println!("reading {filename}");
    let input = std::fs::read_to_string(filename).unwrap();
    let mut x = lexer::lex(&input);
    dbg!(&x);
    let parse = parser::parse(&mut x);
    dbg!(&parse);
    let x = eval::eval(&parse.unwrap());
    dbg!(&x);
    println!("{}", x.unwrap());
}
