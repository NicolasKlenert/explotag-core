use super::{statement::StatementCreator, BuildSQL};

#[derive(Debug, PartialEq, Eq)]
pub enum BooleanOperator {
    And,
    Or,
    Not,
}

impl BuildSQL for BooleanOperator {
    fn build_sql(&self, inserter: &mut StatementCreator) {
        match self {
            BooleanOperator::And => inserter.insert_text(" AND"),
            BooleanOperator::Or => inserter.insert_text(" OR"),
            BooleanOperator::Not => inserter.insert_text(" NOT"),
        }
    }
}
