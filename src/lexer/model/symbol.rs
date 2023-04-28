#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Symbol {
    SingleQuote,
    DoubleQuote,

    Comma,

    LParen,
    RParen,

    LBrace,
    RBrace,

    Plus,
    Minus,
    Asterisk,
    FSlash,
    Hat,
    Equals,
}

impl TryFrom<char> for Symbol {
    type Error = ();

    fn try_from(value: char) -> Result<Self, Self::Error> {
        let variant = match value {
            '\'' => Self::SingleQuote,
            '"' => Self::DoubleQuote,
            '(' => Self::LParen,
            ')' => Self::RParen,
            '{' => Self::LBrace,
            '}' => Self::RBrace,
            '+' => Self::Plus,
            '-' => Self::Minus,
            '*' => Self::Asterisk,
            '/' => Self::FSlash,
            '^' => Self::Hat,
            ',' => Self::Comma,
            '=' => Self::Equals,
            _ => return Err(()),
        };

        Ok(variant)
    }
}
