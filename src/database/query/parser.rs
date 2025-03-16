use serde_json::map::Iter;

/**
 * After the Lexer, we need to flatten the tokens.
 * - check the id of all identifiers
 * - reduce tokens if necessary (less + equal = lessEqual)
 * - parse data which depends on the database
 * - return query elements
 */
use super::{
    element::QueryElement,
    lexer::{Lexer, Token},
};

pub struct Parser<'a> {
    lexer: Lexer<'a>,
}

impl<'a> Parser<'a> {
    pub fn new(s: &'a str) -> Self {
        Parser {
            lexer: Lexer::new(s),
        }
    }

    // pub fn next_element(&mut self) -> Option<QueryElement> {
    //     None
    // }

    // pub fn build(mut self) -> Result<Query, ()> {
    //     while let Some(token) = self.lexer.next_token() {
    //         // we first assume a NOT or an identifier
    //         match token {
    //             Token::Ident(ident) => {}
    //             Token::Not | Token::ExistNot => {}
    //             _ => {}
    //         }
    //     }
    //     Ok(self.query)
    // }
}

impl<'a> Iterator for Parser<'a> {
    type Item = QueryElement;

    fn next(&mut self) -> Option<Self::Item> {
        todo!()
    }
}
