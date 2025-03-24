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
    bracket_count: usize,
    query: Query,
}

impl<'a, T> Parser<'a, T>
where
    T: TagManager,
{
    pub fn parse(tagmanager: &'a T, query: &'a str) -> Result<Query, QueryBuilderError> {
        Self::new(tagmanager, query).build()
    }

    pub fn new(tagmanager: &'a T, query: &'a str) -> Self {
        Parser {
            tokens: Lexer::parse(query),
            tagmanager,
            head: 0,
            boolean_connection: true,
            bracket_count: 0,
            query: Query::new(),
        }
    }

    pub fn build(mut self) -> Result<Query, QueryBuilderError> {
        while self.head < self.tokens.len() {
            match &self.tokens[self.head] {
                Token::Ident(_) => {
                    self.check_boolean_connection();
                    let tag = QueryTagToken::Tag(self.tag()?);
                    self.query.push(tag);
                    self.boolean_connection = false;
                }
                Token::BracketOpen => {
                    self.check_boolean_connection();
                    self.bracket_count += 1;
                    self.query.push(QueryTagToken::LeftParenthesis)
                }
                Token::BracketClose => {
                    if self.bracket_count == 0 {
                        return Err(QueryBuilderError::InvalidBrackets);
                    }
                    self.bracket_count += 1;
                    self.query.push(QueryTagToken::RightParenthesis)
                }
                Token::ExistNot | Token::Not => {
                    self.check_boolean_connection();
                    self.query.push(QueryTagToken::Not)
                }
                Token::And => {
                    self.set_boolean_connection()?;
                    self.query.push(QueryTagToken::And)
                }
                Token::Or => {
                    self.set_boolean_connection()?;
                    self.query.push(QueryTagToken::Or)
                }
                Token::Sort => todo!(),
                _ => return Err(QueryBuilderError::NoTagForCondition),
            }
            self.head += 1;
        }
        Ok(self.query)
    }

    fn check_boolean_connection(&mut self) {
        if !self.boolean_connection {
            self.query.push(QueryTagToken::And);
            self.boolean_connection = true;
        }
    }

    fn set_boolean_connection(&mut self) -> Result<(), QueryBuilderError> {
        if self.boolean_connection {
            return Err(QueryBuilderError::TooManyBooleanConnections);
        }
        self.boolean_connection = true;
        Ok(())
    }

    fn tag(&mut self) -> Result<TagQuery, QueryBuilderError> {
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
        let from = self.head;
        self.head = last_cond;
        Self::parse_tag(&self.tokens[from..=last_cond], self.tagmanager)
    }

    pub fn parse_tag(tokens: &[Token], tagmanager: &'a T) -> Result<TagQuery, QueryBuilderError> {
        let Token::Ident(name) = &tokens[0] else {
            return Err(QueryBuilderError::NoTagForCondition);
        };

        let (id, payload_type) = tagmanager
            .get(name)
            .ok_or(QueryBuilderError::InvalidTagName)?;

        let mut tag = TagQuery::new(id);
        tag.set_condition(Self::parse_condition(&tokens[1..], payload_type)?);

        Ok(tag)
    }

    fn parse_condition(
        tokens: &[Token],
        payload_type: PayloadType,
    ) -> Result<PayloadCondition, QueryBuilderError> {
        ConditionParser::parse(tokens, payload_type)
    }
}

pub struct ConditionParser {}

impl ConditionParser {
    pub fn parse(
        tokens: &[Token],
        payload_type: PayloadType,
    ) -> Result<PayloadCondition, QueryBuilderError> {
        if payload_type == PayloadType::None && tokens.len() == 0 {
            return Ok(PayloadCondition::None);
        }
        Self::not(tokens, payload_type)
    }

    fn not(
        tokens: &[Token],
        payload_type: PayloadType,
    ) -> Result<PayloadCondition, QueryBuilderError> {
        if tokens.len() == 0 {
            return Err(QueryBuilderError::InvalidPayload);
        }
        if Token::Not == tokens[0] {
            Ok(Self::relation(&tokens[1..], payload_type)?.negate())
        } else {
            Self::relation(tokens, payload_type)
        }
    }

    fn relation(
        tokens: &[Token],
        payload_type: PayloadType,
    ) -> Result<PayloadCondition, QueryBuilderError> {
        if tokens.len() == 0 {
            return Err(QueryBuilderError::InvalidPayload);
        }
        match tokens[0] {
            Token::Equal
            | Token::NotEqual
            | Token::Less
            | Token::LessOrEqual
            | Token::Greater
            | Token::GreaterOrEqual => Self::unary_relation(tokens, payload_type),
            Token::Between => Self::between(tokens, payload_type),
            _ => Err(QueryBuilderError::InvalidPayload),
        }
    }

    fn unary_relation(
        tokens: &[Token],
        payload_type: PayloadType,
    ) -> Result<PayloadCondition, QueryBuilderError> {
        if tokens.len() != 2 {
            return Err(QueryBuilderError::InvalidPayload);
        }
        let payload = Self::payload(&tokens[1], payload_type)?;

        Ok(match tokens[0] {
            Token::Equal => PayloadCondition::Equal(payload),
            Token::NotEqual => PayloadCondition::NotEqual(payload),
            Token::Less => PayloadCondition::Less(payload),
            Token::LessOrEqual => PayloadCondition::LessOrEqual(payload),
            Token::Greater => PayloadCondition::Greater(payload),
            Token::GreaterOrEqual => PayloadCondition::GreaterOrEqual(payload),
            _ => return Err(QueryBuilderError::InvalidPayload),
        })
    }

    fn between(
        tokens: &[Token],
        payload_type: PayloadType,
    ) -> Result<PayloadCondition, QueryBuilderError> {
        if tokens.len() != 4 {
            return Err(QueryBuilderError::InvalidPayload);
        }
        if tokens[2] != Token::And {
            return Err(QueryBuilderError::InvalidPayload);
        }
        Ok(PayloadCondition::Between(
            Self::payload(&tokens[1], payload_type)?,
            Self::payload(&tokens[3], payload_type)?,
        ))
    }

    fn payload(token: &Token, payload_type: PayloadType) -> Result<Payload, QueryBuilderError> {
        let Token::Numerical(number) = token else {
            return Err(QueryBuilderError::InvalidPayload);
        };
        payload_type.parse(number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::tag::{score::Score, TagId};

    struct MockTagmanager {}
    impl MockTagmanager {
        pub fn new() -> Self {
            Self {}
        }
    }

    impl TagManager for MockTagmanager {
        fn get(&self, name: &str) -> Option<(TagId, PayloadType)> {
            match name {
                "score" => Some((27.into(), PayloadType::Score)),
                "author:me" => Some((42.into(), PayloadType::None)),
                "favorite" => Some((105.into(), PayloadType::None)),
                _ => None,
            }
        }
    }

    #[test]
    fn tag_parser() {
        let tokens = vec![
            Token::Ident("score".into()),
            Token::Equal,
            Token::Numerical("500".into()),
        ];
        let manager = MockTagmanager::new();
        let result = Parser::parse_tag(&tokens, &manager).expect("tag parsing error");
        let expected = TagQuery {
            tag: 27.into(),
            condition: PayloadCondition::Equal(Payload::Score(Score::with_rating(500.0))),
        };
        assert_eq!(result, expected);
    }

    #[test]
    fn condition_parser() {
        let tokens = vec![Token::Equal, Token::Numerical("500".into())];
        let result =
            ConditionParser::parse(&tokens, PayloadType::Score).expect("should not have an error");
        let expected = PayloadCondition::Equal(Payload::Score(Score::with_rating(500.0)));
        assert_eq!(result, expected);
    }

    #[test]
    fn parser_one_tag() {
        let input = "score=500";
        let manager = MockTagmanager::new();
        let result = Parser::parse(&manager, input).expect("should not have an error");
        let expected = Query::with_tokens(vec![QueryTagToken::Tag(TagQuery {
            tag: 27.into(),
            condition: PayloadCondition::Equal(Payload::Score(Score::with_rating(500.0))),
        })]);
        assert_eq!(result, expected);
    }

    #[test]
    fn parser_multiple() {
        let input = "score=500 & author:me & !favorite";
        let manager = MockTagmanager::new();
        let result = Parser::parse(&manager, input).expect("should not have an error");
        let expected = Query::with_tokens(vec![
            QueryTagToken::Tag(TagQuery {
                tag: 27.into(),
                condition: PayloadCondition::Equal(Payload::Score(Score::with_rating(500.0))),
            }),
            QueryTagToken::And,
            QueryTagToken::Tag(TagQuery {
                tag: 42.into(),
                condition: PayloadCondition::None,
            }),
            QueryTagToken::And,
            QueryTagToken::Not,
            QueryTagToken::Tag(TagQuery {
                tag: 105.into(),
                condition: PayloadCondition::None,
            }),
        ]);
        assert_eq!(result, expected);
    }

    #[test]
    fn parser_multiple_shorthand() {
        let input = "score=500 author:me !favorite";
        let manager = MockTagmanager::new();
        let result = Parser::parse(&manager, input).expect("should not have an error");
        let expected = Query::with_tokens(vec![
            QueryTagToken::Tag(TagQuery {
                tag: 27.into(),
                condition: PayloadCondition::Equal(Payload::Score(Score::with_rating(500.0))),
            }),
            QueryTagToken::And,
            QueryTagToken::Tag(TagQuery {
                tag: 42.into(),
                condition: PayloadCondition::None,
            }),
            QueryTagToken::And,
            QueryTagToken::Not,
            QueryTagToken::Tag(TagQuery {
                tag: 105.into(),
                condition: PayloadCondition::None,
            }),
        ]);
        assert_eq!(result, expected);
    }
}
