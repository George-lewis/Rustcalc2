use std::collections::VecDeque;

use super::{Token, Tokens, SourceLocation};

use super::{symbol::Symbol};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TokenInner {
    Ident,
    Number,
    Sym(Symbol),
    Whitespace,
    Newline,
    Comment,
}

impl Default for TokenInner {
    fn default() -> Self {
        Self::Whitespace
    }
}

// #[derive(Debug, Clone, Copy, PartialEq)]
// pub struct Token {
//     loc: SourceLocation,
//     inner: TokenInner,
// }

// impl FromState<TokenInner> for Token {
//     fn from_state(state: TokenInner, loc: SourceLocation) -> Self {
//         Self {
//             loc,
//             inner: state
//         }
//     }
// }

#[derive(Debug)]
pub struct ParseToken<'s> {
    pub loc: SourceLocation,
    pub inner: TokenInner,
    pub repr: &'s str,
}

// #[derive(Debug, Default)]
// pub struct Tokens<'s> {
//     text: &'s str,
//     tokens: VecDeque<Token>,
// }

// impl<'s> Tokens<'s> {
//     fn map(&self, token: Token) -> ParseToken<'s> {
//         let Token { loc, inner } = token;

//         ParseToken {
//             loc,
//             inner,
//             repr: &self.text[loc.start..loc.end],
//         }
//     }

//     pub fn peek_nth(&self, i: usize) -> Option<ParseToken<'s>> {
//         self.tokens.get(i).copied().map(|tok| self.map(tok))
//     }

//     pub fn peek_nth_no_ws(&self, i: usize) -> Option<ParseToken<'s>> {
//         use TokenInner::*;

//         let mut count = 0;

//         for token in &self.tokens {
//             if matches!(token.inner, Whitespace | Comment) {
//                 continue;
//             }

//             if count == i {
//                 return Some(self.map(*token));
//             }

//             count += 1;
//         }

//         None
//     }

//     pub fn iterator<'S>(&'S self) -> impl Iterator<Item = ParseToken<'s>> + 'S {
//         self.tokens
//             .iter()
//             .copied()
//             .map(|t| self.map(t))
//     }

//     pub fn match_<T: Matchable>(&self, mat: T) -> Option<bool> {
//         self.peek().map(|t| t.match_(mat))
//     }

//     pub fn match_nth<T: Matchable>(&self, n: usize, mat: T) -> Option<bool> {
//         self.peek_nth(n).map(|t| mat.match_(&t))
//     }

//     pub fn match_nth_no_ws<T: Matchable>(&self, n: usize, mat: T) -> Option<bool> {
//         self.peek_nth_no_ws(n).map(|t| mat.match_(&t))
//     }


//     pub fn expect_nth<T: Matchable>(&mut self, n: usize, mat: T) -> bool {
//         matches!(self.match_nth(n, mat), Some(true))
//     }

//     pub fn expect_nth_no_ws<T: Matchable>(&mut self, n: usize, mat: T) -> bool {
//         matches!(self.match_nth_no_ws(n, mat), Some(true))
//     }

//     pub fn matches(&self, mat: &[&dyn Matchable]) -> Option<bool> {
//         for (i, mat) in mat.iter().enumerate() {
//             if !mat.match_(&self.peek_nth(i)?) {
//                 return Some(false);
//             }
//         }

//         Some(true)
//     }

//     pub fn expect<T: Matchable>(&mut self, mat: T) -> bool {
//         matches!(self.match_(mat), Some(true))
//     }

//     pub fn consume(&mut self, mat: impl Matchable) -> bool {
//         if self.expect(mat) {
//             self.next();

//             true
//         } else {
//             false
//         }
//     }

//     pub fn peek(&self) -> Option<ParseToken<'s>> {
//         self.peek_nth(0)
//     }

//     pub fn next(&mut self) -> Option<ParseToken<'s>> {
//         self.tokens.pop_front().map(|tok| self.map(tok))
//     }

//     pub fn peek_up_to(&mut self, n: usize) -> Vec<ParseToken<'s>> {
//         self.iterator()
//             .collect()
//     }

//     pub fn next_non_ws(&mut self) -> Option<ParseToken<'s>> {
//         while let Some(tok) = self.next() {
//             if matches!(
//                 tok.inner,
//                 TokenInner::Whitespace | TokenInner::Newline | TokenInner::Comment
//             ) {
//                 continue;
//             }

//             return Some(tok);
//         }
//         None
//     }

//     pub fn consume_ws(&mut self) {
//         loop {
//             let Some(peek) = self.peek() else {
//                 return
//             };

//             if !matches!(
//                 peek.inner,
//                 TokenInner::Whitespace | TokenInner::Comment
//             ) {
//                 return;
//             }

//             self.next();
//         }
//     }

//     pub fn consume_ws_lf(&mut self) {
//         loop {
//             let Some(peek) = self.peek() else {
//                 return
//             };

//             if !matches!(
//                 peek.inner,
//                 TokenInner::Whitespace | TokenInner::Comment | TokenInner::Newline
//             ) {
//                 return;
//             }

//             self.next();
//         }
//     }
// }
