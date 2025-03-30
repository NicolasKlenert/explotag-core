use std::str::FromStr;

use crate::database::tag::{manager::TagManager, none::NoPayload, Payload, Tag};

use super::{
    lexer::{Lexer, Token},
    ParseError,
};

/** Parse Insertion Query */
pub struct InsertionParser<'a, T> {
    tokens: Vec<Token>,
    head: usize,
    tagmanager: &'a T,
    tags: Vec<Tag>,
}

impl<'a, T> InsertionParser<'a, T>
where
    T: TagManager,
{
    pub fn parse(tagmanager: &'a T, query: &'a str) -> Result<Vec<Tag>, ParseError> {
        Self::new(tagmanager, query).build()
    }

    pub fn new(tagmanager: &'a T, query: &'a str) -> Self {
        InsertionParser {
            tokens: Lexer::parse(query),
            head: 0,
            tagmanager,
            tags: Vec::new(),
        }
    }

    pub fn build(mut self) -> Result<Vec<Tag>, ParseError> {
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

    fn insert(tagmanager: &T, name: &str, payload: Payload) -> Tag {
        todo!()
    }
}
