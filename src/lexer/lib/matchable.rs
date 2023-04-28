use std::{borrow::Borrow, fmt::Debug};

use super::Token;

// use super::{Token, lexer::TokenInner};

// pub trait Matchable<'s, Kind>
// where
//     Kind: TokenInner,
// {
//     fn match_(&self, tok: &Token<'s, Kind>) -> bool;
// }

// impl<'s, Kind> Matchable<'s, Kind> for Kind
// where
//     Kind: TokenInner + PartialEq,
// {
//     fn match_(&self, tok: &Token<'s, Kind>) -> bool {
//         *self == tok.kind
//     }
// }

// impl<'s, 'a, Kind> Matchable<'s, Kind> for &'a str
// where
//     Kind: TokenInner,
// {
//     fn match_(&self, tok: &Token<'s, Kind>) -> bool {
//         *self == tok.repr
//     }
// }

// impl<'s, Kind: TokenInner,S: Borrow<str>> PartialEq<S> for Token<'s, Kind> {
//     fn eq(&self, other: &S) -> bool {
//         self.repr == other.borrow()
//     }
// }

// impl Matchable for Symbol {
//     fn match_(&self, tok: &ParseToken) -> bool {
//         match tok.inner {
//             TokenInner::Sym(sym) => sym == *self,
//             _ => false,
//         }
//     }
// }

// impl Matchable for TokenInner {
//     fn match_(&self, tok: &ParseToken) -> bool {
//         use TokenInner::*;

//         match (self, tok.inner) {
//             (Ident, Ident) => true,
//             (Number, Number) => true,
//             (Whitespace, Whitespace) => true,
//             (Newline, Newline) => true,
//             (Comment, Comment) => true,

//             (Sym(_), _) => panic!(),
//             _ => false,
//         }
//     }
// }

// impl<'s> ParseToken<'s> {
//     pub fn match_<T: Matchable>(&self, mat: T) -> bool {
//         mat.match_(self)
//     }
// }
