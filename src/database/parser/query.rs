use crate::database::query::{Query, QueryTagToken, relation::Relation};

use super::{
    ParseError,
    lexer::{Token, TokenizeStringExtTrait, TokenizedString},
};

// TODO: Querys should be made simpler, to facilitate a better experience.
// TODO: for now we just have: tag [condition] where the conditions MUST be singular
// TODO: such there should be no confusion which condition is applied where
// TODO: Boolean operators are also easy: we have empty space (weak AND) we have OR and we have AND (strong AND).
// EXAMPLE: tag1 > 50 tag2 = "banana" OR tag2 = "apple" AND tag3 < 10
// EXAMPLE: is the same as tag1 > 50 AND (tag2="banana" OR (tag2 = "apple" AND tag3 < 10))
// EXAMPLE: if AND was an empty space: tag1 > 50 AND (tag2="banana" OR tag2="apple") AND tag3 < 10

// PARSING: how a string is parsed is dependent on the tag type AND the relation -> both together decide what happens
// PARSING: such each tag type should get functions/operations for each relation, which parses the payload?
// PARSING: better: each payload (with tag type) should say if the relation and string payload condition is true.
// PARSING: Such, each tag type should get a parse function with a relation enum and payload string...

// TODO: sort tag is not yet parsed! (we might want to use a NamedTag first in parsing)
pub struct QueryParser {
    tokens: TokenizedString,
    head: usize,
    boolean_connection: bool,
    bracket_count: usize,
    query: Query,
}

impl QueryParser {
    pub fn parse(query: &str) -> Query {
        Self::new(query).build()
    }

    pub fn new(query: &str) -> Self {
        QueryParser {
            tokens: query.tokenize(),
            head: 0,
            boolean_connection: true,
            bracket_count: 0,
            query: Query::default(),
        }
    }

    pub fn build(mut self) -> Query {
        while let Some(token) = self.tokens.get(self.head) {
            match token {
                Token::Ident(str) => {
                    let ident = QueryTagToken::StringTag(str.to_string());
                    self.check_boolean_connection();
                    self.query.push(ident);
                    // check for relation and payload
                    self.check_condition();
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
                    self.set_boolean_connection(QueryTagToken::ExplicitAnd);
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

    fn check_condition(&mut self) {
        let mut counter = 1;
        let mut negation = false;
        // check for negation
        if matches!(self.tokens.get(self.head + counter), Some(&Token::Not)) {
            counter += 1;
            negation = true;
        }
        let Some(token) = self.tokens.get(self.head + counter) else {
            return;
        };
        // check if we have a binary or unary or no relation
        match token {
            Token::Equal
            | Token::NotEqual
            | Token::Less
            | Token::LessOrEqual
            | Token::Greater
            | Token::GreaterOrEqual => self.check_unary_relation(counter, negation),
            Token::Between => self.check_binary_relation(counter, negation),
            Token::Numerical(_) => panic!("Payload without relation!"),
            _ => (),
        };
    }

    fn check_binary_relation(&mut self, counter: usize, negate: bool) {
        if self.head + counter + 3 >= self.tokens.number_of_tokens() {
            panic!("Abrupt end of between")
            // return Err(ParseError::InvalidPayload);
        }
        if self
            .tokens
            .get(self.head + counter + 2)
            .expect("checked before")
            != &Token::And
        {
            panic!("between without AND")
            // return Err(ParseError::InvalidPayload);
        }

        // copy the identifier
        let ident = self
            .query
            .pop()
            .expect("There should always be an identifier before relation");

        let payload1 = self
            .tokens
            .get(self.head + counter + 1)
            .expect("checked before")
            .get_value()
            .expect("invalid first payload")
            .to_owned();
        let payload2 = self
            .tokens
            .get(self.head + counter + 3)
            .expect("checked before")
            .get_value()
            .expect("invalid second payload")
            .to_owned();
        // we might want to check if it is an identifer!
        self.query.push(QueryTagToken::LeftParenthesis);
        self.query.push(ident.clone());
        self.query.push(QueryTagToken::Relation(
            Relation::GreaterOrEqual.negate_if(negate),
        ));
        self.query.push(QueryTagToken::StringPayload(payload1));
        self.query.push(QueryTagToken::ExplicitAnd);
        self.query.push(ident);
        self.query.push(QueryTagToken::Relation(
            Relation::LessOrEqual.negate_if(negate),
        ));
        self.query.push(QueryTagToken::StringPayload(payload2));
        self.query.push(QueryTagToken::RightParenthesis);
        self.head += counter + 3;
    }

    fn check_unary_relation(&mut self, mut counter: usize, negate: bool) {
        let relation = QueryTagToken::Relation(
            match self
                .tokens
                .get(self.head + counter)
                .expect("should be checked before")
            {
                Token::Equal => Relation::Equal,
                Token::NotEqual => Relation::NotEqual,
                Token::Less => Relation::Less,
                Token::LessOrEqual => Relation::LessOrEqual,
                Token::Greater => Relation::Greater,
                Token::GreaterOrEqual => Relation::GreaterOrEqual,
                _ => return,
            }
            .negate_if(negate),
        );
        counter += 1;
        let payload = match self.tokens.get(self.head + counter) {
            Some(Token::Ident(str)) | Some(Token::Numerical(str)) => {
                QueryTagToken::StringPayload(str.to_string())
            }
            _ => panic!("No Payload, but relation found!"),
        };
        self.query.push(relation);
        self.query.push(payload);
        self.head += counter;
    }

    fn check_boolean_connection(&mut self) {
        if !self.boolean_connection {
            self.query.push(QueryTagToken::ImplicitAnd);
            self.boolean_connection = true;
        }
    }

    fn set_boolean_connection(&mut self, conn: QueryTagToken) {
        if self.boolean_connection {
            self.query.push_err(ParseError::critical(
                self.tokens.span(self.head),
                "Ignoring second boolean connection. Already set one".into(),
            ));
        } else {
            self.boolean_connection = true;
            self.query.push(conn);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_one_tag() {
        let input = "score=500";
        let result = QueryParser::parse(input);
        let expected = vec![
            QueryTagToken::StringTag("score".to_string()),
            QueryTagToken::Relation(Relation::Equal),
            QueryTagToken::StringPayload("500".to_string()),
        ];
        assert_eq!(result, Query::with_tokens(expected));
    }

    #[test]
    fn parser_explicit_and() {
        let input = "score=500 & author:me & !favorite";
        let result = QueryParser::parse(input);
        let expected = vec![
            QueryTagToken::StringTag("score".to_string()),
            QueryTagToken::Relation(Relation::Equal),
            QueryTagToken::StringPayload("500".to_string()),
            QueryTagToken::ExplicitAnd,
            QueryTagToken::StringTag("author:me".to_string()),
            QueryTagToken::ExplicitAnd,
            QueryTagToken::Not,
            QueryTagToken::StringTag("favorite".to_string()),
        ];
        assert_eq!(result, Query::with_tokens(expected));
    }

    #[test]
    fn parser_implicit_and() {
        let input = "score=500 author:me !favorite";
        let result = QueryParser::parse(input);
        let expected = vec![
            QueryTagToken::StringTag("score".to_string()),
            QueryTagToken::Relation(Relation::Equal),
            QueryTagToken::StringPayload("500".to_string()),
            QueryTagToken::ImplicitAnd,
            QueryTagToken::StringTag("author:me".to_string()),
            QueryTagToken::ImplicitAnd,
            QueryTagToken::Not,
            QueryTagToken::StringTag("favorite".to_string()),
        ];
        assert_eq!(result, Query::with_tokens(expected));
    }

    #[test]
    fn parser_between() {
        let input = "score between 100 and 500 author:me !favorite";
        let result = QueryParser::parse(input);
        let expected = vec![
            QueryTagToken::LeftParenthesis,
            QueryTagToken::StringTag("score".to_string()),
            QueryTagToken::Relation(Relation::GreaterOrEqual),
            QueryTagToken::StringPayload("100".to_string()),
            QueryTagToken::ExplicitAnd,
            QueryTagToken::StringTag("score".to_string()),
            QueryTagToken::Relation(Relation::LessOrEqual),
            QueryTagToken::StringPayload("500".to_string()),
            QueryTagToken::RightParenthesis,
            QueryTagToken::ImplicitAnd,
            QueryTagToken::StringTag("author:me".to_string()),
            QueryTagToken::ImplicitAnd,
            QueryTagToken::Not,
            QueryTagToken::StringTag("favorite".to_string()),
        ];
        assert_eq!(result, Query::with_tokens(expected));
    }

    // TODO: add tests for parenthesis
}
