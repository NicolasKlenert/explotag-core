use rusqlite::ToSql;
use strum::IntoDiscriminant;

use crate::database::{
    file::FileId,
    tag::{Payload, TagId},
    BuildSQL,
};

use super::{relation::Relation, StatementCreator};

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

impl BuildSQL for TagQuery {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>) {
        let sql = format!(
            "SELECT 1 FROM {} t2 WHERE t2.fileid = ? AND t2.tagid = ?",
            self.payload.discriminant().tablename()
        );
        inserter.insert_two(
            &sql,
            self.file.to_sql().expect("SQL Conversion failed"),
            self.tag.to_sql().expect("SQL Conversion failed"),
        );
        if matches!(self.payload, Payload::None(_)) {
            return;
        }
        inserter.insert_text(" AND ");
        self.payload.discriminant().build_sql_columns(inserter);
        self.relation.build_sql(inserter);
        self.payload.build_sql(inserter);
    }
}
