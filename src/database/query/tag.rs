use rusqlite::ToSql;

use crate::database::{
    file::FileId,
    statement::delcat,
    tag::{Payload, TagId},
    BuildSQL,
};

use super::{relation::Relation, SqlStatement};

#[derive(Debug, PartialEq, Eq)]
pub struct TagQuery {
    file: FileId,
    tag: TagId,
    relation: Relation,
    payload: Payload,
}

impl TagQuery {
    pub fn equal(file: FileId, tag: TagId, payload: Payload) -> Self {
        Self {
            file,
            tag,
            relation: Relation::Is,
            payload,
        }
    }
}

impl<'a> BuildSQL<'a> for &'a TagQuery {
    fn build_sql(self, inserter: &mut SqlStatement<'a>) {
        delcat!(inserter, "SELECT 1 FROM " self.payload.discriminant().tablename() " t2 WHERE t2.fileid = ? AND t2.tagid = ?");
        inserter.push_param(self.file.to_sql().expect("SQL Conversion failed"));
        inserter.push_param(self.tag.to_sql().expect("SQL Conversion failed"));
        if matches!(self.payload, Payload::None(_)) {
            return;
        }
        inserter.push_str(" AND ");
        self.payload.discriminant().build_sql_columns(inserter);
        self.relation.build_sql(inserter);
        self.payload.build_sql(inserter);
    }
}
