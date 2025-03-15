use super::{
    tag::{Payload, TagId},
    ParamInserter,
};
use rusqlite::{types::ToSqlOutput, Connection, Rows, Statement, ToSql};
use strum::EnumDiscriminants;

pub trait BuildSQL {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>);
}

//TODO: Use StatementCreator instead of ParamInserter. Change BuildSQL to only build_sql(creator: &mut StatementCreator).
pub struct StatementCreator<'a> {
    sql: String,
    params: Vec<ToSqlOutput<'a>>,
    error: Option<rusqlite::Error>,
}

impl<'a> StatementCreator<'a> {
    pub fn new() -> Self {
        Self {
            sql: String::new(),
            params: Vec::new(),
            error: None,
        }
    }
    fn insert_param<P: ToSql>(&mut self, param: &'a P) {
        match param.to_sql() {
            Ok(val) => self.params.push(val),
            Err(err) => self.error = Some(err),
        }
    }
    //We might want to add an option with a lending iterator.
    // pub fn insert<I>(&mut self, sql: &str, params: I)
    // where
    //     I: IntoIterator,
    //     I::Item: ToSql + 'a,
    // {
    //     for param in params {
    //         self.insert_param(&param);
    //     }
    // }
    pub fn insert_char(&mut self, ch: char) {
        self.sql.push(ch);
    }
    pub fn insert_text(&mut self, sql: &str) {
        // TODO: check if sql has no param
        self.sql.push_str(sql);
    }
    pub fn insert_one<P: ToSql>(&mut self, sql: &str, param: &'a P) {
        // TODO: check if sql has exactly one param
        self.sql.push_str(sql);
        self.insert_param(param);
    }
    pub fn insert_two<S: ToSql, T: ToSql>(&mut self, sql: &str, param1: &'a S, param2: &'a T) {
        // TODO: check if sql has exactly two params
        self.sql.push_str(sql);
        self.insert_param(param1);
        self.insert_param(param2);
    }
    // Problem: Rows is lazy and has a reference to stmt. stmt has a reference to connection.
    // pub fn query(self, conn: &mut Connection) -> Result<Rows, rusqlite::Error> {
    //     // match self.error {
    //     //     Some(err) => Err(err),
    //     //     None => conn
    //     //         .prepare(&self.sql)?
    //     //         .query(rusqlite::params_from_iter(self.params.iter())),
    //     // }
    //     // OR:
    //     // if let Some(err) = self.error {
    //     //     return Err(err);
    //     // }
    //     // let mut stmt = conn.prepare(&self.sql)?;
    //     // let mut cnt = 1;
    //     // for param in self.params {
    //     //     stmt.raw_bind_parameter(cnt, param)?;
    //     //     cnt += 1;
    //     // }
    //     // let rows = stmt.raw_query();
    //     // Ok(rows)
    //     Err(rusqlite::Error::InvalidQuery)
    // }

    //TODO: try it with these two functions. If this works we might be able to reduce it by using two different structs.
    //TODO: basically StatementCreator will be consumed by stmt() and the result will be consumed by rows().
    //TODO: when this is done we should be able to use both function one after the other -> we have our query function
    //TODO: this however is unsafe is rusts lifetime implementation is not good enough right now...so just don't
    pub fn stmt<'b>(&self, conn: &'b mut Connection) -> Result<Statement<'b>, rusqlite::Error> {
        conn.prepare(&self.sql)
    }

    pub fn rows<'b>(self, stmt: &'b mut Statement) -> Result<Rows<'b>, rusqlite::Error> {
        if let Some(err) = self.error {
            return Err(err);
        }
        // Check parameter count
        if self.params.len() != stmt.parameter_count() {
            return Err(rusqlite::Error::InvalidParameterCount(
                self.params.len(),
                stmt.parameter_count(),
            ));
        }
        let mut cnt = 1;
        for param in self.params {
            stmt.raw_bind_parameter(cnt, param)?;
            cnt += 1;
        }
        let rows = stmt.raw_query();
        Ok(rows)
    }
}

// pub struct ParamInserter<'stmt, 'conn> {
//     stmt: &'stmt mut Statement<'conn>,
//     cnt: usize,
//     error: Option<rusqlite::Error>,
// }

// impl<'stmt, 'conn> ParamInserter<'stmt, 'conn> {
//     pub fn new(stmt: &'stmt mut Statement<'conn>) -> Self {
//         ParamInserter {
//             stmt,
//             cnt: 0,
//             error: None,
//         }
//     }

//     pub fn insert<T: ToSql>(&mut self, param: T) {
//         if self.error.is_none() {
//             if let Err(err) = self.stmt.raw_bind_parameter(self.cnt, param) {
//                 self.error = Some(err);
//             }
//         }
//     }
// }

pub struct Query {
    conditions: Vec<QueryCondition>,
    operations: Vec<BooleanOperator>,
}

impl BuildSQL for Query {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>) {
        if self.conditions.is_empty() {
            inserter.insert_text("SELECT DISTINCT fileid FROM filetag");
        } else {
            inserter.insert_text("SELECT DISTINCT fileid FROM filetag t1 WHERE EXISTS (");
            self.conditions[0].build_sql(inserter);
            inserter.insert_char(')');
            for i in 1..self.conditions.len() {
                self.operations[i - 1].build_sql(inserter);
                inserter.insert_char('(');
                self.conditions[i].build_sql(inserter);
                inserter.insert_char(')');
            }
        }
    }
}
// we assume "tag [relationship payload] ([AND/OR] [NOT] tag [relationship payload])*"
// We assume reverse polish notation (by using the shunting yard algorithm)

#[derive(EnumDiscriminants)]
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

impl PayloadCondition {
    pub fn discriminant(&self) -> PayloadConditionType {
        self.into()
    }
}

impl BuildSQL for PayloadCondition {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>) {
        match self {
            PayloadCondition::Equal(payload) => {
                inserter.insert_one(" AND t2.payload = ?", payload);
            }
            PayloadCondition::NotEqual(payload) => {
                inserter.insert_one(" AND t2.payload <> ?", payload);
            }
            PayloadCondition::Less(payload) => {
                inserter.insert_one(" AND t2.payload < ?", payload);
            }
            PayloadCondition::GreaterOrEqual(payload) => {
                inserter.insert_one(" AND t2.payload >= ?", payload);
            }
            PayloadCondition::LessOrEqual(payload) => {
                inserter.insert_one(" AND t2.payload <= ?", payload);
            }
            PayloadCondition::Greater(payload) => {
                inserter.insert_one(" AND t2.payload > ?", payload);
            }
            PayloadCondition::Between(payload_min, payload_max) => {
                inserter.insert_two(" AND t2.payload BETWEEN ? AND ?", payload_min, payload_max);
            }
            PayloadCondition::NotBetween(payload_min, payload_max) => {
                inserter.insert_two(
                    " AND t2.payload NOT BETWEEN ? AND ?",
                    payload_min,
                    payload_max,
                );
            }
            PayloadCondition::None => {}
        }
    }
}

pub struct QueryCondition {
    tag: TagId,
    condition: PayloadCondition,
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

pub enum BooleanOperator {
    And,
    AndNot,
    Or,
    OrNot,
}

impl BuildSQL for BooleanOperator {
    fn build_sql(&self, inserter: &mut StatementCreator) {
        match self {
            BooleanOperator::And => inserter.insert_text("AND EXISTS"),
            BooleanOperator::AndNot => inserter.insert_text("AND NOT EXISTS"),
            BooleanOperator::Or => inserter.insert_text("OR EXISTS"),
            BooleanOperator::OrNot => inserter.insert_text("OR NOT EXISTS"),
        }
    }
}

pub enum QueryTokenDeprecated {
    // TODO: we want to piece it together ourselves, like a syntax tree. This is easier to maintain. Creating the sql will never be the performance bottleneck!
    Tag(TagId),
    And,
    Or,
    Not,
    Equal,
    NotEqual,
    Less,
    NotLess,
    LessOrEqual,
    NotLessOrEqual,
    Greater,
    NotGreater,
    GreaterOrEqual,
    NotGreaterOrEqual,
    Between,
    BetweenAnd,
    NotBetween,
    NotBetweenAnd,
    Payload(Payload),
}

impl QueryTokenDeprecated {
    /**
     * Return the direction in which the parser should move in in an unspecified range.
     *
     * Example: date > 2024 means not 2024-00-00 but 2024-12-31
     * Example: date >= 2024 means not 2024-12-31 but 2024-00-00
     */
    pub fn bound(&self) -> QueryContextBound {
        match self {
            QueryTokenDeprecated::Tag(_) => QueryContextBound::None,
            QueryTokenDeprecated::And => QueryContextBound::None,
            QueryTokenDeprecated::Or => QueryContextBound::None,
            QueryTokenDeprecated::Not => QueryContextBound::None,
            QueryTokenDeprecated::Equal => QueryContextBound::MinMax,
            QueryTokenDeprecated::NotEqual => QueryContextBound::MinMax,
            QueryTokenDeprecated::Less => QueryContextBound::Min,
            QueryTokenDeprecated::NotLess => QueryContextBound::Min,
            QueryTokenDeprecated::LessOrEqual => QueryContextBound::Max,
            QueryTokenDeprecated::NotLessOrEqual => QueryContextBound::Max,
            QueryTokenDeprecated::Greater => QueryContextBound::Max,
            QueryTokenDeprecated::NotGreater => QueryContextBound::Max,
            QueryTokenDeprecated::GreaterOrEqual => QueryContextBound::Min,
            QueryTokenDeprecated::NotGreaterOrEqual => QueryContextBound::Min,
            QueryTokenDeprecated::Between => QueryContextBound::Min,
            QueryTokenDeprecated::BetweenAnd => QueryContextBound::Max,
            QueryTokenDeprecated::NotBetween => QueryContextBound::Min,
            QueryTokenDeprecated::NotBetweenAnd => QueryContextBound::Max,
            QueryTokenDeprecated::Payload(_) => QueryContextBound::None,
        }
    }
}

pub enum QueryContextBound {
    None,
    Min,
    Max,
    MinMax,
}
