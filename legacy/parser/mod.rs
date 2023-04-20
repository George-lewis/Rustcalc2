// use crate::lexer::Keyword;
// use crate::lexer::Tokens;

// use self::model::FunctionDef;
// use self::model::Program;

// use super::lexer::Token as LexerToken;
// use super::lexer::TokenInner as LexerTokenInner;

mod model;

// pub fn parse(tokens: &mut Tokens) -> Option<Program> {
//     let mut prog = Program {
//         children: Vec::new(),
//     };

//     if let Some(tok) = tokens.peek() {
//         match tok.inner {
//             LexerTokenInner::Keyword(Keyword::Function) => {
//                 // consume `fn`
//                 tokens.next();

//                 prog.add_child(parse_function(tokens)?);
//             }
//             _ => panic!(),
//         }
//     } else {
//         panic!()
//     }

//     Some(prog)
// }

// fn parse_function(tokens: &mut Tokens) -> Option<Box<FunctionDef>> {
//     let mut func = Box::new(FunctionDef {
//         children: Vec::new(),

//         args: 0,
//     });

//     println!("parse func");

//     func.children.push(parse_identifier(tokens)?);

//     println!("parsed func ident");

//     dbg!(tokens.peek());

//     tokens.next_if(|tok| matches!(tok, LexerTokenInner::Punctuation(Punctuation::LeftParen)))?;

//     println!("parsed lparen");

//     while let Some(window) = tokens.peek_n::<2>() {
//       dbg!(window);
//         match window {
//             [LexerToken {
//                 inner: LexerTokenInner::Ident(..),
//                 ..
//             }, LexerToken {
//                 inner: LexerTokenInner::Punctuation(Punctuation::Comma | Punctuation::RightParen),
//                 ..
//             }] => {
//                 func.children.push(parse_identifier(tokens)?);

//                 println!("parsed ident");

//                 // consume comma / right paren
//                 tokens.next();

//                 func.args += 1;
//             }
//             _ => break,
//         }
//     }

//     println!("parse func done");

//     Some(func)
// }

// fn parse_identifier(tokens: &mut Tokens) -> Option<Box<Identifier>> {
//     if let Some(LexerToken {
//         inner: LexerTokenInner::Ident(name),
//         ..
//     }) = tokens.peek()
//     {
//         tokens.next();
//         Some(Box::new(Identifier {
//             name: name.to_string(),
//         }))
//     } else {
//         None
//     }
// }
