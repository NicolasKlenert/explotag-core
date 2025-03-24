// use super::condition::PayloadCondition;
// use super::element::QueryElement;
// use super::operator::BooleanOperator;
// use super::parser::Parser;
// use super::Query;
// use crate::database::tag::manager::TagManager;
// use crate::database::tag::TagId;

// /**
//  * QueryBuilder keeps track of some information while building up the Query. This allows smarter queries!
//  */
// #[derive(Debug)]
// pub struct QueryBuilder {
//     query: Query,
//     // show that next item will be negated (last item was not) -> just look at last item and disallow multiple NOT one after another?.
//     next_negate: bool,
//     // save the location of the and/or connection (uf not yet set)
//     boolean_connection: TriState<usize>,
//     // save the position a condition would start (dirctly after a tag)
//     condition_start: Option<usize>,
//     // save the positoin of the end of the condition list (directly after the last condition set)
//     condition_end: Option<usize>,
// }

// impl Default for QueryBuilder {
//     fn default() -> Self {
//         Self {
//             query: Query::new(),
//             next_negate: false,
//             boolean_connection: TriState::Set,
//             condition_start: None,
//             condition_end: None,
//         }
//     }
// }

#[derive(Debug, PartialEq, Eq)]
pub enum QueryBuilderError {
    MarkerTraitFound,
    NoBracketToClose,
    NoTagForCondition,
    InvalidBrackets,
    InvalidNegation,
    InvalidTagName,
    MultipleComparisons,
    InvalidPayload,
    TooManyBooleanConnections,
    // UnexptectedEnd,
}

// #[derive(Debug, PartialEq, Eq)]
// pub enum TriState<T> {
//     Set,
//     Default(T),
//     None,
// }

// /**
//  *
//  *  We have
//  *  QUERY: TAGCOND [[AND/OR]+ TAGCOND]*
//  *  TAGCOND: [(/NOT]* TAG [CONDQUERY/NOCOND] [)]*
//  *  CONDQUERY: COND [[AND/OR]+ COND]*
//  *  COND: [(/NOT]* OP VAL [)]*
//  *
//  */
// impl QueryBuilder {
//     pub fn new() -> Self {
//         Self::default()
//     }

//     fn clear(&mut self) {
//         self.query.clear();
//         self.next_negate = false;
//         self.boolean_connection = TriState::Set;
//         self.condition_start = None;
//         self.condition_end = None;
//     }

//     pub fn parse<T: TagManager>(
//         &mut self,
//         tagmanager: &T,
//         text: &str,
//     ) -> Result<&Query, QueryBuilderError> {
//         // self.build(Parser::new(tagmanager, text))
//         todo!()
//     }

//     fn build<I>(&mut self, iter: I) -> Result<&Query, QueryBuilderError>
//     where
//         I: Iterator<Item = Result<QueryElement, QueryBuilderError>>,
//     {
//         self.clear();
//         for element in iter {
//             match element? {
//                 QueryElement::Tag(tag) => self.tag(tag)?,
//                 QueryElement::ConditionEmpty => return Err(QueryBuilderError::MarkerTraitFound),
//                 QueryElement::ConditionStart => return Err(QueryBuilderError::MarkerTraitFound),
//                 QueryElement::Condition(cond) => self.condition(cond)?,
//                 QueryElement::ConditionEnd => return Err(QueryBuilderError::MarkerTraitFound),
//                 QueryElement::Operator(op) => self.operator(op)?,
//                 QueryElement::BracketOpen => self.bracket_open(),
//                 QueryElement::BracketClose => self.bracket_close()?,
//             }
//         }
//         self.finalize()
//     }

//     fn negate(&mut self) -> Result<(), QueryBuilderError> {
//         self.check_connect_tags();
//         self.next_negate = !self.next_negate;
//         self.query
//             .push(QueryElement::Operator(BooleanOperator::Not));
//         Ok(())
//     }

//     fn check_connect_tags(&mut self) {
//         if self.boolean_connection == TriState::None {
//             self.boolean_connection = TriState::Default(self.query.len());
//         }
//     }

//     fn set_default_connect(&mut self, op: BooleanOperator) {
//         if let TriState::Default(pos) = self.boolean_connection {
//             self.query.insert(pos, QueryElement::Operator(op));
//         }
//     }

//     fn tag(&mut self, tag: TagId) -> Result<(), QueryBuilderError> {
//         self.end_condition_list()?;
//         self.check_connect_tags();
//         self.set_default_connect(BooleanOperator::And);
//         self.query.push(QueryElement::Tag(tag));
//         self.condition_start = Some(self.query.len());
//         self.condition_end = Some(self.query.len());
//         self.next_negate = false;
//         self.boolean_connection = TriState::None;
//         Ok(())
//     }

//     /**
//      * Add a condition to the last tag. For now, only one condition per tag can be set (but multiple intances of a tag are allowed).
//      *
//      * PayloadCondition can be created by PayloadConditionType and a parse function.
//      */
//     fn condition(&mut self, cond: PayloadCondition) -> Result<(), QueryBuilderError> {
//         if self.condition_end.is_none() {
//             return Err(QueryBuilderError::NoTagForCondition);
//         }
//         if self.condition_start == self.condition_end {
//             // first condition of tag, insert start
//             self.query
//                 .insert(self.condition_start.unwrap(), QueryElement::ConditionStart);
//             // we also do not need a boolean connection
//             self.boolean_connection = TriState::Set;
//         }
//         self.check_connect_tags();
//         self.set_default_connect(BooleanOperator::Or);
//         if self.next_negate {
//             self.query.replace(QueryElement::Condition(cond.negate()));
//         } else {
//             self.query.push(QueryElement::Condition(cond));
//         }
//         self.condition_end = Some(self.query.len());
//         // and/or is now allowed
//         self.boolean_connection = TriState::None;
//         Ok(())
//     }

//     fn bracket_open(&mut self) {
//         self.check_connect_tags();
//         self.next_negate = false;
//         self.query.push(QueryElement::BracketOpen);
//     }

//     fn bracket_close(&mut self) -> Result<(), QueryBuilderError> {
//         // closing bracket not allowed after negation
//         if self.next_negate {
//             return Err(QueryBuilderError::InvalidNegation);
//         }
//         self.query.push(QueryElement::BracketClose);
//         Ok(())
//     }

//     fn operator(&mut self, op: BooleanOperator) -> Result<(), QueryBuilderError> {
//         match op {
//             BooleanOperator::And => self.and(),
//             BooleanOperator::Or => self.or(),
//             BooleanOperator::Not => self.negate(),
//         }
//     }

//     fn and(&mut self) -> Result<(), QueryBuilderError> {
//         // closing bracket not allowed after negation
//         if self.next_negate {
//             return Err(QueryBuilderError::InvalidNegation);
//         }
//         self.boolean_connection = TriState::Set;
//         self.query
//             .push(QueryElement::Operator(BooleanOperator::And));
//         Ok(())
//     }

//     fn or(&mut self) -> Result<(), QueryBuilderError> {
//         // closing bracket not allowed after negation
//         if self.next_negate {
//             return Err(QueryBuilderError::InvalidNegation);
//         }
//         self.boolean_connection = TriState::Set;
//         self.query.push(QueryElement::Operator(BooleanOperator::Or));
//         Ok(())
//     }

//     fn finalize(&mut self) -> Result<&Query, QueryBuilderError> {
//         self.end_condition_list()?;
//         // ignore everything after that and end the query by closing brackets?
//         // check if the query is valid and return afterwards if it is the case
//         Ok(&self.query)
//     }

//     /**
//      * Function which tries to end the condition list (when we get another tag or finalize)
//      *
//      * Note: self.condition_start and self.condition_end are NOT unset!
//      */
//     fn end_condition_list(&mut self) -> Result<(), QueryBuilderError> {
//         // check if we have a last condition list (only not true in the beginning)
//         if let Some(end_pos) = self.condition_end {
//             // add the end to the condition list
//             if self.condition_start == self.condition_end {
//                 self.query.insert(end_pos, QueryElement::ConditionEmpty);
//             } else {
//                 self.query.insert(end_pos, QueryElement::ConditionEnd);
//             }
//             // check if we have valid brackets inside of the condition list
//             if !self
//                 .query
//                 .valid_brackets(self.condition_start.unwrap(), end_pos)
//             {
//                 return Err(QueryBuilderError::InvalidBrackets);
//             }
//             // remove default condition boolean connection
//             // self.condition_connection = None;
//             // add default tag connection
//             // self.tag_connection = Some(self.query.len())
//         }
//         Ok(())
//     }
// }

// #[cfg(test)]
// mod tests {
//     use crate::database::tag::{date::Date, Payload};

//     use super::*;

//     #[test]
//     fn tag_parsing() {
//         let chain = [QueryElement::Tag(5.into()), QueryElement::Tag(27.into())];
//         let mut builder = QueryBuilder::new();
//         let query = builder.build(chain.into_iter().map(|e| Ok(e))).unwrap();
//         let exptected = [
//             QueryElement::Tag(5.into()),
//             QueryElement::ConditionEmpty,
//             QueryElement::Operator(BooleanOperator::And),
//             QueryElement::Tag(27.into()),
//             QueryElement::ConditionEmpty,
//         ];
//         assert_eq!(*query, Query::from_iter(exptected.into_iter()))
//     }

//     #[test]
//     fn condition_parsing() {
//         let chain = [
//             QueryElement::Tag(5.into()),
//             QueryElement::Condition(PayloadCondition::Equal(Payload::Date(
//                 Date::new(2024, 1, 1).unwrap(),
//             ))),
//             QueryElement::Condition(PayloadCondition::Equal(Payload::Date(
//                 Date::new(2025, 1, 1).unwrap(),
//             ))),
//             QueryElement::Tag(27.into()),
//             QueryElement::Condition(PayloadCondition::Greater(Payload::Date(
//                 Date::new(2024, 1, 1).unwrap(),
//             ))),
//         ];
//         let mut builder = QueryBuilder::new();
//         let query = builder.build(chain.into_iter().map(|e| Ok(e))).unwrap();
//         let exptected = [
//             QueryElement::Tag(5.into()),
//             QueryElement::ConditionStart,
//             QueryElement::Condition(PayloadCondition::Equal(Payload::Date(
//                 Date::new(2024, 1, 1).unwrap(),
//             ))),
//             QueryElement::Operator(BooleanOperator::Or),
//             QueryElement::Condition(PayloadCondition::Equal(Payload::Date(
//                 Date::new(2025, 1, 1).unwrap(),
//             ))),
//             QueryElement::ConditionEnd,
//             QueryElement::Operator(BooleanOperator::And),
//             QueryElement::Tag(27.into()),
//             QueryElement::ConditionStart,
//             QueryElement::Condition(PayloadCondition::Greater(Payload::Date(
//                 Date::new(2024, 1, 1).unwrap(),
//             ))),
//             QueryElement::ConditionEnd,
//         ];
//         assert_eq!(*query, Query::from_iter(exptected.into_iter()))
//     }
// }
