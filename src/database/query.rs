use super::tag::{Payload, PayloadType, TagId};
// use builder::QueryBuilder;
use condition::PayloadCondition;
use element::QueryElement;
use lexer::Token;
use operator::BooleanOperator;
pub use statement::StatementCreator;

pub mod ascii;
pub mod builder;
pub mod condition;
mod element;
pub mod lexer;
mod operator;
mod parser;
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

/**
 * Query which is translatable to SQL Query and can be parsed from String.
 * It is important to note that the query is not directly constructed from a String, the job takes a lexer and parser, as this is rather complicated.
 * See lexer in parser.rs!
 * Before that, we might want to refactor the code to be smaller per file!
 */
#[derive(Debug, Default, PartialEq, Eq)]
pub struct QueryDeprecated {
    conditions: Vec<QueryElement>,
    sort: Option<(TagId, PayloadType)>,
    sort_descending: bool,
}

impl QueryDeprecated {
    // pub fn builder() -> QueryBuilder {
    //     QueryBuilder::new()
    // }

    pub fn new() -> Self {
        Self::default()
    }

    fn from_iter<I>(iter: I) -> Self
    where
        I: Iterator<Item = QueryElement>,
    {
        Self {
            conditions: Vec::from_iter(iter),
            sort: None,
            sort_descending: false,
        }
    }

    fn push(&mut self, element: QueryElement) {
        self.conditions.push(element);
    }

    /**
     * PANIC: Panics if query is empty
     */
    fn replace(&mut self, element: QueryElement) {
        let last = self.conditions.len() - 1;
        self.conditions[last] = element;
    }

    fn insert(&mut self, index: usize, element: QueryElement) {
        self.conditions.insert(index, element);
    }

    fn clear(&mut self) {
        self.conditions.clear();
        self.sort = None;
        self.sort_descending = false;
    }

    fn len(&self) -> usize {
        self.conditions.len()
    }

    /**
     * Calculate the current negation of a tag (ignores conditions)
     */
    fn tag_negation(&self, pos: usize) -> Option<bool> {
        let mut brackets = Vec::new();
        let mut inside_condition = false;
        let mut negation = false;

        for i in 1..pos {
            match self.conditions[i] {
                QueryElement::ConditionStart => inside_condition = true,
                QueryElement::ConditionEnd => inside_condition = false,
                QueryElement::BracketOpen => {
                    if !inside_condition {
                        brackets.push(
                            self.conditions[i - 1] == QueryElement::Operator(BooleanOperator::Not),
                        );
                        negation = !negation;
                    }
                }
                QueryElement::BracketClose => {
                    if !inside_condition {
                        let flip = brackets.pop()?;
                        negation ^= flip;
                    }
                }
                _ => {}
            }
        }
        Some(negation)
    }

    /**
     * Calculates the position the and/or should be (or already is)
     */
    fn tag_connection(&self, mut pos: usize) -> Option<usize> {
        loop {
            if pos == 0 {
                return None;
            }
            pos -= 1;
            if self.conditions[pos] != QueryElement::BracketOpen
                || self.conditions[pos] != QueryElement::Operator(BooleanOperator::Not)
            {
                return Some(pos);
            }
        }
    }

    fn valid_brackets(&self, start: usize, end: usize) -> bool {
        let mut cnt = 0;
        for i in start..end {
            match self.conditions[i] {
                QueryElement::BracketOpen => cnt += 1,
                QueryElement::BracketClose => {
                    if cnt == 0 {
                        return false;
                    } else {
                        cnt -= 1;
                    }
                }
                _ => {}
            }
        }
        cnt == 0
    }
}

impl BuildSQL for QueryDeprecated {
    fn build_sql<'a>(&'a self, inserter: &mut StatementCreator<'a>) {
        inserter.insert_text("SELECT DISTINCT id");
        if let Some((id, payload_type)) = self.sort.as_ref() {
            inserter.insert_one(", (SELECT tsort.payload FROM filetag tsort WHERE tsort.fileid = t1.id AND tsort.tagid = ? LIMIT 1) AS sorting_payload", id);
            todo!()
            //TODO: payload is not want we want to sort, but the payload given by sort. sort:date{year,month} and default is for sort all columns one after the other.
        }
        inserter.insert_text(" FROM file t1");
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
