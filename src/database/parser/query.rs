use crate::database::{
    query::{
        condition::{QueryConditionToken, TagConditionQuery},
        relation::Relation,
        tag, Query, QueryTagToken,
    },
    tag::{manager::TagManager, Payload, PayloadType, TagId},
};

use super::{
    lexer::{Token, TokenizeStringExtTrait, TokenizedString},
    ParseError,
};

pub struct QueryParser<'a, T> {
    tokens: TokenizedString,
    tagmanager: &'a T,
    head: usize,
    boolean_connection: bool,
    bracket_count: usize,
    query: Query,
}

impl<'a, T> QueryParser<'a, T>
where
    T: TagManager,
{
    pub fn parse(tagmanager: &'a T, query: &'a str) -> Query {
        Self::new(tagmanager, query).build()
    }

    pub fn new(tagmanager: &'a T, query: &'a str) -> Self {
        QueryParser {
            tokens: query.tokenize(),
            tagmanager,
            head: 0,
            boolean_connection: true,
            bracket_count: 0,
            query: Query::default(),
        }
    }

    pub fn build(mut self) -> Query {
        while let Some(token) = self.tokens.get(self.head) {
            match token {
                Token::Ident(_) => {
                    self.check_boolean_connection();
                    let tag = QueryTagToken::Tag(self.tag());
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
                        self.query.push_err(ParseError::critical(
                            self.tokens.span(self.head),
                            "Ignoring closing bracket. Nothing to close.".into(),
                        ));
                        continue;
                    }
                    self.bracket_count += 1;
                    self.query.push(QueryTagToken::RightParenthesis)
                }
                Token::ExistNot | Token::Not => {
                    self.check_boolean_connection();
                    self.query.push(QueryTagToken::Not)
                }
                Token::And => {
                    self.set_boolean_connection(QueryTagToken::And);
                }
                Token::Or => {
                    self.set_boolean_connection(QueryTagToken::Or);
                }
                Token::Sort => todo!(),
                _ => {
                    // return Err(ParseError::NoTagForCondition)
                    self.query.push_err(ParseError::critical(
                        self.tokens.span(self.head),
                        "Another token expected".into(),
                    ));
                }
            }
            self.head += 1;
        }
        self.query
    }

    fn check_boolean_connection(&mut self) {
        if !self.boolean_connection {
            self.query.push(QueryTagToken::And);
            self.boolean_connection = true;
        }
    }

    fn set_boolean_connection(&mut self, conn: QueryTagToken) {
        if self.boolean_connection {
            self.query.push_err(ParseError::critical(
                self.tokens.span(self.head),
                "Ignoring second boolean connection. Already set one".into(),
            ));
            self.boolean_connection = true;
        } else {
            self.query.push(conn);
        }
    }

    fn tag(&mut self) -> TagConditionQuery {
        // find location of next tag or end -> strictly speaking this is only necessary when we allow for multiple conditions
        let mut next_tag = self.head + 1;
        // while let Some(tag) = self.tokens.get(next_tag)
        //     && !matches!(tag, Token::Ident(_))
        while next_tag < self.tokens.number_of_tokens()
            && !matches!(self.tokens.get(next_tag).unwrap(), Token::Ident(_))
        {
            next_tag += 1;
        }
        // find last condition if there is one
        let mut last_cond = next_tag - 1;
        while last_cond > self.head
            && !matches!(self.tokens.get(last_cond).unwrap(), Token::Numerical(_))
        {
            last_cond -= 1;
        }
        let from = self.head;
        self.head = last_cond;
        Self::parse_tag(&self.tokens.tokens()[from..=last_cond], self.tagmanager)
    }

    pub fn parse_tag(tokens: &[Token], tagmanager: &'a T) -> TagConditionQuery {
        let Token::Ident(name) = &tokens[0] else {
            return;
            // this path should never happen... -> still we must return a TagConditionQuery
            // return Err(ParseError::NoTagForCondition);
        };

        let (id, payload_type) = tagmanager.get(name).ok_or(ParseError::InvalidTagName)?;

        ConditionParser::parse(&tokens[1..], id, payload_type)
    }
}

pub struct ConditionParser<'a> {
    tokens: &'a [Token],
    payload_type: PayloadType,
    tag: TagConditionQuery,
    negation: bool,
    boolean_connection: bool,
    bracket_count: usize,
}

impl<'a> ConditionParser<'a> {
    fn new(tokens: &'a [Token], tag: TagId, payload_type: PayloadType) -> ConditionParser<'a> {
        Self {
            tokens,
            payload_type,
            tag: TagConditionQuery::new(tag, payload_type),
            negation: false,
            boolean_connection: true,
            bracket_count: 0,
        }
    }

    fn advance(&mut self) {
        self.tokens = &self.tokens[1..];
    }

    fn advance_by(&mut self, offset: usize) {
        self.tokens = &self.tokens[offset..]
    }

    pub fn parse(
        tokens: &'a [Token],
        tag: TagId,
        payload_type: PayloadType,
    ) -> Result<TagConditionQuery, ParseError> {
        let mut parser = Self::new(tokens, tag, payload_type);

        if payload_type == PayloadType::None && tokens.is_empty() {
            return Ok(parser.tag);
        } else if payload_type == PayloadType::None || tokens.is_empty() {
            return Err(ParseError::InvalidPayload);
        }

        parser.build()?;
        Ok(parser.tag)
    }

    fn check_boolean_connection(&mut self) {
        if !self.boolean_connection {
            self.tag.push(QueryConditionToken::Or);
            self.boolean_connection = true;
        }
    }

    fn set_boolean_connection(&mut self) -> Result<(), ParseError> {
        if self.boolean_connection {
            return Err(ParseError::TooManyBooleanConnections);
        }
        self.boolean_connection = true;
        Ok(())
    }

    fn build(&mut self) -> Result<(), ParseError> {
        while !self.tokens.is_empty() {
            match &self.tokens[0] {
                Token::BracketOpen => {
                    self.check_boolean_connection();
                    self.bracket_count += 1;
                    self.tag.push(QueryConditionToken::LeftParenthesis);
                    self.advance();
                }
                Token::BracketClose => {
                    if self.bracket_count == 0 {
                        return Err(ParseError::InvalidBrackets);
                    }
                    self.bracket_count -= 1;
                    self.tag.push(QueryConditionToken::RightParenthesis);
                    self.advance();
                }
                Token::Not => self.not()?,
                Token::And => {
                    self.tag.push(QueryConditionToken::And);
                    self.set_boolean_connection()?;
                    self.advance();
                }
                Token::Or => {
                    self.tag.push(QueryConditionToken::Or);
                    self.set_boolean_connection()?;
                    self.advance();
                }
                Token::Equal
                | Token::NotEqual
                | Token::Less
                | Token::LessOrEqual
                | Token::Greater
                | Token::GreaterOrEqual
                | Token::Between => self.relation()?,
                _ => return Err(ParseError::InvalidPayload),
            }
        }
        Ok(())
    }

    fn not(&mut self) -> Result<(), ParseError> {
        self.check_boolean_connection();
        if Token::Not == self.tokens[0] {
            self.advance();
            self.negation = !self.negation;
        }
        self.relation()?;
        Ok(())
    }

    fn relation(&mut self) -> Result<(), ParseError> {
        if self.tokens.is_empty() {
            return Err(ParseError::InvalidPayload);
        }
        self.check_boolean_connection();
        match self.tokens[0] {
            Token::Equal
            | Token::NotEqual
            | Token::Less
            | Token::LessOrEqual
            | Token::Greater
            | Token::GreaterOrEqual => self.unary_relation()?,
            Token::Between => self.between()?,
            _ => return Err(ParseError::InvalidPayload),
        };
        self.negation = false;
        self.boolean_connection = false;
        Ok(())
    }

    fn unary_relation(&mut self) -> Result<(), ParseError> {
        if self.tokens.len() < 2 {
            return Err(ParseError::InvalidPayload);
        }
        let relation = match self.tokens[0] {
            Token::Equal => Relation::Equal,
            Token::NotEqual => Relation::NotEqual,
            Token::Less => Relation::Less,
            Token::LessOrEqual => Relation::LessOrEqual,
            Token::Greater => Relation::Greater,
            Token::GreaterOrEqual => Relation::GreaterOrEqual,
            _ => return Err(ParseError::InvalidPayload),
        }
        .negate_if(self.negation);

        let payload = Self::payload(&self.tokens[1], self.payload_type)?;
        self.tag.push(QueryConditionToken::Relation(relation));
        self.tag.push(QueryConditionToken::Payload(payload));
        self.advance_by(2);
        Ok(())
    }

    fn between(&mut self) -> Result<(), ParseError> {
        if self.tokens.len() < 4 {
            return Err(ParseError::InvalidPayload);
        }
        if self.tokens[2] != Token::And {
            return Err(ParseError::InvalidPayload);
        }
        self.tag.push(QueryConditionToken::Relation(
            Relation::GreaterOrEqual.negate_if(self.negation),
        ));
        self.tag.push(QueryConditionToken::Payload(Self::payload(
            &self.tokens[1],
            self.payload_type,
        )?));
        self.tag.push(QueryConditionToken::Relation(
            Relation::LessOrEqual.negate_if(self.negation),
        ));
        self.tag.push(QueryConditionToken::Payload(Self::payload(
            &self.tokens[3],
            self.payload_type,
        )?));
        self.advance_by(4);
        Ok(())
    }

    fn payload(token: &Token, payload_type: PayloadType) -> Result<Payload, ParseError> {
        let Token::Numerical(number) = token else {
            return Err(ParseError::InvalidPayload);
        };
        payload_type.parse(number)
    }
}

#[cfg(test)]
mod tests {
    use smallvec::smallvec;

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

        fn get_name(&self, _: TagId) -> String {
            unreachable!()
        }

        fn create(&self, _: &str, _: PayloadType) -> TagId {
            unreachable!()
        }

        fn delete(&self, _: TagId) {
            unreachable!()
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
        let result = QueryParser::parse_tag(&tokens, &manager).expect("tag parsing error");
        let expected = TagConditionQuery {
            tag: 27.into(),
            payload_type: PayloadType::Score,
            conditions: smallvec![
                QueryConditionToken::Relation(Relation::Equal),
                QueryConditionToken::Payload(Payload::Score(Score::with_rating(500.0)))
            ],
        };
        assert_eq!(result, expected);
    }

    #[test]
    fn parser_one_tag() {
        let input = "score=500";
        let manager = MockTagmanager::new();
        let result = QueryParser::parse(&manager, input).expect("should not have an error");
        let expected = Query::with_tokens(vec![QueryTagToken::Tag(TagConditionQuery {
            tag: 27.into(),
            payload_type: PayloadType::Score,
            conditions: smallvec![
                QueryConditionToken::Relation(Relation::Equal),
                QueryConditionToken::Payload(Payload::Score(Score::with_rating(500.0)))
            ],
        })]);
        assert_eq!(result, expected);
    }

    #[test]
    fn parser_multiple() {
        let input = "score=500 & author:me & !favorite";
        let manager = MockTagmanager::new();
        let result = QueryParser::parse(&manager, input).expect("should not have an error");
        let expected = Query::with_tokens(vec![
            QueryTagToken::Tag(TagConditionQuery {
                tag: 27.into(),
                payload_type: PayloadType::Score,
                conditions: smallvec![
                    QueryConditionToken::Relation(Relation::Equal),
                    QueryConditionToken::Payload(Payload::Score(Score::with_rating(500.0)))
                ],
            }),
            QueryTagToken::And,
            QueryTagToken::Tag(TagConditionQuery {
                tag: 42.into(),
                payload_type: PayloadType::None,
                conditions: smallvec![],
            }),
            QueryTagToken::And,
            QueryTagToken::Not,
            QueryTagToken::Tag(TagConditionQuery {
                tag: 105.into(),
                payload_type: PayloadType::None,
                conditions: smallvec![],
            }),
        ]);
        assert_eq!(result, expected);
    }

    #[test]
    fn parser_multiple_shorthand() {
        let input = "score=500 author:me !favorite";
        let manager = MockTagmanager::new();
        let result = QueryParser::parse(&manager, input).expect("should not have an error");
        let expected = Query::with_tokens(vec![
            QueryTagToken::Tag(TagConditionQuery {
                tag: 27.into(),
                payload_type: PayloadType::Score,
                conditions: smallvec![
                    QueryConditionToken::Relation(Relation::Equal),
                    QueryConditionToken::Payload(Payload::Score(Score::with_rating(500.0)))
                ],
            }),
            QueryTagToken::And,
            QueryTagToken::Tag(TagConditionQuery {
                tag: 42.into(),
                payload_type: PayloadType::None,
                conditions: smallvec![],
            }),
            QueryTagToken::And,
            QueryTagToken::Not,
            QueryTagToken::Tag(TagConditionQuery {
                tag: 105.into(),
                payload_type: PayloadType::None,
                conditions: smallvec![],
            }),
        ]);
        assert_eq!(result, expected);
    }
}
