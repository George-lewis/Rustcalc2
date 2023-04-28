// use std::fmt::Debug;

// use std::ops::Deref;

// use crate::lexer::Keyword;
// use crate::lexer::Operator;
// use crate::lexer::Punctuation;
// use crate::lexer::Tokens;

// use std::any::Any;

// struct Scope2 {
//   children: Vec<AstNode2>
// }

// enum AstNode2 {
//   Program {
//     children: Vec<AstNode2>
//   },
//   FunctionDef {
//     name: String,
//     args: Vec<String>,
//     def: Option<Scope2>
//   },
//   Scope(Scope2),
//   BinOp {
//     op: Operator,
//     left: Box<AstNode2>,
//     right: Box<AstNode2>
//   }
// }

// #[derive(Debug)]
// enum AstType {
//     Program,
//     FunctionDef,
//     Scope,
//     Identifier,
//     Parameter,
// }

// trait AstNode: Debug {
//     fn children(&self) -> &[Box<dyn AstNode>];
//     fn as_any(&self) -> &dyn Any;
// }

// // impl<T: AstNode> Deref for T {
// //     type Target = dyn Any;

// //     fn deref(&self) -> &Self::Target {
// //         self.as_any()
// //     }
// // }

// #[derive(Debug)]
// pub struct Program {
//     children: Vec<Box<dyn AstNode>>,
// }

// impl Program {
//   pub fn add_child(&mut self, child: Box<dyn AstNode>) {
//     self.children.push(child);
//   }
// }

// impl AstNode for Program {
//     fn children(&self) -> &[Box<dyn AstNode>] {
//         &self.children
//     }

//     fn as_any(&self) -> &dyn Any {
//         &self
//     }
// }

// #[derive(Debug)]
// pub struct FunctionDef {
//     children: Vec<Box<dyn AstNode>>,

//     args: usize,
// }

// // impl FunctionDef

// impl AstNode for FunctionDef {
//     fn children(&self) -> &[Box<dyn AstNode>] {
//         &self.children
//     }

//     fn as_any(&self) -> &dyn Any {
//         &self
//     }
// }

// #[derive(Debug)]
// pub struct Scope {
//     children: Vec<Box<dyn AstNode>>,
// }

// impl AstNode for Scope {
//     fn children(&self) -> &[Box<dyn AstNode>] {
//         &self.children
//     }

//     fn as_any(&self) -> &dyn Any {
//         &self
//     }
// }

// #[derive(Debug)]
// pub struct Identifier {
//     name: String,
// }

// impl AstNode for Identifier {
//     fn children(&self) -> &[Box<dyn AstNode>] {
//         &[]
//     }

//     fn as_any(&self) -> &dyn Any {
//         &self
//     }
// }

// #[derive(Debug)]
// struct Parameter {
//     children: Vec<Box<dyn AstNode>>,
// }

// impl Parameter {
//     pub fn set_ident(&mut self, ident: Box<Identifier>) -> bool {
//         if self.children.is_empty() {
//             self.children.push(ident);

//             true
//         } else {
//             false
//         }
//     }

//     pub fn ident(&self) -> Option<&Box<Identifier>> {
//         self.children
//             .first()
//             .map(|node| unsafe { std::mem::transmute::<&Box<dyn AstNode>, &Box<Identifier>>(node) })
//     }
// }

// impl AstNode for Parameter {
//     fn children(&self) -> &[Box<dyn AstNode>] {
//         &self.children
//     }

//     fn as_any(&self) -> &dyn Any {
//         &self
//     }
// }
