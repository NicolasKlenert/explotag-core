use std::fmt::Display;

use smartstring::alias::String;

use crate::database::parser::ascii::tokenizer::AsciiTokenizer;

use super::{Span, ascii::Ascii};

pub trait TokenizeStringExtTrait {
    fn tokenize(self) -> TokenizedString;
}

impl TokenizeStringExtTrait for String {
    fn tokenize(self) -> TokenizedString {
        Lexer::parse(self)
    }
}

impl TokenizeStringExtTrait for &str {
    fn tokenize(self) -> TokenizedString {
        Lexer::parse(self.into())
    }
}

/**
 * The Lexer parses the input into tokens, the tokens are hereby simple identifiers/numbers/keywords.
 *
 * Tokenizing a (valid utf8) string never fails!
 */
pub struct Lexer {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenizedString {
    source: String,
    tokens: Vec<Token>,
    ranges: Vec<Span>,
}

impl TokenizedString {
    pub fn len(&self) -> usize {
        self.tokens.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&Token> {
        self.tokens.get(index)
    }

    pub fn number_of_tokens(&self) -> usize {
        self.tokens.len()
    }

    pub fn tokens(&self) -> &Vec<Token> {
        &self.tokens
    }

    pub fn span(&self, token_index: usize) -> Span {
        self.ranges[token_index]
    }

    pub fn area(&self, start_index: usize, end_index: usize) -> Span {
        Span {
            start: self.ranges[start_index].start,
            end: self.ranges[end_index].end,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Token {
    Ident(String), // still contains the escaped characters, must still be removed (\ and ")
    Payload(String),
    // Colon,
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
    BetweenAnd, // an literal AND after a BETWEEN and a payload
    Sort,
    // SortAsc(&'a str),  // sort with the specified tag (sort:score OR sort<score) -> we allow Token::Sort, Token::Colon, Token::Ident
    // SortDesc(&'a str), // sort>score BUT what if we want to sort for muliple values?
}

// Raw tokens directly from the lexer
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RawToken {
    BracketOpen,
    BracketClose,
    ExistNot,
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
    // ----- Different to PosToken ---------
    Raw(String),
}

// Token with positional information.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PosToken {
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
    // ----- Different to RawToken ---------
    BetweenAnd,
    // Identifier without relation
    ExistIdent(String),
    // Identifier with relation
    CondIdent(String),
    // Payload
    Payload(String),
    // Placed if not clear what kind of PosToken (the corresponding query component is ignored)
    Error,
}

// RPN with no paranthesis and where an implicit AND was added everywhere where it's necessary (low precedence)
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RPNToken {
    Not,
    And, // Implicit AND was added when creating RPN Token.
    Or,
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    Between,
    // Identifier without relation
    ExistIdent(String),
    // Identifier with relation
    CondIdent(String),
    // Payload
    Payload(String),
}

// TODO: 1) Create RawTokens with Span
// TODO: 2) Create PosToken with error messages (missing other token) --> special error token for that
// TODO: 3) Use RPN for PosToken (error message for brackets, easy way of identifying the components to ignore)
// TODO: 4) Boolean connection? --> while RPN -> when no merge operator was added before a component (exception first one), add implicit and
// TODO: 5) After RPN: replace between with <= and >=.
// TODO: 6) resolve payload strings and identifier (maybe earlier?)
// TODO: 7) from RPN to infix notation again (add brackets)
// TODO: 8) now its sqlable

impl Token {
    pub fn is_relation(&self) -> bool {
        matches!(
            self,
            Token::Equal
                | Token::NotEqual
                | Token::Less
                | Token::LessOrEqual
                | Token::Greater
                | Token::GreaterOrEqual
                | Token::Between
                | Token::BetweenAnd
        )
    }

    pub fn is_payload(&self) -> bool {
        matches!(self, Token::Payload(_))
    }

    pub fn get_payload(&self) -> Option<&str> {
        match self {
            Token::Payload(str) => Some(str),
            _ => None,
        }
    }
}

impl Display for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Token::Ident(smart_string) => write!(f, "\"{}\"", smart_string),
            Token::Payload(smart_string) => write!(f, "\"{}\"", smart_string),
            // Token::Numerical(smart_string) => write!(f, "{}", smart_string),
            // Token::StringPayload(smart_string) => write!(f, "{}", smart_string),
            // Token::Colon => write!(f, ":"),
            Token::BracketOpen => write!(f, "("),
            Token::BracketClose => write!(f, ")"),
            Token::ExistNot => write!(f, "-"),
            Token::Not => write!(f, "!"),
            Token::And => write!(f, "&"),
            Token::Or => write!(f, "|"),
            Token::Equal => write!(f, "="),
            Token::NotEqual => write!(f, "!="),
            Token::Less => write!(f, "<"),
            Token::LessOrEqual => write!(f, "<="),
            Token::Greater => write!(f, ">"),
            Token::GreaterOrEqual => write!(f, ">="),
            Token::Between => write!(f, "BETWEEN"),
            Token::BetweenAnd => write!(f, "AND"),
            Token::Sort => write!(f, "SORT"),
        }
    }
}

impl Lexer {
    pub fn parse(text: String) -> TokenizedString {
        let mut tokens = Vec::new();
        let mut ranges = Vec::new();

        let mut seeker = AsciiTokenizer::new(&text);
        while let Some((token, span)) = Self::next_token(&mut seeker, &tokens) {
            tokens.push(token);
            ranges.push(span);
        }

        TokenizedString {
            source: text,
            tokens,
            ranges,
        }
    }

    pub fn parse_str(text: &str) -> Vec<Token> {
        let mut tokens = Vec::new();

        let mut seeker = AsciiTokenizer::new(text);
        while let Some((token, _)) = Self::next_token(&mut seeker, &tokens) {
            tokens.push(token);
        }

        tokens
    }

    /**
     *  Get the next Token.
     *
     *  At the end, all chars creating the token should be traversed and the current head of the reader should be the NEXT token.
     */
    fn next_token(seeker: &mut AsciiTokenizer, prev: &[Token]) -> Option<(Token, Span)> {
        // trim whitespace
        seeker.while_whitespace();

        Some(
            match Ascii::from_u8(seeker.peek_start_byte()?).unwrap_or(Ascii::Substitute) {
                // Ascii::Digit0
                // | Ascii::Digit1
                // | Ascii::Digit2
                // | Ascii::Digit3
                // | Ascii::Digit4
                // | Ascii::Digit5
                // | Ascii::Digit6
                // | Ascii::Digit7
                // | Ascii::Digit8
                // | Ascii::Digit9 => Self::read_numerical(seeker),
                // Ascii::Colon => Self::advance(seeker, Token::Colon, 1),
                Ascii::LeftParenthesis => Self::advance(seeker, Token::BracketOpen, 1),
                Ascii::RightParenthesis => Self::advance(seeker, Token::BracketClose, 1),
                Ascii::HyphenMinus => {
                    if seeker
                        .peek_nth_start_byte(1)
                        .and_then(Ascii::from_u8)
                        .is_some_and(|c| c.is_digit())
                    {
                        Self::read_numerical(seeker)
                    } else {
                        Self::advance(seeker, Token::ExistNot, 1)
                    }
                }
                Ascii::ExclamationMark => {
                    seeker.next_ascii();
                    if Some(Ascii::EqualsSign) == seeker.peek_start_byte().and_then(Ascii::from_u8)
                    {
                        Self::advance(seeker, Token::NotEqual, 2)
                    } else {
                        (Token::Not, Span::new(seeker.offset() - 1, seeker.offset()))
                    }
                }
                Ascii::Ampersand => Self::advance(seeker, Token::And, 1),
                Ascii::VerticalLine => Self::advance(seeker, Token::Or, 1),
                Ascii::EqualsSign => Self::advance(seeker, Token::Equal, 1),
                Ascii::LessThanSign => {
                    seeker.next_ascii();
                    let next = seeker.peek_start_byte().and_then(Ascii::from_u8);
                    if Some(Ascii::EqualsSign) == next {
                        Self::advance(seeker, Token::LessOrEqual, 2)
                    } else if Some(Ascii::GreaterThanSign) == next {
                        Self::advance(seeker, Token::NotEqual, 2)
                    } else {
                        (Token::Less, Span::new(seeker.offset() - 1, seeker.offset()))
                    }
                }
                Ascii::GreaterThanSign => {
                    seeker.next_ascii();
                    if Some(Ascii::EqualsSign) == seeker.peek_start_byte().and_then(Ascii::from_u8)
                    {
                        Self::advance(seeker, Token::GreaterOrEqual, 2)
                    } else {
                        (
                            Token::Greater,
                            Span::new(seeker.offset() - 1, seeker.offset()),
                        )
                    }
                }
                Ascii::QuotationMark => {
                    Self::read_quoted(seeker, prev.last().is_some_and(|token| token.is_relation()))
                }
                _ => Self::read_literal(seeker, prev),
            },
        )
    }

    /**
     * Helper function to advance the seeker. This allows one expression, reducing clutter.
     */
    fn advance(seeker: &mut AsciiTokenizer, token: Token, size: usize) -> (Token, Span) {
        seeker.next_ascii();
        let span = Span::new(seeker.offset() - size, seeker.offset());
        (token, span)
    }

    fn read_numerical(seeker: &mut AsciiTokenizer) -> (Token, Span) {
        let num = seeker.while_ascii_numeric();
        (Token::Payload(num.0.into()), num.1)
    }

    fn read_quoted(seeker: &mut AsciiTokenizer, after_relation: bool) -> (Token, Span) {
        // remove quoation mark
        seeker.next_ascii();
        // find next quotation mark
        let quoted = seeker.until_ascii(Ascii::QuotationMark);
        seeker.next_ascii();
        // TODO: transfer quoted to the string we want
        if after_relation {
            (Token::Payload(quoted.0.into()), quoted.1)
        } else {
            (Token::Ident(quoted.0.into()), quoted.1)
        }

        // let mut inquote = false;
        // while let Some(c) = seeker.current_ascii() {
        //     if c == Ascii::QuotationMark {
        //         inquote = !inquote;
        //     } else if c == Ascii::ReverseSolidus {
        //         seeker.next_ascii();
        //     } else if !inquote && BREAKPOINTS.contains(&c) {
        //         break;
        //     }
        //     seeker.next_ascii();
        // }
    }

    // TODO: Quotation Marks MUST be at the start and end, not inbetween (maybe we allow for components (e.g. word:"quoted"))
    // IF quoations marks are done, we must act on the escaped string
    // Otherwise take is "literal" -> ends with whitespace
    fn read_literal(seeker: &mut AsciiTokenizer, prev: &[Token]) -> (Token, Span) {
        const BREAKPOINTS: [Ascii; 7] = [
            Ascii::ExclamationMark,
            Ascii::Ampersand,
            Ascii::VerticalLine,
            Ascii::EqualsSign,
            Ascii::LessThanSign,
            Ascii::GreaterThanSign,
            Ascii::Space,
        ];

        // TODO: do not only check for BREAKPOINTS but also whitespace (char) in general?
        let literal = seeker.until_ascii_in(&BREAKPOINTS);
        (Lexer::keyword(literal.0, prev), literal.1)
    }

    /**
     * Check if the string is a reserved keyword.
     */
    fn keyword(ident: &str, prev: &[Token]) -> Token {
        // we could add another transformation step which uses position-based information, so we do not need prev here.

        // hand written switch statement (trie) is best, but for now just check all keywords one after another
        if ident.eq_ignore_ascii_case("AND") {
            if prev.len() > 1
                && prev
                    .get(prev.len() - 2)
                    .is_some_and(|t| t == &Token::Between)
            {
                Token::BetweenAnd
            } else {
                Token::And
            }
        } else if ident.eq_ignore_ascii_case("OR") {
            Token::Or
        } else if ident.eq_ignore_ascii_case("NOT") {
            Token::Not
        } else if ident.eq_ignore_ascii_case("BETWEEN") {
            Token::Between
        } else if ident.eq_ignore_ascii_case("SORT") {
            Token::Sort
        } else if prev.last().is_some_and(|t| t.is_relation()) {
            Token::Payload(ident.into())
        } else {
            Token::Ident(ident.into())
        }
        // we could add LESS, GREATER and so on... but would need to check the next ident also (probably...)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(input: &str, haystack: &str) -> Span {
        Span::with_len(input.find(haystack).unwrap(), haystack.len())
    }

    fn findn(input: &str, haystack: &str, count: usize) -> Span {
        Span::with_len(
            input.match_indices(haystack).nth(count).unwrap().0,
            haystack.len(),
        )
    }

    #[test]
    fn lexer_string_tags() {
        let input = r#"author:name "key:va&lue" "complex:This is a test""#;
        let result = Lexer::parse(input.into());
        let tokens = vec![
            Token::Ident("author:name".into()),
            Token::Ident("key:va&lue".into()),
            Token::Ident("complex:This is a test".into()),
        ];
        let ranges = vec![
            find(input, "author:name"),
            find(input, "key:va&lue"),
            find(input, "complex:This is a test"),
        ];
        assert_eq!(result.tokens, tokens);
        assert_eq!(result.ranges, ranges);
    }

    #[test]
    fn lexer_payload_tags() {
        let input = "score=500 & author:me & !favorite";
        let result = Lexer::parse(input.into());
        let tokens = vec![
            Token::Ident("score".into()),
            Token::Equal,
            Token::Payload("500".into()),
            Token::And,
            Token::Ident("author:me".into()),
            Token::And,
            Token::Not,
            Token::Ident("favorite".into()),
        ];
        let ranges = vec![
            find(input, "score"),
            find(input, "="),
            find(input, "500"),
            findn(input, "&", 0),
            find(input, "author:me"),
            findn(input, "&", 1),
            find(input, "!"),
            find(input, "favorite"),
        ];
        assert_eq!(result.tokens, tokens);
        assert_eq!(result.ranges, ranges);
    }

    #[test]
    fn numerical() {
        let input = "-10.5_2:3";
        let result = Lexer::parse(input.into());
        let tokens = vec![Token::Payload("-10.5_2:3".into())];
        let ranges = vec![Span::new(0, input.len())];
        assert_eq!(result.tokens, tokens);
        assert_eq!(result.ranges, ranges);
    }

    #[test]
    fn no_space() {
        let input = "a!=b";
        let result = Lexer::parse(input.into());
        let tokens = vec![
            Token::Ident("a".into()),
            Token::NotEqual,
            Token::Payload("b".into()),
        ];
        let ranges = vec![find(input, "a"), find(input, "!="), find(input, "b")];
        assert_eq!(result.tokens, tokens);
        assert_eq!(result.ranges, ranges);
    }

    #[test]
    fn logical() {
        let input = "value BETWEEN 1 AND 5";
        let result = Lexer::parse(input.into());
        let tokens = vec![
            Token::Ident("value".into()),
            Token::Between,
            Token::Payload("1".into()),
            Token::BetweenAnd,
            Token::Payload("5".into()),
        ];
        let ranges = vec![
            find(input, "value"),
            find(input, "BETWEEN"),
            find(input, "1"),
            find(input, "AND"),
            find(input, "5"),
        ];
        assert_eq!(result.tokens, tokens);
        assert_eq!(result.ranges, ranges);
    }

    #[test]
    fn identifier() {
        let input = "!NOT_A-TOKEN";
        let result = Lexer::parse(input.into());
        let tokens = vec![Token::Not, Token::Ident("NOT_A-TOKEN".into())];
        let ranges = vec![find(input, "!"), find(input, "NOT_A-TOKEN")];
        assert_eq!(result.tokens, tokens);
        assert_eq!(result.ranges, ranges);
    }

    #[test]
    fn comparison_chaining() {
        let input = "x<=1000 OR y>=2000";
        let result = Lexer::parse(input.into());
        let tokens = vec![
            Token::Ident("x".into()),
            Token::LessOrEqual,
            Token::Payload("1000".into()),
            Token::Or,
            Token::Ident("y".into()),
            Token::GreaterOrEqual,
            Token::Payload("2000".into()),
        ];
        let ranges = vec![
            find(input, "x"),
            find(input, "<="),
            find(input, "1000"),
            find(input, "OR"),
            find(input, "y"),
            find(input, ">="),
            find(input, "2000"),
        ];
        assert_eq!(result.tokens, tokens);
        assert_eq!(result.ranges, ranges);
    }

    #[test]
    fn invalid_numerical_token() {
        let input = "--123";
        let result = Lexer::parse(input.into());
        let tokens = vec![Token::ExistNot, Token::Payload("-123".into())];
        let ranges = vec![find(input, "-"), find(input, "-123")];
        assert_eq!(result.tokens, tokens);
        assert_eq!(result.ranges, ranges);
    }

    #[test]
    fn identifier_breaking_sequence() {
        let input = "foo!bar";
        let result = Lexer::parse(input.into());
        let tokens = vec![
            Token::Ident("foo".into()),
            Token::Not,
            Token::Ident("bar".into()),
        ];
        let ranges = vec![find(input, "foo"), find(input, "!"), find(input, "bar")];
        assert_eq!(result.tokens, tokens);
        assert_eq!(result.ranges, ranges);
    }
}
