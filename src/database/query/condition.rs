use rusqlite::ToSql;
use smallvec::SmallVec;

use crate::database::{
    tag::{Payload, PayloadType, TagId},
    BuildSQL,
};

use super::{relation::Relation, StatementCreator};

#[derive(Debug, PartialEq, Eq)]
pub enum QueryConditionToken {
    Payload(Payload),
    Relation(Relation),
    And,
    Or,
    Not,
    LeftParenthesis,
    RightParenthesis,
}

impl BuildSQL for QueryConditionToken {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>) {
        todo!()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct TagConditionQuery {
    pub(crate) tag: TagId,
    pub(crate) payload_type: PayloadType,
    pub(crate) conditions: SmallVec<[QueryConditionToken; 3]>,
}

impl TagConditionQuery {
    pub fn new(id: TagId, payload_type: PayloadType) -> Self {
        TagConditionQuery {
            tag: id,
            payload_type,
            conditions: SmallVec::new(),
        }
    }

    pub fn push(&mut self, condition: QueryConditionToken) {
        self.conditions.push(condition);
    }
}

impl BuildSQL for TagConditionQuery {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>) {
        let sql = format!(
            " EXISTS (SELECT 1 FROM {} t2 WHERE t2.fileid = t1.id AND t2.tagid = ?",
            self.payload_type.tablename()
        );
        inserter.insert_one(&sql, self.tag.to_sql().expect("SQL Conversion failed"));
        if self.conditions.is_empty() {
            inserter.insert_char(')');
        } else {
            inserter.insert_text(" AND (");
            for condition in &self.conditions {
                condition.build_sql(inserter);
            }
            inserter.insert_text("))");
        }
    }
}
