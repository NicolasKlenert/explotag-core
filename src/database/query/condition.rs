use super::{statement::StatementCreator, BuildSQL};
use crate::database::tag::{Payload, TagId};
use strum::EnumDiscriminants;

#[derive(Debug, EnumDiscriminants, PartialEq, Eq)]
#[strum_discriminants(name(PayloadConditionType))]
pub enum PayloadCondition {
    Equal(Payload),
    NotEqual(Payload),
    Less(Payload),
    GreaterOrEqual(Payload),
    LessOrEqual(Payload),
    Greater(Payload),
    Between(Payload, Payload),
    NotBetween(Payload, Payload),
    None,
}

impl PayloadCondition {
    /**
     * As Payload Bound does not have to change, negation can be done after parsing!
     */
    pub fn negate(self) -> Self {
        match self {
            PayloadCondition::Equal(payload) => PayloadCondition::NotEqual(payload),
            PayloadCondition::NotEqual(payload) => PayloadCondition::Equal(payload),
            PayloadCondition::Less(payload) => PayloadCondition::GreaterOrEqual(payload),
            PayloadCondition::GreaterOrEqual(payload) => PayloadCondition::Less(payload),
            PayloadCondition::LessOrEqual(payload) => PayloadCondition::Greater(payload),
            PayloadCondition::Greater(payload) => PayloadCondition::LessOrEqual(payload),
            PayloadCondition::Between(payload, payload1) => {
                PayloadCondition::NotBetween(payload, payload1)
            }
            PayloadCondition::NotBetween(payload, payload1) => {
                PayloadCondition::Between(payload, payload1)
            }
            PayloadCondition::None => PayloadCondition::None,
        }
    }

    pub fn discriminant(&self) -> PayloadConditionType {
        self.into()
    }
}

impl PayloadConditionType {
    /**
     * Return the direction in which the parser should move in in an unspecified range.
     *
     * Example: date > 2024 means not 2024-00-00 but 2024-12-31
     * Example: date >= 2024 means not 2024-12-31 but 2024-00-00
     */
    pub fn bound(&self) -> QueryContextBound {
        match self {
            PayloadConditionType::Equal => QueryContextBound::MinMax,
            PayloadConditionType::NotEqual => QueryContextBound::MinMax,
            PayloadConditionType::Less => QueryContextBound::Min,
            PayloadConditionType::GreaterOrEqual => QueryContextBound::Min,
            PayloadConditionType::LessOrEqual => QueryContextBound::Max,
            PayloadConditionType::Greater => QueryContextBound::Max,
            PayloadConditionType::Between => QueryContextBound::MinMax,
            PayloadConditionType::NotBetween => QueryContextBound::MinMax,
            PayloadConditionType::None => QueryContextBound::None,
        }
    }

    /**
     * Try to parse a string to the specified PayloadCondition.
     *
     * TODO: Replace the empty error with an error type which makes sense
     */
    pub fn parse(&self, text: String) -> Result<PayloadCondition, ()> {
        todo!()
    }
}

impl BuildSQL for PayloadCondition {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>) {
        match self {
            PayloadCondition::Equal(payload) => {
                inserter.insert_one(" t2.payload = ?", payload);
            }
            PayloadCondition::NotEqual(payload) => {
                inserter.insert_one(" t2.payload <> ?", payload);
            }
            PayloadCondition::Less(payload) => {
                inserter.insert_one(" t2.payload < ?", payload);
            }
            PayloadCondition::GreaterOrEqual(payload) => {
                inserter.insert_one(" t2.payload >= ?", payload);
            }
            PayloadCondition::LessOrEqual(payload) => {
                inserter.insert_one(" t2.payload <= ?", payload);
            }
            PayloadCondition::Greater(payload) => {
                inserter.insert_one(" t2.payload > ?", payload);
            }
            PayloadCondition::Between(payload_min, payload_max) => {
                inserter.insert_two(" t2.payload BETWEEN ? AND ?", payload_min, payload_max);
            }
            PayloadCondition::NotBetween(payload_min, payload_max) => {
                inserter.insert_two(" t2.payload NOT BETWEEN ? AND ?", payload_min, payload_max);
            }
            PayloadCondition::None => {}
        }
    }
}

#[derive(Debug)]
pub struct QueryCondition {
    tag: TagId,
    condition: PayloadCondition,
}

impl QueryCondition {
    pub fn new(tag: TagId) -> Self {
        QueryCondition {
            tag,
            condition: PayloadCondition::None,
        }
    }
    pub fn condition(&mut self, cond: PayloadCondition) {
        self.condition = cond;
    }
}

impl BuildSQL for QueryCondition {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>) {
        inserter.insert_one(
            "SELECT 1 FROM filetag t2 WHERE t2.fileid = t1.fileid AND t2.tagid = ?",
            &self.tag,
        );
        self.condition.build_sql(inserter);
    }
}

pub enum QueryContextBound {
    None,
    Min,
    Max,
    MinMax,
}
