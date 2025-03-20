use std::{iter::Peekable, str::Chars};

/**
 * The Lexer parses the input into tokens, the tokens are hereby simple identifiers/numbers/keywords for which we don't need any database context.
 * Basically the lexer checks syntax but not the logix of the query!
 *
 */
pub struct Lexer<'a> {
    // Has the string it "iterates" through (token by token) as an iterator of chars
    chars: Peekable<Chars<'a>>,
    buffer: String,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Token<'a> {
    Ident(&'a str),
    Number(u64),
    Float(f64),
    Date(&'a str),
    Time(&'a str),
    Colon,
    BracketOpen,
    BracketClose,
    Not,
    ExistNot, // not which is only allowed before a tag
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

impl<'a> Lexer<'a> {
    pub fn new(s: &str) -> Lexer<'_> {
        Lexer {
            chars: s.chars().peekable(),
            buffer: String::new(),
        }
    }

    /**
     *  Get the next Token. Previous Tokens are not valid anymore.
     *
     *  Chars in the first march statement are not allowed for identifiers as the first char in the word!
     *  The method Lexer::ident_chars shows which chars are allowed in the middle of the identifier!
     */
    pub fn next_token(&mut self) -> Option<Token> {
        self.buffer.clear();
        // trim whitespace
        while self.chars.peek()?.is_whitespace() {
            self.chars.next();
        }

        Some(match self.chars.peek()? {
            // c if c.is_whitespace() => self.read_whitespace(),
            '0'..='9' => self.read_numeral()?,
            ':' => {
                self.chars.next();
                Token::Colon
            }
            '(' => {
                self.chars.next();
                Token::BracketOpen
            }
            ')' => {
                self.chars.next();
                Token::BracketClose
            }
            '-' => {
                self.chars.next();
                Token::ExistNot
            }
            '!' => {
                self.chars.next();
                if self.conditional_consume('=') {
                    Token::NotEqual
                } else {
                    Token::Not
                }
            }
            '&' => {
                self.chars.next();
                Token::And
            }
            '|' => {
                self.chars.next();
                Token::Or
            }
            '=' => {
                self.chars.next();
                Token::Equal
            }
            '<' => {
                self.chars.next();
                if self.conditional_consume('=') {
                    Token::LessOrEqual
                } else if self.conditional_consume('>') {
                    Token::NotEqual
                } else {
                    Token::Less
                }
            }
            '>' => {
                self.chars.next();
                if self.conditional_consume('=') {
                    Token::GreaterOrEqual
                } else {
                    Token::Greater
                }
            }
            _ => self.read_ident(),
        })
    }

    /**
     * Set current char into buffer or return None if we are at the end.
     */
    fn advance(&mut self) -> Option<char> {
        let char = self.chars.next();
        if let Some(c) = char {
            self.buffer.push(c);
        }
        char
    }

    fn conditional_consume(&mut self, c: char) -> bool {
        if Some(&c) == self.chars.peek() {
            self.chars.next();
            true
        } else {
            false
        }
    }

    fn read_ident(&mut self) -> Token {
        let mut inquote = false;
        while let Some(c) = self.chars.peek() {
            if *c == '"' {
                inquote = !inquote;
                self.chars.next();
                continue;
            }
            if *c == '\\' {
                // consume current and save next token
                self.chars.next();
                self.advance();
                continue;
            }
            if !inquote && !Lexer::ident_char(c) {
                break;
            }
            self.advance();
        }
        // we now have the identifier in the buffer, check if it is a keyword
        Lexer::keyword(&self.buffer).unwrap_or(Token::Ident(&self.buffer))
    }

    /**
     * Check if the string is a reserved keyword.
     */
    fn keyword(ident: &str) -> Option<Token> {
        // hand written switch statement (trie) is best, but for now just check all keywords one after another
        if ident.eq_ignore_ascii_case("AND") {
            Some(Token::And)
        } else if ident.eq_ignore_ascii_case("OR") {
            Some(Token::Or)
        } else if ident.eq_ignore_ascii_case("NOT") {
            Some(Token::Not)
        } else if ident.eq_ignore_ascii_case("BETWEEN") {
            Some(Token::Between)
        } else if ident.eq_ignore_ascii_case("SORT") {
            Some(Token::Sort)
        } else {
            None
        }
        // we could add LESS, GREATER and so on... but would need to check the next ident also (probably...)
    }

    fn read_numeral(&mut self) -> Option<Token> {
        let mut float = false;
        let mut date = false;
        let mut time = false;

        while let Some(c) = self.chars.peek() {
            if *c == '.' {
                float = true;
            } else if *c == '-' {
                date = true;
            } else if *c == ':' {
                time = true;
            } else if !c.is_numeric() && *c != '_' {
                break;
            }
            self.advance();
        }

        // parse buffer
        if date {
            Some(Token::Date(&self.buffer))
        } else if time {
            Some(Token::Time(&self.buffer))
        } else if float {
            let number = self.buffer.parse().ok()?;
            Some(Token::Float(number))
        } else {
            let number = self.buffer.parse().ok()?;
            Some(Token::Number(number))
        }
    }

    fn ident_char(c: &char) -> bool {
        c.is_alphanumeric() || *c == ':' || *c == '_' || *c == '-'
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexer_string_tags() {
        let input = "author:name key:va\\&lue complex:\"This is a test\"";
        let mut lexer = Lexer::new(input);
        assert_eq!(lexer.next_token(), Some(Token::Ident("author:name")));
        assert_eq!(lexer.next_token(), Some(Token::Ident("key:va&lue")));
        assert_eq!(
            lexer.next_token(),
            Some(Token::Ident("complex:This is a test"))
        );
        assert_eq!(lexer.next_token(), None);
    }

    #[test]
    fn lexer_payload_tags() {
        let input = "score=500 & author:me & !favorite";
        let mut lexer = Lexer::new(input);
        assert_eq!(lexer.next_token(), Some(Token::Ident("score")));
        assert_eq!(lexer.next_token(), Some(Token::Equal));
        assert_eq!(lexer.next_token(), Some(Token::Number(500)));

        assert_eq!(lexer.next_token(), Some(Token::And));
        assert_eq!(lexer.next_token(), Some(Token::Ident("author:me")));

        assert_eq!(lexer.next_token(), Some(Token::And));
        assert_eq!(lexer.next_token(), Some(Token::Not));
        assert_eq!(lexer.next_token(), Some(Token::Ident("favorite")));
        assert_eq!(lexer.next_token(), None);
    }
}
