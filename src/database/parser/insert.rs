use std::str::FromStr;

use crate::database::tag::{manager::TagManager, none::NoPayload, Payload, TagId};
use smartstring::alias::String;

use super::{
    lexer::{Lexer, Token},
    ParseError,
};

/**
 * Insertion Tag can either be a positive Tag (with payload) or a negated tag (we should remove the tag) represented by None.
 */
pub struct InsertionTagName {
    tagname: String,
    payload: Option<Payload>,
}

pub struct InsertionTagId {
    tagid: TagId,
    payload: Option<Payload>,
}

impl InsertionTagName {
    pub fn from_raw(tagname: String, payload: Option<Payload>) -> Self {
        Self { tagname, payload }
    }

    pub fn name(&self) -> &str {
        &self.tagname
    }

    pub fn payload(&self) -> Option<&Payload> {
        self.payload.as_ref()
    }

    pub fn resolve<T>(self, tagmanager: &T) -> Result<InsertionTagId, ParseError>
    where
        T: TagManager,
    {
        if let Some(payload) = &self.payload {
            let tagid = tagmanager
                .get_or_create(&self.tagname, payload.discriminant())
                .ok_or(ParseError::InvalidPayload)?;
            Ok(InsertionTagId {
                tagid,
                payload: self.payload,
            })
        } else {
            let tagid = tagmanager
                .get(&self.tagname)
                .ok_or(ParseError::InvalidTagName)?
                .0;
            Ok(InsertionTagId {
                tagid,
                payload: self.payload,
            })
        }
    }
}

impl InsertionTagId {
    pub fn id(&self) -> TagId {
        self.tagid
    }

    pub fn payload(&self) -> Option<&Payload> {
        self.payload.as_ref()
    }
}

/** Parse Insertion Query */
pub struct InsertionParser {
    tokens: Vec<Token>,
    head: usize,
    tags: Vec<InsertionTagName>,
}

impl InsertionParser {
    pub fn parse(query: &str) -> Result<Vec<InsertionTagName>, ParseError> {
        Self::new(query).build()
    }

    pub fn new(query: &str) -> Self {
        //TODO: use TokenizedString instead of tokens!
        InsertionParser {
            tokens: Lexer::parse_str(query),
            head: 0,
            tags: Vec::new(),
        }
    }

    pub fn build(mut self) -> Result<Vec<InsertionTagName>, ParseError> {
        let mut inverse = false;
        loop {
            match self.tokens.get(self.head) {
                Some(Token::Ident(name)) => {
                    self.head += 1;
                    if self.tokens.get(self.head) != Some(&Token::Equal) {
                        if inverse {
                            inverse = false;
                            self.tags
                                .push(InsertionTagName::from_raw(name.clone(), None));
                        } else {
                            self.tags.push(InsertionTagName::from_raw(
                                name.clone(),
                                Some(Payload::None(NoPayload::new())),
                            ));
                        }
                        continue;
                    } else if inverse {
                        return Err(ParseError::InvalidNegation);
                    }
                    self.head += 1;
                    let Some(Token::Numerical(data)) = self.tokens.get(self.head) else {
                        return Err(ParseError::InvalidPayload);
                    };
                    self.tags.push(InsertionTagName::from_raw(
                        name.clone(),
                        Some(Payload::from_str(data).map_err(|_| ParseError::InvalidPayload)?),
                    ));
                }
                Some(Token::Not) | Some(Token::ExistNot) => {
                    inverse = !inverse;
                }
                _ => return Ok(self.tags),
            };
            self.head += 1;
        }
    }
}
