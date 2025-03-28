use super::{
    file::FileId,
    tag::{Payload, PayloadType, TagId},
    Database,
};
use builder::QueryBuilderError;
// use builder::QueryBuilder;
use condition::PayloadCondition;
use lexer::Token;
use operator::BooleanOperator;
use parser::Parser;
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
    payload_type: PayloadType,
    conditions: SmallVec<[QueryConditionToken; 3]>,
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

#[derive(Debug, PartialEq, Eq)]
pub enum QueryTagToken {
    Tag(TagConditionQuery),
    And,
    Or,
    Not,
    LeftParenthesis,
    RightParenthesis,
}

#[derive(Debug, PartialEq, Eq, Default)]
pub struct Query {
    tags: Vec<QueryTagToken>,
    sort: Option<TagId>,
    sort_descending: bool,
}

impl Query {
    pub fn parse(db: &Database, query: &str) -> Result<Self, QueryBuilderError> {
        Parser::parse(db, query)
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
        inserter.insert_text("SELECT DISTINCT id AS fileid");
        if let Some(id) = self.sort.as_ref() {
            inserter.insert_one(", (SELECT tsort.payload FROM filetag tsort WHERE tsort.fileid = t1.id AND tsort.tagid = ? LIMIT 1) AS sorting_payload",
            id.to_sql().expect("SQL Conversion failed"));
        }
        inserter.insert_text(" FROM file t1");
        if !self.tags.is_empty() {
            inserter.insert_text(" WHERE");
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
            QueryTagToken::And => inserter.insert_text(" AND"),
            QueryTagToken::Or => inserter.insert_text(" OR"),
            QueryTagToken::Not => inserter.insert_text(" NOT"),
            QueryTagToken::LeftParenthesis => inserter.insert_char('('),
            QueryTagToken::RightParenthesis => inserter.insert_char(')'),
        }
    }
}
