use std::fmt::Display;

use super::super::{BuildSQL, statement::SqlStatement};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Relation {
    Equal,
    NotEqual,
    Less,
    GreaterOrEqual,
    LessOrEqual,
    Greater,
    Is,
    IsNot,
    // Between
    // Similar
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
        if negation { self.negate() } else { self }
    }
}

impl Display for Relation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Relation::Equal => "=",
            Relation::NotEqual => "<>",
            Relation::Less => "<",
            Relation::GreaterOrEqual => ">=",
            Relation::LessOrEqual => "<=",
            Relation::Greater => ">",
            Relation::Is => "IS",
            Relation::IsNot => "IS NOT",
        })
    }
}

impl<'a> BuildSQL<'a> for &Relation {
    fn build_sql(self, inserter: &mut SqlStatement<'a>) {
        inserter.push_str(match self {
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
