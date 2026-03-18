use crate::bind::Bind;
use crate::bind::Binder;
use crate::database::parser::Span;
use crate::database::statement::delcat;
use crate::database::tag::PayloadType;
use crate::database::tag::manager::TagManager;

use super::statement::SqlStatement;
use super::{
    BuildSQL,
    parser::{ParseError, query::QueryParser},
    tag::Payload,
    tag::TagId,
};
use explotag_macros::bind;
use relation::Relation;
use rusqlite::ToSql;

pub mod condition;
pub mod relation;
pub mod tag;

/**
 * Query Pipeline:
 * 1) Parsing
 * 2) Getting List of IDs (and Payload Types) from TagName
 * 3) For each TagId, we try to parse payload given the payload type
 * 4) If successfull, we use the payload columns in the buildSQL to check for the specified payload in the database
 * 5) Non successfull payload parsing is ignored (as long as another valid tagid was found). [basically different payload types are just different payloads]
 * 6) Sort Tag MUST be unique!
 */

#[derive(Debug, PartialEq, Default)]
pub struct Query {
    tags: Vec<QueryTagToken>,
    sort: Option<TagId>,
    sort_descending: bool,
    errors: Vec<ParseError>,
}

/**
 * Sorted after precedence (higher is stronger)
 */
#[derive(Debug, Clone, PartialEq)]
pub enum QueryTagToken {
    StringTag(String),
    StringPayload(String),
    Tag((TagId, PayloadType)),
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
     * Returns precedence of operator or 0 if not applicable.
     * The higher the precedence the "stronger" the bonding effect of the operator
     */
    pub fn precedence(&self) -> u8 {
        match self {
            QueryTagToken::Not => 4,
            QueryTagToken::ExplicitAnd => 3,
            QueryTagToken::Or => 2,
            QueryTagToken::ImplicitAnd => 1,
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
     * Convert all String Tags to their native form. Sort Tag must be uniquely identified (full path). Also parse the payload type!
     */
    pub fn resolve<T>(mut self, tm: &T) -> Self
    where
        T: TagManager,
    {
        // Simple Mapping is not possible as we need to interact with StringTag and StringPayload at the same time

        let mut last_resolve = None;
        for token in &mut self.tags {
            match token {
                QueryTagToken::StringTag(s) => {
                    let Ok((id, kind)) = tm.get(s) else {
                        // TODO: convert TagManager error to ParseError
                        self.errors.push(ParseError::critical(
                            Span::new(0, 0),
                            "tag name does not exist".to_owned(),
                        ));
                        continue;
                    };
                    *token = QueryTagToken::Tag((id, kind));
                    last_resolve = Some(kind);
                }
                QueryTagToken::StringPayload(s) => {
                    let Some(kind) = last_resolve else {
                        self.errors.push(ParseError::critical(
                            Span::new(0, 0),
                            "no tag given before payload".to_owned(),
                        ));
                        continue;
                    };
                    let Ok(payload) = kind.parse(s) else {
                        // TODO: make parsing error dependent on payload string
                        self.errors.push(ParseError::critical(
                            Span::new(0, 0),
                            "payload could not be parsed".to_owned(),
                        ));
                        continue;
                    };
                    *token = QueryTagToken::Payload(payload);
                }
                _ => { /* noop */ }
            }
        }
        // go through all query tokens and change identifiers with tm
        self
    }

    /**
     * Normalize the query such that the order of the operators/tags are the order they should be executed as.
     * This is also called the inverse polish notation. We use the Shunting yard algorithm to achieve this form.
     *
     * Returns: A Query in RPN (Reverse Polish Notatin) and thus does not contain any Parenthesis
     */
    pub fn normalize(self) -> Self {
        // TODO: parenthesis do not work properly...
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
                        .is_some_and(|op2| op.precedence() <= op2.precedence())
                    {
                        result.push(stack.pop().unwrap());
                    }
                    stack.push(op.clone());
                }
                QueryTagToken::LeftParenthesis => stack.push(QueryTagToken::LeftParenthesis),
                QueryTagToken::RightParenthesis => {
                    while stack
                        .last()
                        .is_some_and(|op2| op2 != &QueryTagToken::LeftParenthesis)
                    {
                        result.push(stack.pop().unwrap());
                    }
                    if stack.pop().is_none() {
                        todo!("error is bracket was not opened");
                        // self.errors.push();
                    }
                }
                parens => result.push(parens),
            }
        }
        while let Some(token) = stack.pop() {
            match token {
                QueryTagToken::LeftParenthesis => todo!("error as bracket was not closed"), // self.errors.push();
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

    /** Input: MUST be in normalized order!
     *
     * Normalized form does not have any parenthesis. To create sql with the normalized form, we use the inverse of shunting yard algorithm.
     * That is, we put numbers onto the stack and if an operator comes, we pop the last numbers from the stack and surround them with parenthesis.
     *
     * Returns: A Query which only contains QueryTagTokens direclty translatable to SQL
     */
    pub fn sqlable(mut self) -> Self {
        let mut stack = Vec::<QueryTagToken>::new();
        let mut buffer = Vec::with_capacity(self.tags.len());
        // we need to reverse order to be able to use the same memory (no new allocations, just moves)
        self.tags.reverse();
        while let Some(token) = self.tags.pop() {
            match token {
                QueryTagToken::Tag(_) | QueryTagToken::StringTag(_) => {
                    stack.push(token);
                    Self::move_tag_condition(&mut self.tags, &mut stack);
                }
                op @ (QueryTagToken::Not
                | QueryTagToken::ExplicitAnd
                | QueryTagToken::Or
                | QueryTagToken::ImplicitAnd) => {
                    // copy n values to buffer
                    for _ in 0..op.arity() {
                        Self::move_expression_unit_reverse(&mut stack, &mut buffer);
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
                op => panic!("Token {:?} found", op),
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
            to.push(
                from.pop()
                    .expect("No condition after relation [move_expression_unit]"),
            );
            // swap tag and payload so they are in the correct order
            // let len = to.len();
            // to.swap(len - 3, len - 1);
        }
    }

    fn move_expression_unit(from: &mut Vec<QueryTagToken>, to: &mut Vec<QueryTagToken>) {
        let elem = from.pop().expect("Operator should not be first");
        if matches!(elem, QueryTagToken::Tag(_) | QueryTagToken::StringTag(_)) {
            to.push(elem);
            Self::move_tag_condition(from, to);
        } else if let QueryTagToken::LeftParenthesis = elem {
            let mut level = 1;
            to.push(elem);
            loop {
                let elem = from.pop().expect("No closing parenthesis!");
                match elem {
                    QueryTagToken::LeftParenthesis => {
                        level += 1;
                        to.push(QueryTagToken::LeftParenthesis);
                    }
                    QueryTagToken::RightParenthesis => {
                        level -= 1;
                        to.push(QueryTagToken::RightParenthesis);
                        if level == 0 {
                            break;
                        }
                    }
                    op => to.push(op),
                }
            }
        } else {
            //TODO: check if unreachable?!
            panic!("This should not happen!")
        }
    }

    fn move_expression_unit_reverse(from: &mut Vec<QueryTagToken>, to: &mut Vec<QueryTagToken>) {
        let elem = from.pop().expect("Operator should not be first");
        if matches!(elem, QueryTagToken::Tag(_) | QueryTagToken::StringTag(_)) {
            to.push(elem);
        } else if matches!(
            elem,
            QueryTagToken::Payload(_) | QueryTagToken::StringPayload(_)
        ) {
            to.push(elem);
            // TODO: relation and tag MUST exist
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
            // Check if unreachable?
            panic!("This should not happen!")
        }
    }
}

impl<'a> Bind<SqlStatement<'a>> for &'a Query {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        bind!(binder, "SELECT id, name, path");
        // TODO: sort
        // inserter.push(", (SELECT tsort.payload FROM filetag tsort WHERE tsort.fileid = t1.id AND tsort.tagid = ? LIMIT 1) AS sorting_payload",
        bind!(binder, " FROM file t1");
        if !self.tags.is_empty() {
            bind!(binder, " WHERE");
        }
        let mut index = 0;
        while index < self.tags.len() {
            match &self.tags[index] {
                QueryTagToken::StringTag(_) | QueryTagToken::StringPayload(_) => {
                    panic!("string tag or payload string still there");
                }
                QueryTagToken::Tag((id, kind)) => {
                    bind!(
                        binder,
                        " EXISTS (SELECT 1 FROM {#kind.tablename()} t2 WHERE t2.fileid = t1.id AND t2.tagid = {id}"
                    );
                    // we need to check if there is relation and payload
                    if let Some(QueryTagToken::Relation(relation)) = self.tags.get(index + 1)
                        && let Some(QueryTagToken::Payload(payload)) = self.tags.get(index + 2)
                    {
                        if kind.permissive_comparison() {
                            bind!(
                                binder,
                                " AND (({#kind.columns()}) {#relation} ({payload})) IS NOT FALSE"
                            );
                        } else {
                            bind!(binder, " AND ({#kind.columns()}) {#relation} ({payload})");
                        }
                        index += 2;
                    }
                    bind!(binder, ")");
                }
                QueryTagToken::Relation(_) | QueryTagToken::Payload(_) => {
                    panic!("Relation or Payload without tag")
                }
                QueryTagToken::Not => bind!(binder, " NOT"),
                QueryTagToken::ExplicitAnd | QueryTagToken::ImplicitAnd => {
                    bind!(binder, " AND")
                }
                QueryTagToken::Or => bind!(binder, " OR"),
                QueryTagToken::LeftParenthesis => bind!(binder, "("),
                QueryTagToken::RightParenthesis => bind!(binder, ")"),
            }
            index += 1;
        }
        // if self.sort.is_some() {
        //     bind!(binder, " ORDER BY sorting_payload");
        //     if self.sort_descending {
        //         bind!(binder, " DESC");
        //     }
        // }
        bind!(binder, ";");
    }
}

impl<'a> BuildSQL<'a> for &'a Query {
    fn build_sql(self, inserter: &mut SqlStatement<'a>) {
        inserter.push_str("SELECT id AS fileid");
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
                QueryTagToken::Tag((id, kind)) => {
                    bind!(
                        inserter,
                        " EXISTS (SELECT 1 FROM {#kind.tablename()} t2 WHERE t2.fileid = t1.id AND t2.tagid = {id}"
                    );
                    // we need to check if there is relation and payload
                    if let Some(QueryTagToken::Relation(relation)) = self.tags.get(index + 1)
                        && let Some(QueryTagToken::Payload(payload)) = self.tags.get(index + 2)
                    {
                        if kind.permissive_comparison() {
                            bind!(
                                inserter,
                                " AND (({#kind.columns()}) {#relation} ({payload})) IS NOT FALSE"
                            );
                        } else {
                            bind!(inserter, " AND ({#kind.columns()}) {#relation} ({payload})");
                        }
                    }
                    bind!(inserter, ")");

                    //     // TODO: also payload columns and payload have do be surrounded with "(...)"
                    //     delcat!(inserter; " EXISTS (SELECT 1 FROM ", kind.tablename(),
                    //     " t2 WHERE t2.fileid = t1.id AND t2.tagid = ", id, ")");
                    //     if payload.discriminant().permissive_comparison() {
                    //         delcat!(
                    //             " AND (",
                    //             // payload.columns(),
                    //             relation,
                    //             payload,
                    //             ") IS NOT FALSE)"
                    //         );
                    //     } else {
                    //         delcat!(" AND ", "payload.columns()", relation, payload, ")");
                    //     }
                    //     index += 2;
                    // } else {
                    //     // TODO: get type of tag --> should be included in id?
                    //     delcat!(inserter; " EXISTS (SELECT 1 FROM ", kind.tablename(),
                    //     " t2 WHERE t2.fileid = t1.id AND t2.tagid = ", id, ")");
                    // }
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

// impl<'a> BuildSQL<'a> for &'a QueryTagToken {
//     fn build_sql(self, inserter: &mut SqlStatement<'a>) {
//         match self {
//             QueryTagToken::StringTag(str) | QueryTagToken::StringPayload(str) => {
//                 inserter.push_char(' ');
//                 inserter.push_str(str);
//             }
//             QueryTagToken::Tag(id) => {
//                 inserter.push_str(" ?");
//                 inserter.push_param(id.into());
//             }
//             QueryTagToken::Relation(relation) => relation.build_sql(inserter),
//             QueryTagToken::Payload(payload) => payload.build_sql(inserter),
//             QueryTagToken::ImplicitAnd | QueryTagToken::ExplicitAnd => inserter.push_str(" AND"),
//             QueryTagToken::Or => inserter.push_str(" OR"),
//             QueryTagToken::Not => inserter.push_str(" NOT"),
//             QueryTagToken::LeftParenthesis => inserter.push_char('('),
//             QueryTagToken::RightParenthesis => inserter.push_char(')'),
//         }
//     }
// }

#[cfg(test)]
mod tests {

    use super::*;
    use crate::database::Database;
    use crate::test_file;

    #[test]
    fn test_sql() {
        let mut db = Database::dummy().unwrap();
        db.load_csv(test_file!("comprehensive_db.csv"))
            .expect("should work");

        // Let's find out what the sql should look like! (check payload etc.)
        // query: nonetag1
        // db.raw_sql("SELECT id, name, path FROM file t1 WHERE EXISTS (SELECT 1 FROM nonetag t2 WHERE t2.fileid = t1.id AND t2.tagid = 1)");
        // // query: integertag1
        // db.raw_sql("SELECT id, name, path FROM file t1 WHERE EXISTS (SELECT 1 FROM integertag t2 WHERE t2.fileid = t1.id AND t2.tagid = 7)");
        // // query: integertag1 = 42
        // db.raw_sql("SELECT id, name, path FROM file t1 WHERE EXISTS (SELECT 1 FROM integertag t2 WHERE t2.fileid = t1.id AND t2.tagid = 7 AND value = 42)");
        // TODO: permissive comparison
        // db.raw_sql("SELECT DISTINCT id AS fileid FROM file t1 WHERE EXISTS (SELECT 1 FROM integertag t2 WHERE t2.fileid = t1.id AND t2.tagid = 7 AND ((year, month, day) = (2024, null, null)) IS NOT FALSE)");
        // TODO: sort

        // db.raw_sql("SELECT id, name, path FROM file t1 WHERE EXISTS (SELECT 1 FROM integertag t2 WHERE t2.fileid = t1.id AND t2.tagid = 7 AND (value) >= (50))");
    }

    #[test]
    fn test_query_parsing() {
        let input = "stringtag1=urgent | (integertag1=42 & integertag2=100)";
        let query = Query::parse(input);
        let expected = [
            QueryTagToken::StringTag("stringtag1".to_owned()),
            QueryTagToken::Relation(Relation::Equal),
            QueryTagToken::StringPayload("urgent".to_owned()),
            QueryTagToken::Or,
            QueryTagToken::LeftParenthesis,
            QueryTagToken::StringTag("integertag1".to_owned()),
            QueryTagToken::Relation(Relation::Equal),
            QueryTagToken::StringPayload("42".to_owned()),
            QueryTagToken::ExplicitAnd,
            QueryTagToken::StringTag("integertag2".to_owned()),
            QueryTagToken::Relation(Relation::Equal),
            QueryTagToken::StringPayload("100".to_owned()),
            QueryTagToken::RightParenthesis,
        ];
        assert_eq!(query.tags, expected);
    }

    #[test]
    fn test_query_normalizing() {
        let input = "nonetag1 integertag1=42";
        let query = Query::parse(input).normalize();
        let expected = [
            QueryTagToken::StringTag("nonetag1".to_owned()),
            QueryTagToken::StringTag("integertag1".to_owned()),
            QueryTagToken::Relation(Relation::Equal),
            QueryTagToken::StringPayload("42".to_owned()),
            QueryTagToken::ImplicitAnd,
        ];
        assert_eq!(query.tags, expected);

        let input = "nonetag1 nonetag2 | nonetag7";
        let query = Query::parse(input).normalize();
        let expected = [
            QueryTagToken::StringTag("nonetag1".to_owned()),
            QueryTagToken::StringTag("nonetag2".to_owned()),
            QueryTagToken::StringTag("nonetag7".to_owned()),
            QueryTagToken::Or,
            QueryTagToken::ImplicitAnd,
        ];
        assert_eq!(query.tags, expected);

        let input = "stringtag1=urgent | (integertag1=42 & integertag2=100)";
        let query = Query::parse(input).normalize();
        let expected = [
            QueryTagToken::StringTag("stringtag1".to_owned()),
            QueryTagToken::Relation(Relation::Equal),
            QueryTagToken::StringPayload("urgent".to_owned()),
            QueryTagToken::StringTag("integertag1".to_owned()),
            QueryTagToken::Relation(Relation::Equal),
            QueryTagToken::StringPayload("42".to_owned()),
            QueryTagToken::StringTag("integertag2".to_owned()),
            QueryTagToken::Relation(Relation::Equal),
            QueryTagToken::StringPayload("100".to_owned()),
            QueryTagToken::ExplicitAnd,
            QueryTagToken::Or,
        ];
        assert_eq!(query.tags, expected);
    }

    #[test]
    fn test_query_sqlable() {
        let input = "nonetag1 integertag1=42";
        let query = Query::parse(input).normalize().sqlable();
        let expected = [
            QueryTagToken::LeftParenthesis,
            QueryTagToken::StringTag("nonetag1".to_owned()),
            QueryTagToken::ImplicitAnd,
            QueryTagToken::StringTag("integertag1".to_owned()),
            QueryTagToken::Relation(Relation::Equal),
            QueryTagToken::StringPayload("42".to_owned()),
            QueryTagToken::RightParenthesis,
        ];
        assert_eq!(query.tags, expected);

        let input = "nonetag1 nonetag2 | nonetag7";
        let query = Query::parse(input).normalize().sqlable();
        let expected = [
            QueryTagToken::LeftParenthesis,
            QueryTagToken::StringTag("nonetag1".to_owned()),
            QueryTagToken::ImplicitAnd,
            QueryTagToken::LeftParenthesis,
            QueryTagToken::StringTag("nonetag2".to_owned()),
            QueryTagToken::Or,
            QueryTagToken::StringTag("nonetag7".to_owned()),
            QueryTagToken::RightParenthesis,
            QueryTagToken::RightParenthesis,
        ];
        assert_eq!(query.tags, expected);
    }

    #[test]
    fn test_sql_query() {
        let mut db = Database::dummy().unwrap();
        db.load_csv(test_file!("comprehensive_db.csv"))
            .expect("should work");

        // read with csv reader
        let mut rdr = csv::ReaderBuilder::new()
            .flexible(true)
            .from_path(test_file!("queries.csv"))
            .expect("should work");
        for result in rdr.records() {
            let record = result.expect("test file should have no error");
            let mut iter = record.iter();
            let Some(query) = iter.next() else {
                continue;
            };
            if query.starts_with("#") {
                continue;
            }
            let mut expected = Vec::new();
            for filename in iter {
                if filename.starts_with("#") {
                    break;
                }
                expected.push(filename);
            }

            println!("Check query {}", query);

            // dbg: check for raw sql
            let parsed = Query::parse(query).resolve(&db).normalize().sqlable();
            let mut binder = SqlStatement::new();
            parsed.bind(&mut binder);
            println!("Raw SQL: {}", binder.sql());

            let files = db.query(query).expect("no error should occur");
            // dbg!(&files);
            // dbg!(&expected);
            let result = files.into_iter().map(|file| file.name);
            assert!(expected.into_iter().eq(result));
        }
    }
}
