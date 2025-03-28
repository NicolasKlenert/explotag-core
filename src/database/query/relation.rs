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
    Is,
    IsNot,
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
            Relation::Is => Relation::IsNot,
            Relation::IsNot => Relation::Is,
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

impl BuildSQL for Relation {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>) {
        inserter.insert_text(match self {
            Relation::Equal => "=",
            Relation::NotEqual => "<>",
            Relation::Less => "<",
            Relation::GreaterOrEqual => ">=",
            Relation::LessOrEqual => "<=",
            Relation::Greater => ">",
            Relation::Is => "IS",
            Relation::IsNot => "IS NOT",
        });
    }
}
