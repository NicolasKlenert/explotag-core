use super::condition::{PayloadCondition, QueryCondition};
use super::element::QueryElement;
use super::operator::BooleanOperator;
use super::parser::Parser;
use super::Query;
use crate::database::tag::TagId;

/**
 * QueryBuilder keeps track of some information while building up the Query. This allows smarter queries!
 */
#[derive(Debug)]
pub struct QueryBuilder {
    query: Query,
    // show that next item will be negated (last item was not) -> just look at last item and disallow multiple NOT one after another?.
    next_negate: bool,
    // negation observer for tags
    tags_negation: NegationObserver,
    tag_connection: TriState<(usize, bool)>,
    condition_connection: Option<usize>,
    // save the position a condition would start (dirctly after a tag)
    condition_start: Option<usize>,
    // save the positoin of the end of the condition list (directly after the last condition set)
    condition_end: Option<usize>,
}

impl Default for QueryBuilder {
    fn default() -> Self {
        Self {
            query: Query::new(),
            tags_negation: NegationObserver::new(),
            next_negate: false,
            tag_connection: TriState::Set,
            condition_connection: None,
            condition_start: None,
            condition_end: None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum QueryBuilderError {
    MarkerTraitFound,
    NoBracketToClose,
    NoTagForCondition,
    InvalidBrackets,
    InvalidNegation,
}

#[derive(Debug, Default)]
struct NegationObserver {
    brackets: Vec<bool>,
    negation: bool,
}

impl NegationObserver {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn bracket_open(&mut self, negated: bool) {
        self.brackets.push(negated);
        self.negation ^= negated;
    }

    pub fn bracket_close(&mut self) -> Result<(), QueryBuilderError> {
        let negated = self
            .brackets
            .pop()
            .ok_or(QueryBuilderError::InvalidBrackets)?;
        self.negation ^= negated;
        Ok(())
    }

    pub fn negation(&self) -> bool {
        self.negation
    }

    pub fn clear(&mut self) {
        self.brackets.clear();
        self.negation = false;
    }

    pub fn is_empty(&self) -> bool {
        self.brackets.is_empty()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum TriState<T> {
    Set,
    Default(T),
    None,
}

/**
 *
 *  We have
 *  QUERY: TAGCOND [[AND/OR]+ TAGCOND]*
 *  TAGCOND: [(/NOT]* TAG [CONDQUERY/NOCOND] [)]*
 *  CONDQUERY: COND [[AND/OR]+ COND]*
 *  COND: [(/NOT]* OP VAL [)]*
 *
 */
impl QueryBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    fn clear(&mut self) {
        self.query.clear();
        self.tags_negation.clear();
        self.next_negate = false;
        self.tag_connection = TriState::Set;
        self.condition_connection = None;
        self.condition_start = None;
        self.condition_end = None;
    }

    pub fn parse(&mut self, text: &str) -> Result<&Query, QueryBuilderError> {
        self.build(Parser::new(text))
    }

    fn build<I>(&mut self, iter: I) -> Result<&Query, QueryBuilderError>
    where
        I: Iterator<Item = QueryElement>,
    {
        self.clear();
        for element in iter {
            match element {
                QueryElement::Tag(tag) => self.tag(tag)?,
                QueryElement::ConditionEmpty => return Err(QueryBuilderError::MarkerTraitFound),
                QueryElement::ConditionStart => return Err(QueryBuilderError::MarkerTraitFound),
                QueryElement::Condition(cond) => self.condition(cond)?,
                QueryElement::ConditionEnd => return Err(QueryBuilderError::MarkerTraitFound),
                QueryElement::Operator(op) => self.operator(op)?,
                QueryElement::BracketOpen => self.bracket_open(),
                QueryElement::BracketClose => self.bracket_close()?,
            }
        }
        self.finalize()
    }

    // fn check_default_boolean_connect(&mut self) -> Result<(), QueryBuilderError> {
    //     if !self.boolean_connection {
    //         match self.negation {
    //             true => self.or()?,
    //             false => self.and()?,
    //         }
    //         self.boolean_connection = true;
    //     }
    //     Ok(())
    // }

    fn negate(&mut self) -> Result<(), QueryBuilderError> {
        self.check_connect_tags();
        self.next_negate = !self.next_negate;
        self.query
            .push(QueryElement::Operator(BooleanOperator::Not));
        Ok(())
    }

    fn check_connect_tags(&mut self) {
        if self.tag_connection == TriState::None {
            self.tag_connection =
                TriState::Default((self.query.len(), self.tags_negation.negation()));
        }
    }

    fn set_default_connect(&mut self) {
        if let TriState::Default((pos, negation)) = self.tag_connection {
            self.query.insert(
                pos,
                match negation {
                    true => QueryElement::Operator(BooleanOperator::Or),
                    false => QueryElement::Operator(BooleanOperator::And),
                },
            );
        }
    }

    fn tag(&mut self, tag: TagId) -> Result<(), QueryBuilderError> {
        self.check_connect_tags();
        self.set_default_connect();
        // self.end_condition_list()?;
        self.query.push(QueryElement::Tag(tag));
        self.condition_start = Some(self.query.len());
        self.condition_end = Some(self.query.len());
        self.next_negate = false;
        self.tag_connection = TriState::None;
        Ok(())
    }

    /**
     * Add a condition to the last tag. For now, only one condition per tag can be set (but multiple intances of a tag are allowed).
     *
     * PayloadCondition can be created by PayloadConditionType and a parse function.
     */
    fn condition(&mut self, cond: PayloadCondition) -> Result<(), QueryBuilderError> {
        // self.check_connect_tags();
        // if self.condition_end.is_none() {
        //     return Err(QueryBuilderError::NoTagForCondition);
        // }
        // if self.condition_start == self.condition_end {
        //     // first condition of tag, insert start
        //     self.query
        //         .insert(self.condition_start.unwrap(), QueryElement::ConditionStart);
        //     // we also do not need a boolean connection
        //     self.boolean_connection = false;
        // }
        // self.check_default_boolean_connect()?;
        // if self.next_negate {
        //     self.query.replace(QueryElement::Condition(cond.negate()));
        // } else {
        //     self.query.push(QueryElement::Condition(cond));
        // }
        // self.condition_end = Some(self.query.len());
        // // and/or is now allowed
        // self.boolean_connection = false;
        Ok(())
    }

    fn bracket_open(&mut self) {
        self.check_connect_tags();
        self.tags_negation.bracket_open(self.next_negate);
        self.next_negate = false;
        self.query.push(QueryElement::BracketOpen);
    }

    fn bracket_close(&mut self) -> Result<(), QueryBuilderError> {
        // closing bracket not allowed after negation
        if self.next_negate {
            return Err(QueryBuilderError::InvalidNegation);
        }
        self.tags_negation.bracket_close()?;
        self.query.push(QueryElement::BracketClose);
        Ok(())
    }

    fn operator(&mut self, op: BooleanOperator) -> Result<(), QueryBuilderError> {
        match op {
            BooleanOperator::And => self.and(),
            BooleanOperator::Or => self.or(),
            BooleanOperator::Not => self.negate(),
        }
    }

    fn and(&mut self) -> Result<(), QueryBuilderError> {
        // closing bracket not allowed after negation
        if self.next_negate {
            return Err(QueryBuilderError::InvalidNegation);
        }
        self.tag_connection = TriState::Set;
        self.query
            .push(QueryElement::Operator(BooleanOperator::And));
        Ok(())
    }

    fn or(&mut self) -> Result<(), QueryBuilderError> {
        // closing bracket not allowed after negation
        if self.next_negate {
            return Err(QueryBuilderError::InvalidNegation);
        }
        self.tag_connection = TriState::Set;
        self.query.push(QueryElement::Operator(BooleanOperator::Or));
        Ok(())
    }

    fn finalize(&mut self) -> Result<&Query, QueryBuilderError> {
        // self.end_condition_list()?;
        // ignore everything after that and end the query by closing brackets?
        // check if the query is valid and return afterwards if it is the case
        if !self.tags_negation.is_empty() {
            return Err(QueryBuilderError::InvalidBrackets);
        }
        Ok(&self.query)
    }

    /**
     * Function which tries to end the condition list (when we get another tag or finalize)
     *
     * Note: self.condition_start and self.condition_end are NOT unset!
     */
    fn end_condition_list(&mut self) -> Result<(), QueryBuilderError> {
        // check if we have a last condition list (only not true in the beginning)
        if let Some(end_pos) = self.condition_end {
            // add the end to the condition list
            if self.condition_start == self.condition_end {
                self.query.insert(end_pos, QueryElement::ConditionEmpty);
            } else {
                self.query.insert(end_pos, QueryElement::ConditionEnd);
            }
            // check if we have valid brackets inside of the condition list
            if !self
                .query
                .valid_brackets(self.condition_start.unwrap(), end_pos)
            {
                return Err(QueryBuilderError::InvalidBrackets);
            }
            // remove default condition boolean connection
            self.condition_connection = None;
            // add default tag connection
            // self.tag_connection = Some(self.query.len())
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_parsing() {
        let chain = [QueryElement::Tag(5.into()), QueryElement::Tag(27.into())];
        let mut builder = QueryBuilder::new();
        let query = builder.build(chain.into_iter()).unwrap();
        let exptected = [
            QueryElement::Tag(5.into()),
            QueryElement::ConditionEmpty,
            QueryElement::Operator(BooleanOperator::And),
            QueryElement::Tag(27.into()),
            QueryElement::ConditionEmpty,
        ];
        assert_eq!(*query, Query::from_iter(exptected.into_iter()))
    }
}
