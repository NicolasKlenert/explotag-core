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

// COMPONENTS:
// In general we have components: (negated) tags (with (negated) relation and payload)
// AND, OR, and brackets only appear OUTSIDE of these components.
// How do we define a component: Basically everthing which is NOT something outside should be a component first.
// SO: a component can be checked by iteration (identifier (+ relation and payload)).
// => instead of token by token, we go from component to component

/// Responsible to turn a sequence of tokens into a raw string query.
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

    fn parse_component(&mut self) {
        // PROBLEM: after negation a bracketOpen could happen --> the component is without negation. So negation is retroactive.
        // SOLUTION: Use RPN (reverse polish notation) already directly after lexer! This solves a lot of problems. But this might take a rewrite.
        // SOLUTION: try RPN out, but keep in mind that the span information must also be there.
        // SOLUTION: what is the best idea to keep track of span?
        // SOLUTION: how can I then find next_component_start? --> unecessary, as we parse component after component.

        self.check_boolean_connection();
        self.check_tag_negation();
        // parse ident (there must be one)
    }

    fn check_tag_negation(&mut self) {
        let mut counter = 0;
        let mut negation = false;
        while matches!(
            self.tokens.get(self.head + counter),
            Some(&Token::Not) | Some(&Token::ExistNot)
        ) {
            counter += 1;
            negation = !negation;
        }

        if counter > 1 {
            self.query.push_err(ParseError::warning(
                self.tokens.area(self.head, self.head + counter),
                "Multiple negations".into(),
            ));
        }

        self.head += counter;
    }

    /// return the next starting location of a component
    fn next_component_start(&self) -> usize {
        let mut counter = 0;
        let mut bracket: usize = 0;
        while let Some(token) = self.tokens.get(self.head + counter) {
            match token {
                Token::Ident(_) | Token::ExistNot | Token::And | Token::Or => {
                    if bracket == 0 {
                        break;
                    }
                }
                // TODO: we should ignore brackets, as they do not concern us for the components
                Token::BracketOpen => bracket += 1,
                Token::BracketClose => bracket = bracket.saturating_sub(1),
                _ => (),
            }
            counter += 1;
        }

        // if bracket > 0 {
        //     self.query.push_err(ParseError::critical);
        // }

        // go back all not tokens as they belong to the next component
        while let Some(Token::Not) = self.tokens.get(self.head + counter - 1) {
            counter -= 1;
        }

        self.head + counter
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
                    self.head += 1;
                }
                Token::BracketOpen => {
                    self.check_boolean_connection();
                    self.bracket_count += 1;
                    self.query.push(QueryTagToken::LeftParenthesis);
                    self.head += 1;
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
                    self.query.push(QueryTagToken::RightParenthesis);
                    self.head += 1;
                }
                Token::ExistNot | Token::Not => {
                    self.parse_tag_negation();
                }
                Token::And => {
                    self.set_boolean_connection(QueryTagToken::ExplicitAnd);
                    self.head += 1;
                }
                Token::Or => {
                    self.set_boolean_connection(QueryTagToken::Or);
                    self.head += 1;
                }
                Token::Sort => todo!(),
                _ => {
                    // TODO: we might want to add a more useful warning
                    let next = self.next_component_start();
                    self.query.push_err(ParseError::critical(
                        self.tokens.area(self.head, next - 1),
                        "unexpected token".into(),
                    ));
                    self.head = next;
                }
            }
        }
        self.query
    }

    fn parse_tag_negation(&mut self) {
        self.check_boolean_connection();

        let mut counter = 0;
        let mut negation = false;
        while matches!(
            self.tokens.get(self.head + counter),
            Some(&Token::Not) | Some(&Token::ExistNot)
        ) {
            counter += 1;
            negation = !negation;
        }

        if counter > 1 {
            self.query.push_err(ParseError::warning(
                self.tokens.area(self.head, self.head + counter),
                "Multiple negations".into(),
            ));
        }

        // check if target is valid
        match self.tokens.get(self.head + counter) {
            None => self.query.push_err(ParseError::abrupt(
                self.tokens.span(self.head),
                "Negation without target".into(),
            )),
            Some(&Token::BracketOpen) | Some(&Token::Ident(_)) => {
                if negation {
                    self.query.push(QueryTagToken::Not)
                }
            }
            _ => self.query.push_err(ParseError::critical(
                // affected location: could be self.head + counter
                self.tokens.span(self.head),
                "Negation without target".into(),
            )),
        }

        self.head += counter;
    }

    fn check_condition(&mut self) {
        let mut counter = 1;
        let mut negation = false;
        // check for negation
        while matches!(self.tokens.get(self.head + counter), Some(&Token::Not)) {
            counter += 1;
            negation = !negation;
        }

        if counter > 2 {
            self.query.push_err(ParseError::warning(
                self.tokens.area(self.head + 1, self.head + counter - 1),
                "Multiple negations".into(),
            ));
        }

        let Some(token) = self.tokens.get(self.head + counter) else {
            if negation {
                self.query.push_err(ParseError::abrupt(
                    self.tokens.span(self.head + 1),
                    "Negation without target".into(),
                ));
                self.head += counter;
            }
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
            Token::Payload(_) => {
                self.query.push_err(ParseError::critical(
                    self.tokens.span(self.head + counter),
                    "Payload without relation!".into(),
                ));
                self.head += counter;
            }
            _ => (),
        };
    }

    fn check_binary_relation(&mut self, counter: usize, negate: bool) {
        if self.head + counter + 3 >= self.tokens.number_of_tokens() {
            self.query.push_err(ParseError::abrupt(
                self.tokens
                    .area(self.head + counter, self.tokens.number_of_tokens()),
                "Abrupt end. 3 tokens must follow after BETWEEN".into(),
            ));
            return;
        }
        if self
            .tokens
            .get(self.head + counter + 2)
            .expect("checked before")
            != &Token::BetweenAnd
        {
            self.query.push_err(ParseError::critical(
                self.tokens
                    .area(self.head + counter, self.head + counter + 2),
                "BETWEEN without AND".into(),
            ));
            self.head += counter + 3;
            return;
        }

        // copy the identifier
        let Some(QueryTagToken::StringTag(ident)) = self.query.pop() else {
            unreachable!("always the case");
            // self.query.push_err(ParseError::critical(
            //     self.tokens.span(self.head + counter),
            //     "No identifier found".into(),
            // ));
            // return;
        };

        let Some(payload1) = self
            .tokens
            .get(self.head + counter + 1)
            .expect("checked before")
            .get_payload()
        else {
            self.query.push_err(ParseError::critical(
                self.tokens.span(self.head + counter + 1),
                "invalid payload".into(),
            ));
            return;
        };

        let Some(payload2) = self
            .tokens
            .get(self.head + counter + 3)
            .expect("checked before")
            .get_payload()
        else {
            self.query.push_err(ParseError::critical(
                self.tokens.span(self.head + counter + 3),
                "invalid payload".into(),
            ));
            return;
        };
        // we might want to check if it is an identifer!
        self.query.push(QueryTagToken::LeftParenthesis);
        self.query.push(QueryTagToken::StringTag(ident.clone()));
        self.query.push(QueryTagToken::Relation(
            Relation::GreaterOrEqual.negate_if(negate),
        ));
        self.query
            .push(QueryTagToken::StringPayload(payload1.to_owned()));
        self.query.push(QueryTagToken::ExplicitAnd);
        self.query.push(QueryTagToken::StringTag(ident));
        self.query.push(QueryTagToken::Relation(
            Relation::LessOrEqual.negate_if(negate),
        ));
        self.query
            .push(QueryTagToken::StringPayload(payload2.to_owned()));
        self.query.push(QueryTagToken::RightParenthesis);
        self.head += counter + 3;
    }

    fn check_unary_relation(&mut self, counter: usize, negate: bool) {
        let relation = QueryTagToken::Relation(
            match self
                .tokens
                .get(self.head + counter)
                .expect("checked before")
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
        self.head += counter + 1;
        let payload = match self.tokens.get(self.head) {
            Some(Token::Payload(str)) => QueryTagToken::StringPayload(str.to_string()),
            None => {
                self.query.push_err(ParseError::abrupt(
                    self.tokens.span(self.head - 1),
                    "No payload after relation".into(),
                ));
                // remove identifier
                self.query.pop();
                return;
            }
            _ => {
                self.query.push_err(ParseError::critical(
                    self.tokens.span(self.head - 1),
                    "No payload after relation".into(),
                ));
                // remove identifier
                self.query.pop();
                return;
            }
        };
        self.query.push(relation);
        self.query.push(payload);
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
    use crate::database::parser::ErrorSeverity;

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
    fn parse_relation_negation() {
        let input = "score != 500";
        let result = QueryParser::parse(input);
        let expected = vec![
            QueryTagToken::StringTag("score".to_string()),
            QueryTagToken::Relation(Relation::NotEqual),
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

    #[test]
    fn relation_without_ident() {
        let input = "=500";
        let result = QueryParser::parse(input);
        assert_eq!(result.tags().len(), 0);
        assert_eq!(result.errors().len(), 1);
        assert_eq!(result.errors()[0].severity, ErrorSeverity::Critical);
    }

    #[test]
    fn relation_without_payload() {
        let input: &str = "score=";
        let result = QueryParser::parse(input);
        assert_eq!(result.tags().len(), 0);
        assert_eq!(result.errors().len(), 1);
        assert_eq!(result.errors()[0].severity, ErrorSeverity::AbruptEnd);
    }

    #[test]
    fn missing_relation() {
        let input = "score 500";
        let result = QueryParser::parse(input);
        let expected = vec![QueryTagToken::StringTag("score".to_string())];
        assert_eq!(result.tags(), expected);
        assert_eq!(result.errors().len(), 1);
        assert_eq!(result.errors()[0].severity, ErrorSeverity::Critical);
    }

    #[test]
    fn double_tag_negation() {
        let input = "!!score";
        let result = QueryParser::parse(input);
        let expected = vec![QueryTagToken::StringTag("score".to_string())];
        assert_eq!(result.tags(), expected);
        assert_eq!(result.errors().len(), 1);
        assert_eq!(result.errors()[0].severity, ErrorSeverity::Warning);
    }

    #[test]
    fn double_relation_negation() {
        let input = "score !!<> 500";
        let result = QueryParser::parse(input);
        let expected = vec![
            QueryTagToken::StringTag("score".to_string()),
            QueryTagToken::Relation(Relation::NotEqual),
            QueryTagToken::StringPayload("500".to_string()),
        ];
        assert_eq!(result.tags(), expected);
        assert_eq!(result.errors().len(), 1);
        assert_eq!(result.errors()[0].severity, ErrorSeverity::Warning);
    }

    #[test]
    fn relation_at_end() {
        let input = "score !";
        let result = QueryParser::parse(input);
        let expected = vec![QueryTagToken::StringTag("score".to_string())];
        assert_eq!(result.tags(), expected);
        assert_eq!(result.errors().len(), 1);
        assert_eq!(result.errors()[0].severity, ErrorSeverity::AbruptEnd);
    }

    #[test]
    fn only_negation() {
        let input = "!";
        let result = QueryParser::parse(input);
        let expected = vec![];
        assert_eq!(result.tags(), expected);
        assert_eq!(result.errors().len(), 1);
        assert_eq!(result.errors()[0].severity, ErrorSeverity::AbruptEnd);
    }

    #[test]
    fn negation_with_wrong_target() {
        let input = "!500";
        let result = QueryParser::parse(input);
        let expected = vec![];
        assert_eq!(result.tags(), expected);
        assert_eq!(result.errors().len(), 2);
        assert_eq!(result.errors()[0].severity, ErrorSeverity::Critical);
        assert_eq!(result.errors()[1].severity, ErrorSeverity::Critical);
    }

    // TODO: in general warnings of shorter ways: NOT <= is the same as >.

    // TODO: wrong parenthesis

    // TODO: add tests for parenthesis
    // TODO: add test for errors

    // TODO: fuzzing!
}
