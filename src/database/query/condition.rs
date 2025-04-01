use rusqlite::ToSql;
use smallvec::SmallVec;

use crate::database::{
    statement::delcat,
    tag::{Payload, PayloadType, TagId},
    BuildSQL,
};

use super::{relation::Relation, SqlStatement};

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

impl<'a> BuildSQL<'a> for &QueryConditionToken {
    fn build_sql(self, inserter: &mut SqlStatement<'a>) {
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

impl<'a> BuildSQL<'a> for &'a TagConditionQuery {
    fn build_sql(self, inserter: &mut SqlStatement<'a>) {
        delcat!(inserter, " EXISTS (SELECT 1 FROM " self.payload_type.tablename() " t2 WHERE t2.fileid = t1.id AND t2.tagid = ?");
        inserter.push_param(self.tag.to_sql().expect("SQL Conversion failed"));
        if self.conditions.is_empty() {
            inserter.push_char(')');
        } else {
            inserter.push_str(" AND (");
            for condition in &self.conditions {
                condition.build_sql(inserter);
            }
            inserter.push_str("))");
        }
    }
}
