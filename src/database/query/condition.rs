use super::{builder::QueryBuilderError, statement::StatementCreator, BuildSQL};
use crate::database::tag::{Payload, PayloadType, TagId};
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

impl BuildSQL for PayloadCondition {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>) {
        match self {
            PayloadCondition::Equal(payload) => {
                match payload {
                    Payload::None(_) => {}
                    Payload::Score(score) => todo!(),
                    Payload::Date(date) => {}
                    Payload::Time(time) => todo!(),
                    Payload::DateTime(date_time) => todo!(),
                }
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
