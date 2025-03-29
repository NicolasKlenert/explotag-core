use std::str::FromStr;

use crate::database::{
    query::insert::TagInsert,
    tag::{manager::TagManager, none::NoPayload, Payload},
};

use super::{
    lexer::{Lexer, Token},
    ParseError,
};

/** Parse Insertion Query */
pub struct InsertionParser<'a, T> {
    tokens: Vec<Token>,
    head: usize,
    tagmanager: &'a mut T,
    tags: Vec<TagInsert>,
}

impl<'a, T> InsertionParser<'a, T>
where
    T: TagManager,
{
    pub fn parse(tagmanager: &'a mut T, query: &'a str) -> Result<Vec<TagInsert>, ParseError> {
        Self::new(tagmanager, query).build()
    }

    pub fn new(tagmanager: &'a mut T, query: &'a str) -> Self {
        InsertionParser {
            tokens: Lexer::parse(query),
            head: 0,
            tagmanager,
            tags: Vec::new(),
        }
    }

    pub fn build(mut self) -> Result<Vec<TagInsert>, ParseError> {
        while let Some(Token::Ident(name)) = self.tokens.get(self.head) {
            self.head += 1;
            if self.tokens.get(self.head) != Some(&Token::Equal) {
                self.tags.push(Self::insert(
                    self.tagmanager,
                    name,
                    Payload::None(NoPayload::new()),
                ));
                continue;
            }
            self.head += 1;
            let Some(Token::Numerical(data)) = self.tokens.get(self.head) else {
                return Err(ParseError::InvalidPayload);
            };
            self.tags.push(Self::insert(
                self.tagmanager,
                name,
                Payload::from_str(data).map_err(|_| ParseError::InvalidPayload)?,
            ));
        }
        Ok(self.tags)
    }

    fn insert(tagmanager: &mut T, name: &str, payload: Payload) -> TagInsert {
        todo!()
    }
}
