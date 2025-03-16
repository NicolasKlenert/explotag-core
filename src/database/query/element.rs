use crate::database::tag::TagId;

use super::{
    condition::{PayloadCondition, QueryCondition},
    operator::BooleanOperator,
    statement::StatementCreator,
    BuildSQL,
};

#[derive(Debug, PartialEq, Eq)]
/**
 * Between ConditionStart and ConditionEnd, no Tag is allowed. Outside no Condition is allowed! Basically it shows when to switch Tag for Condition.
 */
pub enum QueryElement {
    Tag(TagId),
    ConditionEmpty, // marker to note that no conditions of the tag are coming, only existence was asked for.
    ConditionStart, //marker when a condition for a tag start
    Condition(PayloadCondition),
    ConditionEnd, //marker to know when the conditions end for a specific tag
    Operator(BooleanOperator),
    BracketOpen,
    BracketClose,
}

impl BuildSQL for QueryElement {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>) {
        match self {
            QueryElement::Tag(tag) => inserter.insert_one(
                " EXISTS (SELECT 1 FROM filetag t2 WHERE t2.fileid = t1.fileid AND t2.tagid = ?",
                tag,
            ),
            QueryElement::ConditionEmpty => inserter.insert_char(')'),
            QueryElement::ConditionStart => inserter.insert_text(" AND ("),
            QueryElement::Condition(cond) => cond.build_sql(inserter),
            QueryElement::ConditionEnd => inserter.insert_text("))"),
            QueryElement::Operator(op) => op.build_sql(inserter),
            QueryElement::BracketOpen => inserter.insert_char('('),
            QueryElement::BracketClose => inserter.insert_char(')'),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::database::tag::{date::Date, Payload};

    use super::*;

    #[test]
    fn queryelement_chain() {
        let elements = vec![
            QueryElement::Tag(27.into()),
            QueryElement::ConditionEmpty,
            QueryElement::Operator(BooleanOperator::And),
            QueryElement::Tag(45.into()),
            QueryElement::ConditionStart,
            QueryElement::Condition(PayloadCondition::Equal(Payload::Date(
                Date::new(2024, 0, 0).unwrap(),
            ))),
            QueryElement::ConditionEnd,
        ];
        let mut creator = StatementCreator::new();
        for element in &elements {
            element.build_sql(&mut creator);
        }
        assert_eq!(creator.sql(), " EXISTS (SELECT 1 FROM filetag t2 WHERE t2.fileid = t1.fileid AND t2.tagid = ?) AND EXISTS (SELECT 1 FROM filetag t2 WHERE t2.fileid = t1.fileid AND t2.tagid = ? AND ( t2.payload = ?))");
    }
}
