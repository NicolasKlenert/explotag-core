use super::seeker::SubStringSeeker;

/**
 * The Lexer parses the input into tokens, the tokens are hereby simple identifiers/numbers/keywords for which we don't need any database context.
 * Basically the lexer checks syntax but not the logix of the query!
 *
 */
pub struct Lexer<'a> {
    // For simplicity (and because it is hard otherwise), we use chars (utf-8) and save them (one allocation is fine)
    seeker: SubStringSeeker<'a>,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Token<'a> {
    Ident(&'a str), // still contains the escapding characters, must still be removed (\ and ")
    Numerical(&'a str),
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
    pub fn new(text: &str) -> Lexer<'_> {
        Lexer {
            seeker: SubStringSeeker::new(text),
        }
    }

    pub fn parse(text: &str) -> Vec<Token> {
        let mut vec = Vec::new();
        let mut lexer = Lexer::new(text);
        while let Some(token) = lexer.next_token() {
            vec.push(token);
        }
        vec
    }

    pub fn collect(mut self) -> Vec<Token<'a>> {
        let mut vec = Vec::new();
        while let Some(token) = self.next_token() {
            vec.push(token);
        }
        vec
    }

    /**
     *  Get the next Token.
     *
     *  Chars in the first march statement are not allowed for identifiers as the first char in the word!
     *  The method Lexer::ident_chars shows which chars are allowed in the middle of the identifier!
     */
    pub fn next_token(&mut self) -> Option<Token<'a>> {
        // trim whitespace
        while self.seeker.peek()?.is_whitespace() {
            self.seeker.seek();
        }
        self.seeker.discard();

        Some(match self.seeker.seek()? {
            '0'..='9' => self.read_numeral()?,
            ':' => {
                self.seeker.discard();
                Token::Colon
            }
            '(' => {
                self.seeker.discard();
                Token::BracketOpen
            }
            ')' => {
                self.seeker.discard();
                Token::BracketClose
            }
            '-' => {
                self.seeker.discard();
                Token::ExistNot
            }
            '!' => {
                self.seeker.consume();
                if self.seeker.discard_if('=') {
                    Token::NotEqual
                } else {
                    Token::Not
                }
            }
            '&' => {
                self.seeker.discard();
                Token::And
            }
            '|' => {
                self.seeker.discard();
                Token::Or
            }
            '=' => {
                self.seeker.discard();
                Token::Equal
            }
            '<' => {
                self.seeker.discard();
                if self.seeker.discard_if('=') {
                    Token::LessOrEqual
                } else if self.seeker.discard_if('>') {
                    Token::NotEqual
                } else {
                    Token::Less
                }
            }
            '>' => {
                self.seeker.discard();
                if self.seeker.discard_if('=') {
                    Token::GreaterOrEqual
                } else {
                    Token::Greater
                }
            }
            _ => self.read_ident(),
        })
    }

    fn read_ident(&mut self) -> Token<'a> {
        let mut inquote = false;
        while let Some(c) = self.seeker.peek() {
            if c == '"' {
                inquote = !inquote;
                self.seeker.seek();
                continue;
            }
            if c == '\\' {
                self.seeker.seek();
                // always take next char
                self.seeker.seek();
                continue;
            }
            if !inquote && !Lexer::ident_char(c) {
                break;
            }
            self.seeker.seek();
        }
        // we now have the identifier in the buffer, check if it is a keyword
        let ident = self.seeker.consume();
        Lexer::keyword(ident).unwrap_or(Token::Ident(ident))
    }

    /**
     * Check if the string is a reserved keyword.
     */
    fn keyword(ident: &str) -> Option<Token<'a>> {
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

    fn read_numeral(&mut self) -> Option<Token<'a>> {
        const ALLOWED_SPECIALS: [char; 4] = ['.', '-', ':', '_'];

        let mut current = self.seeker.peek()?;
        while current.is_numeric() || ALLOWED_SPECIALS.contains(&current) {
            self.seeker.seek()?;
            current = self.seeker.peek()?;
        }
        Some(Token::Numerical(self.seeker.consume()))
    }

    fn ident_char(c: char) -> bool {
        const BREAKPOINTS: [char; 7] = ['!', '&', '|', '=', '<', '>', ' '];
        !BREAKPOINTS.contains(&c)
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
        assert_eq!(lexer.next_token(), Some(Token::Ident("key:va\\&lue")));
        assert_eq!(
            lexer.next_token(),
            Some(Token::Ident("complex:\"This is a test\""))
        );
        assert_eq!(lexer.next_token(), None);
    }

    #[test]
    fn lexer_payload_tags() {
        let input = "score=500 & author:me & !favorite";
        let mut lexer = Lexer::new(input);
        assert_eq!(lexer.next_token(), Some(Token::Ident("score")));
        assert_eq!(lexer.next_token(), Some(Token::Equal));
        assert_eq!(lexer.next_token(), Some(Token::Numerical("500")));

        assert_eq!(lexer.next_token(), Some(Token::And));
        assert_eq!(lexer.next_token(), Some(Token::Ident("author:me")));

        assert_eq!(lexer.next_token(), Some(Token::And));
        assert_eq!(lexer.next_token(), Some(Token::Not));
        assert_eq!(lexer.next_token(), Some(Token::Ident("favorite")));
        assert_eq!(lexer.next_token(), None);
    }
}
