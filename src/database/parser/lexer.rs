use smartstring::alias::String;

use super::{ascii::seeker::AsciiSeeker, ascii::Ascii};

pub fn as_ident(source: &str) -> String {
    let mut ident = String::new();
    let mut seeker = AsciiSeeker::new(source);
    while let Some(c) = seeker.current() {
        if c == Ascii::QuotationMark {
            ident.push_str(seeker.consume());
            seeker.discard();
        } else if c == Ascii::ReverseSolidus {
            ident.push_str(seeker.consume());
            seeker.discard();
            seeker.next();
        } else {
            seeker.next();
        }
    }
    ident.push_str(seeker.consume());
    ident
}

pub trait TokenizeStringExtTrait {
    fn tokenize(self) -> TokenizedString;
}

impl TokenizeStringExtTrait for String {
    fn tokenize(self) -> TokenizedString {
        Lexer::parse(self)
    }
}

/**
 * The Lexer parses the input into tokens, the tokens are hereby simple identifiers/numbers/keywords.
 *
 * Tokenizing a (valid utf8) string never fails!
 */
pub struct Lexer {}

pub struct TokenizedString {
    source: String,
    tokens: Vec<Token>,
    ranges: Vec<(usize, usize)>,
}

impl TokenizedString {
    pub fn tokens(&self) -> &Vec<Token> {
        &self.tokens
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    Ident(String), // still contains the escapding characters, must still be removed (\ and ")
    Numerical(String),
    Colon,
    BracketOpen,
    BracketClose,
    ExistNot, // not which is only allowed before a tag
    Not,
    And,
    Or,
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    Between,
    Sort,
    // SortAsc(&'a str),  // sort with the specified tag (sort:score OR sort<score) -> we allow Token::Sort, Token::Colon, Token::Ident
    // SortDesc(&'a str), // sort>score BUT what if we want to sort for muliple values?
}

impl Lexer {
    pub fn parse(text: String) -> TokenizedString {
        let mut tokens = Vec::new();
        let mut ranges = Vec::new();

        let mut seeker = AsciiSeeker::new(&text);
        while let Some(token) = Self::next_token(&mut seeker) {
            tokens.push(token);
            ranges.push(seeker.collect());
        }

        TokenizedString {
            source: text,
            tokens,
            ranges,
        }
    }

    pub fn parse_str(text: &str) -> Vec<Token> {
        let mut tokens = Vec::new();

        let mut seeker = AsciiSeeker::new(&text);
        while let Some(token) = Self::next_token(&mut seeker) {
            tokens.push(token);
            seeker.collect();
        }

        tokens
    }

    /**
     *  Get the next Token.
     *
     *  At the end, all chars creating the token should be traversed and the current head of the reader should be the NEXT token.
     *
     *  Chars in the first match statement are not allowed for identifiers as the first char in the word!
     *  The method Lexer::ident_chars shows which chars are allowed in the middle of the identifier!
     */
    fn next_token(seeker: &mut AsciiSeeker) -> Option<Token> {
        // trim whitespace
        while seeker.current()?.is_whitespace() {
            seeker.discard();
        }

        Some(match seeker.current()? {
            Ascii::Digit0
            | Ascii::Digit1
            | Ascii::Digit2
            | Ascii::Digit3
            | Ascii::Digit4
            | Ascii::Digit5
            | Ascii::Digit6
            | Ascii::Digit7
            | Ascii::Digit8
            | Ascii::Digit9 => Self::read_numeral(seeker),
            Ascii::Colon => Self::advance(seeker, Token::Colon),
            Ascii::LeftParenthesis => Self::advance(seeker, Token::BracketOpen),
            Ascii::RightParenthesis => Self::advance(seeker, Token::BracketClose),
            Ascii::HyphenMinus => Self::advance(seeker, Token::ExistNot),
            Ascii::ExclamationMark => {
                if Some(Ascii::EqualsSign) == seeker.next() {
                    Self::advance(seeker, Token::NotEqual)
                } else {
                    Token::Not
                }
            }
            Ascii::Ampersand => Self::advance(seeker, Token::And),
            Ascii::VerticalLine => Self::advance(seeker, Token::Or),
            Ascii::EqualsSign => Self::advance(seeker, Token::Equal),
            Ascii::LessThanSign => {
                let next = seeker.next();
                if Some(Ascii::EqualsSign) == next {
                    Self::advance(seeker, Token::LessOrEqual)
                } else if Some(Ascii::GreaterThanSign) == next {
                    Self::advance(seeker, Token::NotEqual)
                } else {
                    Token::Less
                }
            }
            Ascii::GreaterThanSign => {
                if Some(Ascii::EqualsSign) == seeker.next() {
                    Self::advance(seeker, Token::GreaterOrEqual)
                } else {
                    Token::Greater
                }
            }
            _ => Self::read_ident(seeker),
        })
    }

    /**
     * Helper function to advance the seeker. This allows one expression, reducing clutter.
     */
    fn advance(seeker: &mut AsciiSeeker, token: Token) -> Token {
        seeker.next();
        token
    }

    fn read_ident(seeker: &mut AsciiSeeker) -> Token {
        const BREAKPOINTS: [Ascii; 7] = [
            Ascii::ExclamationMark,
            Ascii::Ampersand,
            Ascii::VerticalLine,
            Ascii::EqualsSign,
            Ascii::LessThanSign,
            Ascii::GreaterThanSign,
            Ascii::Space,
        ];

        let mut inquote = false;
        while let Some(c) = seeker.current() {
            if c == Ascii::QuotationMark {
                inquote = !inquote;
            } else if c == Ascii::ReverseSolidus {
                seeker.next();
            } else if !inquote && BREAKPOINTS.contains(&c) {
                break;
            }
            seeker.next();
        }
        // we now have the identifier in the buffer, check if it is a keyword
        Lexer::keyword(seeker.ident())
    }

    /**
     * Check if the string is a reserved keyword.
     */
    fn keyword(ident: String) -> Token {
        // hand written switch statement (trie) is best, but for now just check all keywords one after another
        if ident.eq_ignore_ascii_case("AND") {
            Token::And
        } else if ident.eq_ignore_ascii_case("OR") {
            Token::Or
        } else if ident.eq_ignore_ascii_case("NOT") {
            Token::Not
        } else if ident.eq_ignore_ascii_case("BETWEEN") {
            Token::Between
        } else if ident.eq_ignore_ascii_case("SORT") {
            Token::Sort
        } else {
            Token::Ident(ident)
        }
        // we could add LESS, GREATER and so on... but would need to check the next ident also (probably...)
    }

    fn read_numeral(seeker: &mut AsciiSeeker) -> Token {
        while seeker.current().is_some_and(|ascii| ascii.is_numeric()) {
            seeker.next();
        }
        Token::Numerical(String::from(seeker.consume()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexer_string_tags() {
        let input = "author:name key:va\\&lue complex:\"This is a test\"";
        let result = Lexer::parse_str(input);
        let expected = vec![
            Token::Ident("author:name".into()),
            Token::Ident("key:va&lue".into()),
            Token::Ident("complex:This is a test".into()),
        ];
        assert_eq!(result, expected);
    }

    #[test]
    fn lexer_payload_tags() {
        let input = "score=500 & author:me & !favorite";
        let result = Lexer::parse_str(input);
        let expected = vec![
            Token::Ident("score".into()),
            Token::Equal,
            Token::Numerical("500".into()),
            Token::And,
            Token::Ident("author:me".into()),
            Token::And,
            Token::Not,
            Token::Ident("favorite".into()),
        ];
        assert_eq!(result, expected);
    }

    #[test]
    fn lexer_payload_tag() {
        let input = "score=500";
        let result = Lexer::parse_str(input);
        let expected = vec![
            Token::Ident("score".into()),
            Token::Equal,
            Token::Numerical("500".into()),
        ];
        assert_eq!(result, expected);
    }
}
