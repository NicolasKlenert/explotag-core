use super::{
    condition::QueryCondition, operator::BooleanOperator, statement::StatementCreator, BuildSQL,
};

#[derive(Debug)]
pub enum QueryElement {
    Element(QueryCondition),
    Operator(BooleanOperator),
    LeftBracket,
    RightBracket,
}

impl BuildSQL for QueryElement {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>) {
        match self {
            QueryElement::Element(cond) => {
                inserter.insert_char('(');
                cond.build_sql(inserter);
                inserter.insert_char(')');
            }
            QueryElement::Operator(op) => op.build_sql(inserter),
            QueryElement::LeftBracket => inserter.insert_char('('),
            QueryElement::RightBracket => inserter.insert_char(')'),
        }
    }
}
