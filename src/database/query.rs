use crate::bind::Bind;
use crate::bind::Binder;
use crate::database::parser::Span;
use crate::database::tag::PayloadType;
use crate::database::tag::manager::TagManager;

use super::statement::SqlStatement;
use super::{
    ids::TagId,
    parser::{ParseError, query::QueryParser},
    tag::Payload,
};
use explotag_macros::bind;
use relation::Relation;

pub mod condition;
pub mod relation;
pub mod tag;

#[derive(Debug, PartialEq, Default)]
pub enum SortTag {
    #[default]
    None,
    Raw(String),
    Tag((TagId, PayloadType)),
}

#[derive(Debug, PartialEq, Default)]
pub struct SortOption {
    tag: SortTag,
    ascending: bool,
}

impl SortOption {
    pub fn sort(&mut self, tag: String) {
        self.tag = SortTag::Raw(tag);
    }

    pub fn resolve<T: TagManager>(&mut self, tm: &T) -> Result<(), ()> {
        let SortTag::Raw(tag) = &self.tag else {
            return Ok(());
        };
        let Ok(val) = tm.get(tag) else {
            return Err(());
        };
        self.tag = SortTag::Tag(val);
        Ok(())
    }

    pub fn tag(&self) -> Option<(TagId, PayloadType)> {
        match self.tag {
            SortTag::None => None,
            SortTag::Raw(_) => None,
            SortTag::Tag(val) => Some(val),
        }
    }
}

#[derive(Debug, PartialEq, Default)]
pub enum FolderInclusion {
    #[default]
    None,
    Exact,
    Inclusion,
}

#[derive(Debug, PartialEq, Default)]
pub struct FolderOption {
    folder: String,
    inclusion: FolderInclusion,
}

impl FolderOption {
    pub fn is_empty(&self) -> bool {
        self.inclusion == FolderInclusion::None
    }

    pub fn exact(path: &str) -> Self {
        FolderOption {
            folder: path.into(),
            inclusion: FolderInclusion::Exact,
        }
    }

    pub fn child(path: &str) -> Self {
        let mut path: String = path.into();
        path.push('%');
        FolderOption {
            folder: path,
            inclusion: FolderInclusion::Inclusion,
        }
    }
}

/**
 * Query Pipeline:
 * 1) Parsing
 * 2) Getting [Lists of] IDs (and Payload Types) from TagName
 * 3) For each TagId, we try to parse payload given the payload type
 * 4) If successfull, we use the payload columns in the buildSQL to check for the specified payload in the database
 * 5) Non successfull payload parsing is ignored (as long as another valid tagid was found). [basically different payload types are just different payloads]
 * 6) Sort Tag MUST be unique!
 */
#[derive(Debug, PartialEq, Default)]
pub struct Query {
    tags: Vec<QueryTagToken>,
    sort: SortOption,
    folder: FolderOption,
    // TODO: have a folder mode -> only get files which have the correct folder-id (folder-ids represent the tree hierarchy we know and hate)
    // TODO: each file has a unique folder-id OR null (do we have null?)
    // TODO: when a file is given, we check its path --> we create folder-ids if necessary...
    // TODO: such the "path" string in file should(?) only contain the filename with extension --> we might want to seperate them too.
    errors: Vec<ParseError>,
}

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

    pub fn has_condition(&self) -> bool {
        !self.tags.is_empty() || !self.folder.is_empty()
    }

    pub fn sort(mut self, tag: &str) -> Self {
        self.sort.sort(tag.to_owned());
        self
    }

    pub fn sort_ascending(mut self, tag: &str) -> Self {
        self.sort.sort(tag.to_owned());
        self.sort.ascending = true;
        self
    }

    pub fn folder(mut self, path: &str) -> Self {
        self.folder = FolderOption::child(path);
        self
    }

    pub fn exact_folder(mut self, path: &str) -> Self {
        self.folder = FolderOption::exact(path);
        self
    }

    pub fn with_tokens<T>(iter: T) -> Self
    where
        T: IntoIterator<Item = QueryTagToken>,
    {
        Self {
            tags: iter.into_iter().collect(),
            sort: Default::default(),
            folder: Default::default(),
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

    pub fn errors(&self) -> &[ParseError] {
        &self.errors
    }

    pub fn tags(&self) -> &[QueryTagToken] {
        &self.tags
    }

    pub fn raw_sql(&self) -> String {
        let mut q = SqlStatement::new();
        self.bind(&mut q);
        format!("{:?}", q)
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

        // sort option
        self.sort
            .resolve(tm)
            .expect("errors should be saves (as ParseError?)");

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
            folder: self.folder,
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
            folder: self.folder,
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
        // SELECT
        if let Some((id, kind)) = self.sort.tag() {
            // (SELECT tsort.payload FROM filetag tsort WHERE tsort.fileid = t1.id AND tsort.tagid = ? LIMIT 1) AS sorting_payload
            bind!(
                binder,
                "SELECT id, name, path, {#kind.columns()} FROM file t1 LEFT JOIN {#kind.tablename()} tsort ON t1.id = tsort.fileid AND tsort.tagid = {id}"
            );
        } else {
            bind!(binder, "SELECT id, name, path FROM file t1");
        }

        // WHERE
        if self.has_condition() {
            bind!(binder, " WHERE");
        }

        if !self.folder.is_empty() {
            bind!(
                binder,
                " EXISTS (SELECT 1 FROM filepath tf WHERE tf.fileid = t1.id AND"
            );
            match self.folder.inclusion {
                FolderInclusion::None => unreachable!(),
                FolderInclusion::Exact => {
                    bind!(binder, " parent = {self.folder.folder.as_str()})")
                }
                FolderInclusion::Inclusion => {
                    bind!(binder, " parent LIKE {self.folder.folder.as_str()})")
                }
            };
        }

        if !self.folder.is_empty() && !self.tags.is_empty() {
            bind!(binder, " AND");
        }

        // tag condition
        if !self.tags.is_empty() {
            bind!(binder, " (");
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
        if !self.tags.is_empty() {
            bind!(binder, " )");
        }

        // SORT
        if let Some((_, kind)) = self.sort.tag() {
            bind!(binder, " ORDER BY");
            let sd = if self.sort.ascending { "ASC" } else { "DESC" };
            let mut first = true;
            for info in kind.infos() {
                if first {
                    first = false;
                    bind!(binder, " {#info.name} {#sd} NULLS LAST");
                } else {
                    bind!(binder, ", {#info.name} {#sd} NULLS LAST");
                }
            }
        }
        bind!(binder, ";");
    }
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::database::DatabaseConnection;
    use crate::test_file;

    #[test]
    fn test_sql() {
        let mut db = DatabaseConnection::dummy().unwrap();
        let mut db = db.interface();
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
    fn test_query_implicit_and() {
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

        let query = query.sqlable();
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
    }

    #[test]
    fn test_query_combinations() {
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

        let query = query.sqlable();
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
    fn test_query_parenthesis() {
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

        let query = query.normalize();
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
    fn test_query_empty() {
        let mut db = DatabaseConnection::dummy().unwrap();
        let mut db = db.interface();
        db.load_csv(test_file!("comprehensive_db.csv"))
            .expect("should work");

        // emnpty
        let query = Query::parse("").resolve(&db).normalize().sqlable();
        let files: Vec<String> = db
            .query_raw(&query)
            .into_iter()
            .map(|item| item.name)
            .collect();
        let expected = [
            "file1", "file2", "file3", "file4", "file5", "file6", "file7", "file8",
        ];
        assert_eq!(files, expected);
    }

    #[test]
    fn test_query_sort() {
        let mut db = DatabaseConnection::dummy().unwrap();
        let mut db = db.interface();
        db.load_csv(test_file!("comprehensive_db.csv"))
            .expect("should work");

        // sort
        let query = Query::parse("datetag1")
            .sort("integertag1")
            .resolve(&db)
            .normalize()
            .sqlable();

        let files: Vec<String> = db
            .query_raw(&query)
            .into_iter()
            .map(|item| item.name)
            .collect();
        let expected = ["file4", "file3", "file1", "file2", "file5"];
        assert_eq!(files, expected);

        // only sort, without query (missing payload -> last)
        let query = Query::parse("")
            .sort("integertag1")
            .resolve(&db)
            .normalize()
            .sqlable();

        let files: Vec<String> = db
            .query_raw(&query)
            .into_iter()
            .map(|item| item.name)
            .collect();
        let expected = [
            "file4", "file3", "file1", "file2", "file5", "file6", "file7", "file8",
        ];
        assert_eq!(files, expected);

        // sort date
        let query = Query::parse("datetag1")
            .sort("datetag1")
            .resolve(&db)
            .normalize()
            .sqlable();

        let files: Vec<String> = db
            .query_raw(&query)
            .into_iter()
            .map(|item| item.name)
            .collect();
        let expected = ["file4", "file2", "file1", "file3", "file5"];
        assert_eq!(files, expected);

        // sort date ascending
        let query = Query::parse("datetag1")
            .sort_ascending("datetag1")
            .resolve(&db)
            .normalize()
            .sqlable();

        let files: Vec<String> = db
            .query_raw(&query)
            .into_iter()
            .map(|item| item.name)
            .collect();
        let expected = ["file5", "file3", "file1", "file2", "file4"];
        assert_eq!(files, expected);
    }

    #[test]
    fn test_query_folder() {
        let mut db = DatabaseConnection::dummy().unwrap();
        let mut db = db.interface();
        db.load_csv(test_file!("comprehensive_db.csv"))
            .expect("should work");

        // folder exact
        let query = Query::parse("")
            .exact_folder("path")
            .resolve(&db)
            .normalize()
            .sqlable();

        let files: Vec<String> = db
            .query_raw(&query)
            .into_iter()
            .map(|item| item.name)
            .collect();
        let expected = ["file4"];
        assert_eq!(files, expected);

        // folder child
        let query = Query::parse("")
            .folder("path")
            .resolve(&db)
            .normalize()
            .sqlable();

        let files: Vec<String> = db
            .query_raw(&query)
            .into_iter()
            .map(|item| item.name)
            .collect();
        let expected = ["file1", "file2", "file3", "file4", "file5"];
        assert_eq!(files, expected);
    }

    #[test]
    fn test_sql_query() {
        let mut db = DatabaseConnection::dummy().unwrap();
        let mut db = db.interface();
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

            // dbg: check for raw sql
            // println!("Check query {}", query);
            // let parsed = Query::parse(query).resolve(&db).normalize().sqlable();
            // let mut binder = SqlStatement::new();
            // parsed.bind(&mut binder);
            // println!("Raw SQL: {}", binder.sql());

            let files = db.query(query).expect("no error should occur");
            // dbg!(&files);
            // dbg!(&expected);
            let result = files.into_iter().map(|file| file.name);
            assert!(expected.into_iter().eq(result), "error in query {}", query);
        }
    }
}
