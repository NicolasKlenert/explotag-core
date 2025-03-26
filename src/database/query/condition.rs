use super::{
    builder::QueryBuilderError, relation::Relation, statement::StatementCreator, BuildSQL,
};
use crate::database::tag::{Payload, PayloadType, TagId};

#[derive(Debug, PartialEq, Eq)]
pub struct PayloadCondition {
    pub relation: Relation,
    pub payload: Payload,
}

impl BuildSQL for PayloadCondition {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>) {
        todo!()
        // match self {
        //     PayloadCondition::Equal(payload) => {
        //         match payload {
        //             Payload::None(_) => {}
        //             Payload::Score(score) => todo!(),
        //             Payload::Date(date) => {}
        //             Payload::Time(time) => todo!(),
        //             Payload::DateTime(date_time) => todo!(),
        //         }
        //         inserter.insert_one(" t2.payload = ?", payload);
        //     }
        //     PayloadCondition::NotEqual(payload) => {
        //         inserter.insert_one(" t2.payload <> ?", payload);
        //     }
        //     PayloadCondition::Less(payload) => {
        //         inserter.insert_one(" t2.payload < ?", payload);
        //     }
        //     PayloadCondition::GreaterOrEqual(payload) => {
        //         inserter.insert_one(" t2.payload >= ?", payload);
        //     }
        //     PayloadCondition::LessOrEqual(payload) => {
        //         inserter.insert_one(" t2.payload <= ?", payload);
        //     }
        //     PayloadCondition::Greater(payload) => {
        //         inserter.insert_one(" t2.payload > ?", payload);
        //     }
        //     PayloadCondition::Between(payload_min, payload_max) => {
        //         inserter.insert_two(" t2.payload BETWEEN ? AND ?", payload_min, payload_max);
        //     }
        //     PayloadCondition::NotBetween(payload_min, payload_max) => {
        //         inserter.insert_two(" t2.payload NOT BETWEEN ? AND ?", payload_min, payload_max);
        //     }
        //     PayloadCondition::None => {}
        // }
    }
}
