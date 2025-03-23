use tokio::task::Id;

use super::{
    builder::QueryBuilderError,
    condition::{PayloadCondition, PayloadConditionType, QueryContextBound},
    element::QueryElement,
    lexer::{Lexer, Token},
    Query, TagQuery,
};
use crate::database::tag::{manager::TagManager, Payload, PayloadType};
use crate::database::{
    query::QueryTagToken,
    tag::{date::Date, RangedFromStr},
};

/**
 * After the Lexer, we need to flatten the tokens.
 * - check the id of all identifiers
 * - reduce tokens if necessary (negating conditions for example)
 * - parse data which depends on the database
 * - return query elements
 */
pub struct Parser<'a, T> {
    tokens: Vec<Token>,
    tagmanager: &'a T,
    head: usize,
    boolean_connection: bool,
    query: Query,
}

impl<'a, T> Parser<'a, T>
where
    T: TagManager,
{
    pub fn new(tagmanager: &'a T, query: &'a str) -> Self {
        Parser {
            tokens: Lexer::parse(query),
            tagmanager,
            head: 0,
            boolean_connection: true,
            query: Query::new(),
        }
    }

    pub fn build(mut self) -> Result<Query, QueryBuilderError> {
        while self.head < self.tokens.len() {
            match &self.tokens[self.head] {
                Token::Ident(_) => {
                    self.query.push(QueryTagToken::Tag(self.tag()?));
                }
                Token::BracketOpen => self.query.push(QueryTagToken::LeftParenthesis),
                Token::BracketClose => self.query.push(QueryTagToken::RightParenthesis),
                Token::ExistNot => self.query.push(QueryTagToken::Not),
                Token::Not => self.query.push(QueryTagToken::Not),
                Token::And => self.query.push(QueryTagToken::And),
                Token::Or => self.query.push(QueryTagToken::Or),
                Token::Sort => todo!(),
                _ => return Err(QueryBuilderError::NoTagForCondition),
            }
            self.head += 1;
        }
        Ok(self.query)
    }

    fn tag(&self) -> Result<TagQuery, QueryBuilderError> {
        // find location of next tag or end -> strictly speaking this is only necessary when we allow for multiple conditions
        let mut next_tag = self.head + 1;
        while next_tag < self.tokens.len() && !matches!(self.tokens[next_tag], Token::Ident(_)) {
            next_tag += 1;
        }
        // find last condition if there is one
        let mut last_cond = next_tag - 1;
        while last_cond > self.head && !matches!(self.tokens[last_cond], Token::Numerical(_)) {
            last_cond -= 1;
        }
        Self::parse_tag(&self.tokens[self.head..=last_cond], self.tagmanager)
    }

    pub fn parse_tag(tokens: &[Token], tagmanager: &'a T) -> Result<TagQuery, QueryBuilderError> {
        // get fileid and payloadtype
        if let Token::Ident(name) = &tokens[0] {
            if let Some((id, payload_type)) = tagmanager.get(name) {
                let mut tag = TagQuery::new(id);
                match payload_type {
                    PayloadType::None => {
                        if tokens.len() > 1 {
                            Err(QueryBuilderError::InvalidPayload)
                        } else {
                            Ok(tag)
                        }
                    }
                    PayloadType::Score => todo!(),
                    PayloadType::Date => todo!(),
                    PayloadType::Time => todo!(),
                    PayloadType::DateTime => todo!(),
                }
            } else {
                Err(QueryBuilderError::InvalidTagName)
            }
        } else {
            Err(QueryBuilderError::NoTagForCondition)
        }
    }
}
