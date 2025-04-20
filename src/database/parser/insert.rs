use std::str::FromStr;

use crate::database::tag::{manager::TagManager, none::NoPayload, Payload, TagId};
use smartstring::alias::String;

use super::{
    lexer::{Lexer, Token, TokenizeStringExtTrait, TokenizedString},
    ParseError,
};

/**
 * Insertion Tag can either be a positive Tag (with payload) or a negated tag (we should remove the tag) represented by None.
 */
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InsertionTagName {
    tagname: String,
    payload: Option<Payload>,
}

impl InsertionTagName {
    pub fn tag(name: String) -> InsertionTagName {
        Self {
            tagname: name,
            payload: Some(Payload::None(NoPayload::new())),
        }
    }

    pub fn remove(name: String) -> InsertionTagName {
        Self {
            tagname: name,
            payload: None,
        }
    }

    pub fn data(name: String, payload: Payload) -> InsertionTagName {
        Self {
            tagname: name,
            payload: Some(payload),
        }
    }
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
    source: TokenizedString,
    head: usize,
    tags: Vec<InsertionTagName>,
}

impl InsertionParser {
    pub fn parse(query: String) -> Result<Vec<InsertionTagName>, ParseError> {
        Self::new(query).build()
    }

    pub fn new(query: String) -> Self {
        //TODO: use TokenizedString instead of tokens!
        InsertionParser {
            source: query.tokenize(),
            head: 0,
            tags: Vec::new(),
        }
    }

    pub fn build(mut self) -> Result<Vec<InsertionTagName>, ParseError> {
        let mut inverse = false;
        loop {
            match self.source.tokens().get(self.head) {
                Some(Token::Ident(name)) => {
                    self.head += 1;
                    if self.source.tokens().get(self.head) != Some(&Token::Equal) {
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
                    let Some(Token::Numerical(data)) = self.source.tokens().get(self.head) else {
                        return Err(ParseError::InvalidPayload);
                    };
                    self.tags.push(InsertionTagName::from_raw(
                        name.clone(),
                        Some(Payload::from_str(data).map_err(|_| ParseError::InvalidPayload)?),
                    ));
                }
                Some(Token::Not) | Some(Token::ExistNot) => {
                    if inverse {
                        return Err(ParseError::InvalidNegation);
                    } else {
                        inverse = true;
                    }
                }
                Some(Token::Equal) => return Err(ParseError::MissingIdentifier),
                // Some(Token::Numerical(_)) => return Err(ParseError::InvalidIdentifier),
                Some(_) => return Err(ParseError::InvalidIdentifier),
                None => return Ok(self.tags),
            };
            self.head += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::database::tag::date::Date;

    use super::*;

    #[test]
    fn basic_identifiers() {
        let input = "foo bar baz";
        let result = InsertionParser::parse(input.into()).unwrap();
        assert_eq!(
            result,
            vec![
                InsertionTagName::tag("foo".into()),
                InsertionTagName::tag("bar".into()),
                InsertionTagName::tag("baz".into())
            ]
        )
    }

    #[test]
    fn numerical_tag() {
        let input = "date=2025-01-01";
        let result = InsertionParser::parse(input.into()).unwrap();
        assert_eq!(
            result,
            vec![InsertionTagName::data(
                "date".into(),
                Payload::Date(Date::new(2025u16, 1u8, 1u8).unwrap())
            )]
        )
    }

    #[test]
    fn invalid_payload() {
        //TODO: check range of invalid payload! (and explanation)
        let input = "date=-10.5_2:3";
        let result = InsertionParser::parse(input.into()).unwrap_err();
        assert_eq!(result, ParseError::InvalidPayload);

        let input = "date=baz";
        let result = InsertionParser::parse(input.into()).unwrap_err();
        assert_eq!(result, ParseError::InvalidPayload);

        let input = "date=";
        let result = InsertionParser::parse(input.into()).unwrap_err();
        assert_eq!(result, ParseError::InvalidPayload);
    }

    #[test]
    fn exist_not() {
        let input = "-foo";
        let result = InsertionParser::parse(input.into()).unwrap();
        assert_eq!(result, vec![InsertionTagName::remove("foo".into())]);

        let input = "--foo";
        let result = InsertionParser::parse(input.into()).unwrap_err();
        assert_eq!(result, ParseError::InvalidNegation);
    }

    #[test]
    fn invalid_ident() {
        let input = "-=2025";
        let result = InsertionParser::parse(input.into()).unwrap_err();
        assert_eq!(result, ParseError::MissingIdentifier);

        let input = "=2025";
        let result = InsertionParser::parse(input.into()).unwrap_err();
        assert_eq!(result, ParseError::MissingIdentifier);

        let input = "2025";
        let result = InsertionParser::parse(input.into()).unwrap_err();
        assert_eq!(result, ParseError::InvalidIdentifier);

        let input = "&";
        let result = InsertionParser::parse(input.into()).unwrap_err();
        assert_eq!(result, ParseError::InvalidIdentifier);

        let input = "foo 2025";
        let result = InsertionParser::parse(input.into()).unwrap_err();
        assert_eq!(result, ParseError::InvalidIdentifier);
    }
}
