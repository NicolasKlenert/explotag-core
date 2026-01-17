use crate::database::column::ToSqlInsertionParam;
use crate::database::statement::delcat;
use crate::database::tag::manager::{CreatorManager, TagManager};
use crate::database::tag::none::NoPayload;

use super::statement::SqlStatement;
use super::{
    BuildSQL, Database,
    parser::{ParseError, query::QueryParser},
    tag::Payload,
    tag::TagId,
};
use condition::StringTagConditionQuery;
use condition::TagConditionQuery;
use relation::Relation;
use rusqlite::ToSql;
use time::error::Parse;

pub mod condition;
pub mod relation;
pub mod tag;

#[derive(Debug, PartialEq, Eq, Default)]
pub struct Query {
    tags: Vec<QueryTagToken>,
    sort: Option<TagId>,
    sort_descending: bool,
    errors: Vec<ParseError>,
}

/**
 * Sorted after precedence (higher is stronger)
 */
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryTagToken {
    StringTag(String),
    StringPayload(String),
    Tag(TagId),
    Relation(Relation),
    Payload(Payload),
    Not,
    ExplicitAnd,
    Or,
    ImplicitAnd,
    LeftParenthesis,
    RightParenthesis,
}

impl QueryTagToken {
    /**
     * Returns precedence of operator or 0 if not applicable
     */
    pub fn precedence(&self) -> u8 {
        match self {
            QueryTagToken::Not => 1,
            QueryTagToken::ExplicitAnd => 2,
            QueryTagToken::Or => 3,
            QueryTagToken::ImplicitAnd => 4,
            _ => 0,
        }
    }

    pub fn arity(&self) -> u8 {
        match self {
            QueryTagToken::Not => 1,
            QueryTagToken::ExplicitAnd => 2,
            QueryTagToken::Or => 2,
            QueryTagToken::ImplicitAnd => 2,
            _ => 0,
        }
    }
}

impl Query {
    pub fn parse(query: &str) -> Self {
        QueryParser::parse(query)
    }

    pub fn with_tokens<T>(iter: T) -> Self
    where
        T: IntoIterator<Item = QueryTagToken>,
    {
        Self {
            tags: iter.into_iter().collect(),
            sort: None,
            sort_descending: false,
            errors: Vec::new(),
        }
    }

    pub fn push(&mut self, element: QueryTagToken) {
        self.tags.push(element);
    }

    pub fn last(&self) -> Option<&QueryTagToken> {
        self.tags.last()
    }

    pub fn pop(&mut self) -> Option<QueryTagToken> {
        self.tags.pop()
    }

    pub fn push_err(&mut self, err: ParseError) {
        self.errors.push(err);
    }

    /**
     * Convert all String Tags and String Payloads to their native form.
     *
     * For this, we need tagmanager, creatormanager and maybe more in the future...
     */
    pub fn resolve<T, C>(mut self, tm: &T, cm: &C) -> Self
    where
        T: TagManager,
        C: CreatorManager,
    {
        // go through all query tokens and change identifiers with tm and string payload with creator type with cm
        todo!();
    }

    /**
     * Normalize the query such that the order of the operators/tags are the order they should be executed as.
     * This is also called the inverse polish notation. We use the Shunting yard algorithm to achieve this form.
     *
     * Returns: A Query in RPN (Reverse Polish Notatin) and thus does not contain any Parenthesis
     */
    pub fn normalize(self) -> Self {
        let mut stack = Vec::<QueryTagToken>::new();
        let mut result = Vec::with_capacity(self.tags.len());
        for token in self.tags {
            match token {
                op @ (QueryTagToken::Not
                | QueryTagToken::ExplicitAnd
                | QueryTagToken::Or
                | QueryTagToken::ImplicitAnd) => {
                    while stack
                        .last()
                        .is_some_and(|op2| op.precedence() >= op2.precedence())
                    {
                        result.push(stack.pop().unwrap());
                    }
                    stack.push(op.clone());
                }
                op @ QueryTagToken::LeftParenthesis => stack.push(op.clone()),
                QueryTagToken::RightParenthesis => {
                    while stack
                        .last()
                        .is_some_and(|op2| op2 != &QueryTagToken::LeftParenthesis)
                    {
                        result.push(stack.pop().unwrap());
                    }
                    if stack.pop().is_none() {
                        todo!();
                        // self.errors.push();
                    }
                }
                parens => result.push(parens),
            }
        }
        while let Some(token) = stack.pop() {
            match token {
                QueryTagToken::LeftParenthesis | QueryTagToken::RightParenthesis => todo!(), // self.errors.push();
                op => result.push(op),
            }
        }
        Self {
            tags: result,
            sort: self.sort,
            sort_descending: self.sort_descending,
            errors: self.errors,
        }
    }

    /** Input: MUST be normalized!
     *
     * Normalized form does not have any parenthesis. To create sql with the normalized form, we use the inverse of shunting yard algorithm.
     * That is, we put numbers onto the stack and if an operator comes, we pop the last numbers from the stack and surround them with parenthesis.
     *
     * Returns: A Query which only contains QueryTagTokens direclty translatable to SQL
     */
    pub fn sqlable(mut self) -> Self {
        let mut stack = Vec::<QueryTagToken>::new();
        let mut buffer = Vec::with_capacity(self.tags.len());
        while let Some(token) = self.tags.pop() {
            match token {
                QueryTagToken::Tag(condition) => {
                    stack.push(QueryTagToken::Tag(condition.clone()));
                    Self::move_tag_condition(&mut self.tags, &mut stack);
                }
                op @ (QueryTagToken::Not
                | QueryTagToken::ExplicitAnd
                | QueryTagToken::Or
                | QueryTagToken::ImplicitAnd) => {
                    // copy n values to buffer
                    for _ in 0..op.arity() {
                        Self::move_expression_unit(&mut stack, &mut buffer);
                    }
                    // construct new unit expression
                    stack.push(QueryTagToken::LeftParenthesis);
                    if op.arity() == 2 {
                        Self::move_expression_unit(&mut buffer, &mut stack);
                    }
                    stack.push(op);
                    Self::move_expression_unit(&mut buffer, &mut stack);
                    stack.push(QueryTagToken::RightParenthesis);
                }
                _ => panic!("Tokens in wrong places!"),
            }
        }
        Self {
            tags: stack,
            sort: self.sort,
            sort_descending: self.sort_descending,
            errors: self.errors,
        }
    }

    fn move_tag_condition(from: &mut Vec<QueryTagToken>, to: &mut Vec<QueryTagToken>) {
        if from
            .last()
            .is_some_and(|rel| matches!(rel, QueryTagToken::Relation(_)))
        {
            to.push(from.pop().unwrap());
        }
        to.push(
            from.pop()
                .expect("No condition after relation [move_expression_unit]"),
        );
    }

    fn move_expression_unit(from: &mut Vec<QueryTagToken>, to: &mut Vec<QueryTagToken>) {
        let elem = from.pop().expect("Operator should not be first");
        if let QueryTagToken::Tag(_) = elem {
            to.push(elem);
            Self::move_tag_condition(from, to);
        } else if let QueryTagToken::RightParenthesis = elem {
            let mut level = 1;
            to.push(elem);
            loop {
                let elem = from.pop().expect("No closing parenthesis!");
                match elem {
                    QueryTagToken::RightParenthesis => {
                        level += 1;
                        to.push(QueryTagToken::RightParenthesis);
                    }
                    QueryTagToken::LeftParenthesis => {
                        level -= 1;
                        to.push(QueryTagToken::LeftParenthesis);
                        if level == 0 {
                            break;
                        }
                    }
                    op => to.push(op),
                }
            }
        } else {
            panic!("This should not happen!")
        }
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
        }
        let mut index = 0;
        while index < self.tags.len() {
            match &self.tags[index] {
                QueryTagToken::StringTag(str) | QueryTagToken::StringPayload(str) => {
                    delcat!(inserter; " ", str.as_str())
                }
                QueryTagToken::Tag(id) => {
                    // we need to check if there is relation and payload
                    if let Some(QueryTagToken::Relation(relation)) = self.tags.get(index + 1)
                        && let Some(QueryTagToken::Payload(payload)) = self.tags.get(index + 2)
                    {
                        delcat!(inserter; " EXISTS (SELECT 1 FROM ", payload.tablename(),
                        " t2 WHERE t2.fileid = t1.id AND t2.tagid = ", id.to_sql().expect("SQL Conversion failed"),
                        " AND ", payload.columns(), relation, payload, ")");
                        index += 2;
                    } else {
                        delcat!(inserter; " EXISTS (SELECT 1 FROM ", NoPayload::TABLE,
                        " t2 WHERE t2.fileid = t1.id AND t2.tagid = ", id.to_sql().expect("SQL Conversion failed"), ")");
                    }
                }
                QueryTagToken::Relation(_) | QueryTagToken::Payload(_) => {
                    panic!("Relation or Payload without tag")
                }
                QueryTagToken::Not => inserter.push_str(" NOT"),
                QueryTagToken::ExplicitAnd | QueryTagToken::ImplicitAnd => {
                    inserter.push_str(" AND")
                }
                QueryTagToken::Or => inserter.push_str(" OR"),
                QueryTagToken::LeftParenthesis => inserter.push_char('('),
                QueryTagToken::RightParenthesis => inserter.push_char(')'),
            }
            index += 1;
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
            QueryTagToken::StringTag(str) | QueryTagToken::StringPayload(str) => {
                inserter.push_char(' ');
                inserter.push_str(str);
            }
            QueryTagToken::Tag(id) => {
                inserter.push_str(" ?");
                inserter.push_param(id.into());
            }
            QueryTagToken::Relation(relation) => relation.build_sql(inserter),
            QueryTagToken::Payload(payload) => payload.build_sql(inserter),
            QueryTagToken::ImplicitAnd | QueryTagToken::ExplicitAnd => inserter.push_str(" AND"),
            QueryTagToken::Or => inserter.push_str(" OR"),
            QueryTagToken::Not => inserter.push_str(" NOT"),
            QueryTagToken::LeftParenthesis => inserter.push_char('('),
            QueryTagToken::RightParenthesis => inserter.push_char(')'),
        }
    }
}

mod tests {

    use super::*;
    use crate::database::tag::PayloadType;
    use crate::database::tag::manager::TagManagerDummy;

    #[test]
    fn test_sql_query() {
        // let tm = TagManagerDummy::new();
        // tm.create("author", PayloadType::Creator);
        let query = Query::parse("author=author1");
    }
}
