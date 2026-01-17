use std::str::FromStr;

use crate::database::tag::{
    Payload, TagId,
    manager::{ManagerError, TagManager},
    none::NoPayload,
};
use smartstring::alias::String;
use time::error::Parse;

use super::{
    ParseError, ParseErrorKind,
    lexer::{Lexer, Token, TokenizeStringExtTrait, TokenizedString},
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

    pub fn name(&self) -> &str {
        &self.tagname
    }

    pub fn payload(&self) -> Option<&Payload> {
        self.payload.as_ref()
    }
}

impl TagResolve for InsertionTagName {
    type Target = InsertionTagId;

    fn resolve<T>(self, tagmanager: &T) -> Result<InsertionTagId, ParseErrorKind>
    where
        T: TagManager,
    {
        if let Some(payload) = &self.payload {
            let tagid = tagmanager
                .get_or_create(&self.tagname, payload.discriminant())
                .map_err(|err| match err {
                    ManagerError::DatabaseError => ParseErrorKind::DatabaseError,
                    ManagerError::IncongruentUpdate => ParseErrorKind::InvalidPayload,
                    ManagerError::NoSuchName => ParseErrorKind::InvalidTagName,
                    ManagerError::NameAlreadyExists
                    | ManagerError::InvalidID
                    | ManagerError::InvalidPayload => unreachable!(),
                })?;
            Ok(InsertionTagId {
                tagid,
                payload: self.payload,
            })
        } else {
            // TODO: check if we even want this or if we should use self.payload.unwrap_or(NoPayload)
            let tagid = tagmanager
                .get(&self.tagname)
                .map_err(|_| ParseErrorKind::InvalidTagName)?
                .0;
            Ok(InsertionTagId {
                tagid,
                payload: self.payload,
            })
        }
    }
}

#[derive(Debug)]
pub struct InsertionTagId {
    tagid: TagId,
    payload: Option<Payload>,
}

impl InsertionTagId {
    pub fn id(&self) -> TagId {
        self.tagid
    }

    pub fn payload(&self) -> Option<&Payload> {
        self.payload.as_ref()
    }
}

pub trait TagResolve {
    type Target;
    fn resolve<M: TagManager>(self, tagmanager: &M) -> Result<Self::Target, ParseErrorKind>;
}

#[derive(Debug)]
pub struct Insertion<T> {
    tokens: TokenizedString,
    tags: Vec<T>,
    errors: Vec<ParseError>,
}

impl<T> Insertion<T> {
    pub fn tags(&self) -> &Vec<T> {
        &self.tags
    }

    pub fn errors(&self) -> &Vec<ParseError> {
        &self.errors
    }
}

impl<T: TagResolve> Insertion<T> {
    pub fn resolve<M>(self, tagmanager: &M) -> Insertion<T::Target>
    where
        M: TagManager,
    {
        let mut tags = Vec::new();
        let mut errors = self.errors;
        for (index, tag) in self.tags.into_iter().enumerate() {
            match tag.resolve(tagmanager) {
                Ok(insertion) => {
                    tags.push(insertion);
                }
                Err(err) => {
                    errors.push(match err {
                        ParseErrorKind::DatabaseError => ParseError::critical(
                            self.tokens.span(index),
                            "Database encountered an error".into(),
                        ),
                        ParseErrorKind::InvalidPayload => ParseError::critical(
                            self.tokens.span(index),
                            "Payload has an invalid type".into(),
                        ),
                        ParseErrorKind::InvalidTagName => ParseError::critical(
                            self.tokens.span(index),
                            "Tagname does not exist".into(),
                        ),
                    });
                }
            }
        }
        Insertion::<T::Target> {
            tokens: self.tokens,
            tags,
            errors,
        }
    }
}

/** Parse Insertion Query */
pub struct InsertionParser {
    // insertion data
    source: TokenizedString,
    tags: Vec<InsertionTagName>,
    err: Vec<ParseError>,
    // parser data
    head: usize,
    inverse: bool,
    // panic: bool,
    start_token: Option<usize>,
}

impl InsertionParser {
    pub fn parse(query: String) -> Insertion<InsertionTagName> {
        Self::new(query).build()
    }

    pub fn new(query: String) -> Self {
        InsertionParser {
            source: query.tokenize(),
            tags: Vec::new(),
            err: Vec::new(),
            head: 0,
            inverse: false,
            start_token: None,
        }
    }

    pub fn build(mut self) -> Insertion<InsertionTagName> {
        loop {
            match self.source.tokens().get(self.head) {
                Some(Token::Ident(name)) => {
                    let start_token = self.start_token.take().unwrap_or(self.head);
                    self.head += 1;
                    if self.source.tokens().get(self.head) != Some(&Token::Equal) {
                        if self.inverse {
                            self.inverse = false;
                            self.tags.push(InsertionTagName::remove(name.clone()));
                        } else {
                            self.tags.push(InsertionTagName::tag(name.clone()));
                        }
                        continue;
                    } else if self.inverse {
                        let err = ParseError::critical(
                            self.source.span(self.head),
                            "Negation of Tag means delete. No assignment possible when deleting."
                                .into(),
                        );
                        // consume until we get to next start of another insertion (basically panic)
                        while !matches!(
                            self.source.tokens().get(self.head),
                            Some(Token::Ident(_)) | Some(Token::Not) | Some(Token::ExistNot)
                        ) {
                            self.head += 1;
                        }
                        self.err
                            .push(err.affected(self.source.area(start_token, self.head - 1)));
                        continue;
                    }
                    self.head += 1;
                    let Some(Token::Numerical(data)) = self.source.tokens().get(self.head) else {
                        self.err.push(
                            ParseError::critical(
                                self.source.span(self.head),
                                "Payload must be numerical. Wrong or missing Payload.".into(),
                            )
                            .extend(self.source.span(start_token)),
                        );
                        // we don't need to panic as we should already be at the end
                        continue;
                    };
                    match Payload::from_str(data) {
                        Ok(payload) => self
                            .tags
                            .push(InsertionTagName::data(name.clone(), payload)),
                        Err(_) => {
                            self.err.push(
                                ParseError::critical(
                                    self.source.span(self.head),
                                    "No valid payload type".into(),
                                )
                                .extend(self.source.span(start_token)),
                            );
                            // we don't need to panic as we should already be at the end
                            continue;
                        }
                    };
                }
                Some(Token::Not) | Some(Token::ExistNot) => {
                    self.start_token.get_or_insert(self.head);
                    if self.inverse {
                        self.err.push(ParseError::warning(
                            self.source.span(self.head),
                            "Double Negation".into(),
                        ));
                        self.inverse = false;
                    } else {
                        self.inverse = true;
                    }
                }
                Some(Token::Equal) => {
                    let err = ParseError::critical(
                        self.source.span(self.head),
                        "No tag to assign a payload to".into(),
                    );
                    // consume until we get to next start of another insertion (basically panic)
                    while !matches!(
                        self.source.tokens().get(self.head),
                        Some(Token::Ident(_)) | Some(Token::Not) | Some(Token::ExistNot)
                    ) {
                        self.head += 1;
                    }
                    self.err.push(err.extend(self.source.span(self.head - 1)));
                    continue;
                }
                // Some(Token::Numerical(_)) => return Err(ParseError::InvalidIdentifier),
                Some(_) => {
                    self.err.push(ParseError::critical(
                        self.source.span(self.head),
                        "Invalid Token for Insertion".into(),
                    ));
                    // self.err = Some(ParseErrorKind::InvalidIdentifier(self.head));
                    continue;
                }
                None => break,
            };
            self.head += 1;
        }
        Insertion::<InsertionTagName> {
            tokens: self.source,
            tags: self.tags,
            errors: self.err,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::database::{parser::Span, tag::date::Date};

    use super::*;

    #[test]
    fn basic_identifiers() {
        let input = "foo bar baz";
        let result = InsertionParser::parse(input.into());
        assert_eq!(
            result.tags(),
            &vec![
                InsertionTagName::tag("foo".into()),
                InsertionTagName::tag("bar".into()),
                InsertionTagName::tag("baz".into())
            ]
        );
        assert!(result.errors().is_empty());
    }

    #[test]
    fn numerical_tag() {
        let input = "date=2025-01-01";
        let result = InsertionParser::parse(input.into());
        assert_eq!(
            result.tags(),
            &vec![InsertionTagName::data(
                "date".into(),
                Payload::Date(Date::new(2025u16, 1u8, 1u8).unwrap())
            )]
        );
        assert!(result.errors().is_empty());
    }

    #[test]
    fn invalid_payload() {
        let input = "date=-10.5_2:3";
        let result = InsertionParser::parse(input.into());
        assert!(result.tags().is_empty());
        assert_eq!(result.errors().len(), 1);
        let error = result.errors().get(0).unwrap();
        assert_eq!(error.location(), Span::new(5, 14));
        assert_eq!(error.area(), Span::new(0, input.len()));

        let input = "date=baz";
        assert!(result.tags().is_empty());
        assert_eq!(result.errors().len(), 1);
        let error = result.errors().get(0).unwrap();
        assert_eq!(error.location(), Span::new(5, 8));
        assert_eq!(error.area(), Span::new(0, input.len()));

        let input = "date=";
        assert!(result.tags().is_empty());
        assert_eq!(result.errors().len(), 1);
        let error = result.errors().get(0).unwrap();
        assert_eq!(error.location(), Span::new(5, 5));
        assert_eq!(error.area(), Span::new(0, input.len()));
    }

    // #[test]
    // fn exist_not() {
    //     let input = "-foo";
    //     let result = InsertionParser::parse(input.into()).unwrap();
    //     assert_eq!(result.tags(), vec![InsertionTagName::remove("foo".into())]);

    //     let input = "--foo";
    //     let result = InsertionParser::parse(input.into()).unwrap_err();
    //     assert_eq!(result, ParseError::new(input.tokenize()).double_negation(1));
    // }

    // #[test]
    // fn invalid_ident() {
    //     let input = "-=2025";
    //     let result = InsertionParser::parse(input.into()).unwrap_err();
    //     assert_eq!(
    //         result,
    //         ParseError::new(input.tokenize()).missing_identifier(1)
    //     );

    //     let input = "=2025";
    //     let result = InsertionParser::parse(input.into()).unwrap_err();
    //     assert_eq!(
    //         result,
    //         ParseError::new(input.tokenize()).missing_identifier(0)
    //     );

    //     let input = "2025";
    //     let result = InsertionParser::parse(input.into()).unwrap_err();
    //     assert_eq!(
    //         result,
    //         ParseError::new(input.tokenize()).invalid_identifier(0)
    //     );

    //     let input = "&";
    //     let result = InsertionParser::parse(input.into()).unwrap_err();
    //     assert_eq!(
    //         result,
    //         ParseError::new(input.tokenize()).invalid_identifier(0)
    //     );

    //     let input = "foo 2025";
    //     let result = InsertionParser::parse(input.into()).unwrap_err();
    //     assert_eq!(
    //         result,
    //         ParseError::new(input.tokenize()).invalid_identifier(1)
    //     );
    // }
}
