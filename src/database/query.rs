use super::{
    file::FileId,
    tag::{Payload, PayloadType, TagId},
};
// use builder::QueryBuilder;
use condition::PayloadCondition;
use lexer::Token;
use operator::BooleanOperator;
use relation::Relation;
use rusqlite::ToSql;
use smallvec::SmallVec;
pub use statement::StatementCreator;
use strum::IntoDiscriminant;

pub mod ascii;
pub mod builder;
pub mod condition;
pub mod lexer;
mod operator;
mod parser;
pub mod relation;
mod statement;

pub trait BuildSQL {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>);
}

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
            relation: Relation::Equal,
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
    tag: TagId,
    conditions: SmallVec<[QueryConditionToken; 3]>,
}

impl TagConditionQuery {
    pub fn new(id: TagId) -> Self {
        TagConditionQuery {
            tag: id,
            conditions: SmallVec::new(),
        }
    }

    pub fn push(&mut self, condition: QueryConditionToken) {
        self.conditions.push(condition);
    }
}

impl BuildSQL for TagConditionQuery {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>) {
        inserter.insert_one(
            " EXISTS (SELECT 1 FROM filetag t2 WHERE t2.fileid = t1.id AND t2.tagid = ?",
            self.tag.to_sql().expect("SQL Conversion failed"),
        );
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

#[derive(Debug, PartialEq, Eq)]
pub enum QueryTagToken {
    Tag(TagConditionQuery),
    And,
    Or,
    Not,
    LeftParenthesis,
    RightParenthesis,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Query {
    tags: Vec<QueryTagToken>,
    sort: Option<TagId>,
    sort_descending: bool,
}

impl Query {
    pub fn new() -> Self {
        Self {
            tags: Vec::new(),
            sort: None,
            sort_descending: false,
        }
    }

    pub fn with_tokens<T>(iter: T) -> Self
    where
        T: IntoIterator<Item = QueryTagToken>,
    {
        Self {
            tags: iter.into_iter().collect(),
            sort: None,
            sort_descending: false,
        }
    }

    pub fn push(&mut self, element: QueryTagToken) {
        self.tags.push(element);
    }
}

impl BuildSQL for Query {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>) {
        inserter.insert_text("SELECT DISTINCT id");
        if let Some(id) = self.sort.as_ref() {
            inserter.insert_one(", (SELECT tsort.payload FROM filetag tsort WHERE tsort.fileid = t1.id AND tsort.tagid = ? LIMIT 1) AS sorting_payload",
            id.to_sql().expect("SQL Conversion failed"));
        }
        inserter.insert_text(" FROM file t1");
        if !self.tags.is_empty() {
            inserter.insert_text(" WHERE EXISTS ");
            for element in &self.tags {
                element.build_sql(inserter);
            }
        }
        if self.sort.is_some() {
            inserter.insert_text(" ORDER BY sorting_payload");
            if self.sort_descending {
                inserter.insert_text(" DESC");
            }
        }
        inserter.insert_char(';');
    }
}

impl BuildSQL for QueryTagToken {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>) {
        match self {
            QueryTagToken::Tag(tag_query) => tag_query.build_sql(inserter),
            QueryTagToken::And => todo!(),
            QueryTagToken::Or => todo!(),
            QueryTagToken::Not => todo!(),
            QueryTagToken::LeftParenthesis => todo!(),
            QueryTagToken::RightParenthesis => todo!(),
        }
    }
}
