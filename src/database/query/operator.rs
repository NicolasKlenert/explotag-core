use super::{statement::StatementCreator, BuildSQL};

#[derive(Debug)]
pub enum BooleanOperator {
    And,
    AndNot,
    Or,
    OrNot,
}

impl BuildSQL for BooleanOperator {
    fn build_sql(&self, inserter: &mut StatementCreator) {
        match self {
            BooleanOperator::And => inserter.insert_text(" AND EXISTS "),
            BooleanOperator::AndNot => inserter.insert_text(" AND NOT EXISTS "),
            BooleanOperator::Or => inserter.insert_text(" OR EXISTS "),
            BooleanOperator::OrNot => inserter.insert_text(" OR NOT EXISTS "),
        }
    }
}
