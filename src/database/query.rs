use super::statement::SqlStatement;
use super::{
    parser::{query::QueryParser, ParseError},
    tag::TagId,
    BuildSQL, Database,
};
use condition::TagConditionQuery;
use rusqlite::ToSql;

pub mod condition;
pub mod relation;
pub mod tag;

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
    errors: Vec<ParseError>,
}

impl Query {
    pub fn parse(db: &Database, query: &str) -> Self {
        QueryParser::parse(db, query)
    }

    // pub fn with_tokens<T>(iter: T) -> Self
    // where
    //     T: IntoIterator<Item = QueryTagToken>,
    // {
    //     Self {
    //         tags: iter.into_iter().collect(),
    //         sort: None,
    //         sort_descending: false,
    //         errors: Vec::new(),
    //     }
    // }

    pub fn push(&mut self, element: QueryTagToken) {
        self.tags.push(element);
    }

    pub fn push_err(&mut self, err: ParseError) {
        self.errors.push(err);
    }
}

impl<'a> BuildSQL<'a> for &'a Query {
    fn build_sql(self, inserter: &mut SqlStatement<'a>) {
        inserter.push_str("SELECT DISTINCT id AS fileid");
        if let Some(id) = self.sort.as_ref() {
            inserter.push(", (SELECT tsort.payload FROM filetag tsort WHERE tsort.fileid = t1.id AND tsort.tagid = ? LIMIT 1) AS sorting_payload",
            [id.to_sql().expect("SQL Conversion failed")]);
        }
        inserter.push_str(" FROM file t1");
        if !self.tags.is_empty() {
            inserter.push_str(" WHERE");
            for element in &self.tags {
                element.build_sql(inserter);
            }
        }
        if self.sort.is_some() {
            inserter.push_str(" ORDER BY sorting_payload");
            if self.sort_descending {
                inserter.push_str(" DESC");
            }
        }
        inserter.push_char(';');
    }
}

impl<'a> BuildSQL<'a> for &'a QueryTagToken {
    fn build_sql(self, inserter: &mut SqlStatement<'a>) {
        match self {
            QueryTagToken::Tag(tag_query) => tag_query.build_sql(inserter),
            QueryTagToken::And => inserter.push_str(" AND"),
            QueryTagToken::Or => inserter.push_str(" OR"),
            QueryTagToken::Not => inserter.push_str(" NOT"),
            QueryTagToken::LeftParenthesis => inserter.push_char('('),
            QueryTagToken::RightParenthesis => inserter.push_char(')'),
        }
    }
}
