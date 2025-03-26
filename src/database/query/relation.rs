use super::{builder::QueryBuilderError, statement::StatementCreator, BuildSQL};
use crate::database::tag::{Payload, PayloadType, TagId};

#[derive(Debug, PartialEq, Eq)]
pub enum Relation {
    Equal,
    NotEqual,
    Less,
    GreaterOrEqual,
    LessOrEqual,
    Greater,
}

impl Relation {
    /**
     * Negate the relation
     */
    pub fn negate(self) -> Self {
        match self {
            Relation::Equal => Relation::NotEqual,
            Relation::NotEqual => Relation::Equal,
            Relation::Less => Relation::GreaterOrEqual,
            Relation::GreaterOrEqual => Relation::Less,
            Relation::LessOrEqual => Relation::Greater,
            Relation::Greater => Relation::LessOrEqual,
        }
    }

    pub fn negate_if(self, negation: bool) -> Self {
        if negation {
            self.negate()
        } else {
            self
        }
    }
}
