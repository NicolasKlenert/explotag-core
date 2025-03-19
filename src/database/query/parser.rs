use crate::database::tag::manager::TagManager;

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

pub struct Parser<'a, T> {
    lexer: Lexer<'a>,
    tagmanager: &'a T,
}

impl<'a, T> Parser<'a, T> {
    pub fn new(tagmanager: &'a T, s: &'a str) -> Self {
        Parser {
            lexer: Lexer::new(s),
            tagmanager,
        }
    }
}

impl<'a, T> Iterator for Parser<'a, T>
where
    T: TagManager,
{
    type Item = QueryElement;

    fn next(&mut self) -> Option<Self::Item> {
        todo!()
    }
}
