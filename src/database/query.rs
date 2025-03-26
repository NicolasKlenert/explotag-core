use super::tag::{Payload, PayloadType, TagId};
// use builder::QueryBuilder;
use condition::PayloadCondition;
use lexer::Token;
use operator::BooleanOperator;
pub use statement::StatementCreator;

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
    tag: TagId,
    //TODO: instead of Payloadcondition, use payload and a conditiontype. Also save mask! (this might be saved in payload...)
    condition: PayloadCondition,
}

//TODO: change TagQuery such that it has a list of conditions. Each condition is a relation and a payload.
impl TagQuery {
    pub fn new(id: TagId) -> Self {
        TagQuery {
            tag: id,
            condition: PayloadCondition::None,
        }
    }

    pub fn set_condition(&mut self, condition: PayloadCondition) {
        self.condition = condition;
    }
}

impl BuildSQL for TagQuery {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>) {
        inserter.insert_one(
            " EXISTS (SELECT 1 FROM filetag t2 WHERE t2.fileid = t1.id AND t2.tagid = ?",
            &self.tag,
        );
        if self.condition == PayloadCondition::None {
            inserter.insert_char(')');
        } else {
            inserter.insert_text(" AND (");
            self.condition.build_sql(inserter);
            inserter.insert_text("))");
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum QueryTagToken {
    Tag(TagQuery),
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
            inserter.insert_one(", (SELECT tsort.payload FROM filetag tsort WHERE tsort.fileid = t1.id AND tsort.tagid = ? LIMIT 1) AS sorting_payload", id);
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
