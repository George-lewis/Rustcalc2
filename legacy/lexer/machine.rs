use crate::utils::variant_eq;

use super::SourceLocation;

pub trait Minter<'s> {
    type Token: 's;
    fn mint_token(&self, input: &'s str, loc: SourceLocation) -> Option<Self::Token>;
}

#[derive(Debug, Clone, Copy)]
pub enum Transition<State> {
    Newline {
      end_token: bool
    },
    State(State),
}

#[derive(Debug, Clone, Copy)]
pub struct Action<State: PartialEq> {
    pub advance: usize,
    pub action: Transition<State>,
}

pub struct StateMachine<'s, State: Minter<'s> + PartialEq + Copy> {
    state: (usize, State),
    context_len: usize,
    input: &'s str,
    ptr: usize,
    loc: SourceLocation,
}

impl<'s, State: Minter<'s> + PartialEq + Copy + Default> StateMachine<'s, State> {
    pub fn new(input: &'s str, context_len: usize) -> Self {
        Self {
            state: (0, State::default()),
            context_len,
            input,
            ptr: 0,
            loc: SourceLocation { line: 0, col: 0 },
        }
    }

    pub fn state(&self) -> State {
      self.state.1
    }

    fn remain(&self) -> usize {
        self.input.len() - self.ptr
    }

    fn mint_token(&mut self) -> Option<State::Token> {
        let (ptr, state) = self.state;
        state.mint_token(&self.input[ptr..self.ptr], self.loc)
    }

    pub fn accept(&mut self, action: Action<State>) -> Option<State::Token> {
        let out = match action.action {
            Transition::Newline { end_token } => {
                self.loc.col = 0;
                self.loc.line += 1;

                if end_token {
                  let tok = self.mint_token();
                  self.state = (self.state.0, State::default());
                  tok
                } else {
                  None
                }
            }
            // Transition::Skip => {
            //     self.loc.col += action.advance;
            //     None
            // }
            Transition::State(state) => {
                if !variant_eq(&self.state.1, &state) {
                    let tok = self.mint_token();
                    self.state = (self.ptr, state);
                    tok
                } else {
                  self.state = (self.state.0, state);
                    None
                }
            }
        };

        self.ptr += action.advance;

        out
    }

    pub fn next(&mut self) -> Option<&'s str> {
        let len = self.context_len.min(self.remain());
        if len > 0 {
            let slice = &self.input[self.ptr..self.ptr + len];

            Some(slice)
        } else {
            None
        }
    }
}
