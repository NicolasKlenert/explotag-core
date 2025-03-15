use super::tag::{Payload, TagId};
use element::QueryElement;
pub use statement::StatementCreator;

mod condition;
mod element;
mod lexer;
mod operator;
mod statement;

pub trait BuildSQL {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>);
}

/**
 * Query which is translatable to SQL Query and can be parsed from String.
 * It is important to note that the query is not directly constructed from a String, the job takes a lexer and parser, as this is rather complicated.
 * See lexer in parser.rs!
 * Before that, we might want to refactor the code to be smaller per file!
 */
#[derive(Debug, Default)]
pub struct Query {
    conditions: Vec<QueryElement>,
    sort: Option<TagId>,
    sort_descending: bool,
}

impl BuildSQL for Query {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>) {
        inserter.insert_text("SELECT DISTINCT t1.fileid");
        if let Some(id) = self.sort.as_ref() {
            inserter.insert_one(", (SELECT tsort.payload FROM filetag tsort WHERE tsort.fileid = t1.fileid AND tsort.tagid = ? LIMIT 1) AS sorting_payload", id);
        }
        inserter.insert_text(" FROM filetag t1");
        if !self.conditions.is_empty() {
            inserter.insert_text(" WHERE EXISTS ");
            for element in &self.conditions {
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

// we assume "tag [relationship payload] ([AND/OR] [NOT] tag [relationship payload])*"
// We assume reverse polish notation (by using the shunting yard algorithm) -> this is not implemented yet!
