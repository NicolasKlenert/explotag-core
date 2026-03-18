use std::{fmt::Write, num::NonZero};

use rusqlite::{
    Connection, Rows, Statement, ToSql,
    types::{ToSqlOutput, Value},
};

pub mod join;
pub mod stack;

impl<'a> Binder for SqlStatement<'a> {
    fn write_str(&mut self, s: &str) {
        self.push_str(s);
    }

    fn placeholder(&mut self, cnt: usize) {
        // check if last call was a bind
        if self.sql.ends_with("?") {
            self.write_str(", ");
        }
        self.write_str("?");
        for _ in 1..cnt {
            self.write_str(", ?");
        }
    }
}

#[deprecated]
pub trait BuildSQL<'a> {
    fn build_sql(self, inserter: &mut SqlStatement<'a>);
}

impl<'a> Bind<SqlStatement<'a>> for String {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        binder.bind_scalar(ToSqlOutput::Owned(Value::Text(self)));
    }
}

impl<'a> Bind<SqlStatement<'a>> for &'a String {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        self.as_str().bind(binder);
    }
}

impl<'a> Bind<SqlStatement<'a>> for &'a str {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        binder.bind_scalar(ToSqlOutput::Borrowed(rusqlite::types::ValueRef::Text(
            self.as_bytes(),
        )));
    }
}

impl<'a> BuildSQL<'a> for String {
    fn build_sql(self, inserter: &mut SqlStatement<'a>) {
        inserter.push_str(&self);
    }
}

impl<'a> BuildSQL<'a> for &str {
    fn build_sql(self, inserter: &mut SqlStatement<'a>) {
        inserter.push_str(self);
    }
}

impl<'a> BuildSQL<'a> for char {
    fn build_sql(self, inserter: &mut SqlStatement<'a>) {
        inserter.push_char(self);
    }
}

impl<'a> BuildSQL<'a> for ToSqlOutput<'a> {
    fn build_sql(self, inserter: &mut SqlStatement<'a>) {
        inserter.push_char('?');
        inserter.push_param(self);
    }
}

// impl<'a, T> Bind<SqlStatement<'a>> for &'a T
// where
//     T: ToSql,
// {
//     fn bind(self, binder: &mut SqlStatement<'a>)
//     where
//         Self: Sized,
//     {
//         binder.push_param(self.to_sql().expect("Error when building SQL"));
//  Motte schmusen. Schwori schmusen;
//     }
// }

impl<'a, T> BuildSQL<'a> for &'a T
where
    T: ToSql,
{
    fn build_sql(self, inserter: &mut SqlStatement<'a>) {
        inserter.push_char('?');
        inserter.push_param(self.to_sql().expect("Error when building SQL"));
    }
}

// TODO: declarative macro for that -> changes: type to implement, type to convert

impl<'a> Bind<SqlStatement<'a>> for usize {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        binder.bind_scalar(ToSqlOutput::Owned(Value::Integer(self as i64)));
    }
}

impl<'a> Bind<SqlStatement<'a>> for &'a usize {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        binder.bind_scalar(ToSqlOutput::Owned(Value::Integer(*self as i64)));
    }
}

impl<'a> Bind<SqlStatement<'a>> for u64 {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        binder.bind_scalar(ToSqlOutput::Owned(Value::Integer(self as i64)));
    }
}

impl<'a> Bind<SqlStatement<'a>> for &'a u64 {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        binder.bind_scalar(ToSqlOutput::Owned(Value::Integer(*self as i64)));
    }
}

impl<'a> Bind<SqlStatement<'a>> for i64 {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        binder.bind_scalar(ToSqlOutput::Owned(Value::Integer(self)));
    }
}

impl<'a> Bind<SqlStatement<'a>> for &'a i64 {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        binder.bind_scalar(ToSqlOutput::Owned(Value::Integer(*self)));
    }
}

impl<'a> Bind<SqlStatement<'a>> for i32 {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        binder.bind_scalar(ToSqlOutput::Owned(Value::Integer(self as i64)));
    }
}

impl<'a> Bind<SqlStatement<'a>> for &'a i32 {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        binder.bind_scalar(ToSqlOutput::Owned(Value::Integer(*self as i64)));
    }
}

impl<'a> Bind<SqlStatement<'a>> for f64 {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        binder.bind_scalar(ToSqlOutput::Owned(Value::Real(self)));
    }
}

impl<'a> Bind<SqlStatement<'a>> for &'a f64 {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        binder.bind_scalar(ToSqlOutput::Owned(Value::Real(*self)));
    }
}

impl<'a> Bind<SqlStatement<'a>> for u16 {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        binder.bind_scalar(ToSqlOutput::Owned(Value::Integer(self as i64)));
    }
}

impl<'a> Bind<SqlStatement<'a>> for &'a u16 {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        binder.bind_scalar(ToSqlOutput::Owned(Value::Integer(*self as i64)));
    }
}

impl<'a> Bind<SqlStatement<'a>> for NonZero<u8> {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        binder.bind_scalar(ToSqlOutput::Owned(Value::Integer(self.get() as i64)));
    }
}

impl<'a> Bind<SqlStatement<'a>> for &'a NonZero<u8> {
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        binder.bind_scalar(ToSqlOutput::Owned(Value::Integer(self.get() as i64)));
    }
}

impl<'a, T> Bind<SqlStatement<'a>> for Option<T>
where
    T: Bind<SqlStatement<'a>>,
{
    fn bind(self, binder: &mut SqlStatement<'a>)
    where
        Self: Sized,
    {
        match self {
            Some(val) => val.bind(binder),
            None => binder.bind_scalar(ToSqlOutput::Owned(Value::Null)),
        };
    }
}

// impl<'a, T> Bind<SqlStatement<'a>> for &'a Option<T>
// where
//     &'a T: Bind<SqlStatement<'a>>,
// {
//     fn bind(self, binder: &mut SqlStatement<'a>)
//     where
//         Self: Sized,
//     {
//         match self {
//             Some(val) => val.bind(binder),
//             None => binder.push_param(ToSqlOutput::Owned(Value::Null)),
//         };
//     }
// }

impl<'a> BuildSQL<'a> for usize {
    fn build_sql(self, inserter: &mut SqlStatement<'a>) {
        inserter.push_char('?');
        inserter.push_param(ToSqlOutput::Owned(Value::Integer(self as i64)));
    }
}

// use join::JoinExt;
// impl<'a, A> BuildSQL<'a> for SmallVec<A>
// where
//     A: smallvec::Array,
//     A::Item: BuildSQL<'a>,
// {
//     fn build_sql(self, inserter: &mut SqlStatement<'a>) {
//         self.join(", ").build_sql(inserter);
//     }
// }

/**
 * Push all string to the first element.
 */
macro_rules! delcat {
    ($input:expr; $($element:expr),*) => {{
        $(
            BuildSQL::build_sql($element, $input);
        )*
    }};
    ($($element:expr),*) => {{
        let mut stmt = SqlStatement::new();
        $(
            BuildSQL::build_sql($element, &mut stmt);
        )*
        stmt
    }};
}

pub(crate) use delcat;

use crate::bind::{Bind, Binder};
use crate::database::traits::{DBEncode, DBQueryBuilder};

/**
 * Object to create a statement with params. Rusqlite allows only to insert parameters after creating the sql string.
 * However less bugs are created when parameters and sql string are not separated.
 * This SqlStatement does not separate these two instances.
 *
 * PERF: We might want to increase performance by caching the sql and such only acting on the parameters. A smart hook might be useful.
 */
#[derive(Debug, Default)]
pub struct SqlStatement<'a> {
    sql: String,
    params: Vec<ToSqlOutput<'a>>,
}

impl<'a> DBQueryBuilder<'a> for SqlStatement<'a> {
    type Buffer = Vec<ToSqlOutput<'a>>;

    fn new() -> Self {
        Self::default()
    }

    fn push_str(&mut self, text: &'a str) {
        self.sql.push_str(text);
    }

    fn push_string(&mut self, text: String) {
        self.sql.push_str(&text);
    }

    fn push_char(&mut self, c: char) {
        self.sql.push(c);
    }

    fn push_value<T>(&mut self, value: T)
    where
        T: 'a + DBEncode<'a, Self::Buffer>,
    {
        self.push_char('?');
        value.encode(&mut self.params);
    }

    fn clear(&mut self) {
        self.sql.clear();
        self.params.clear();
    }
}

impl<'a> SqlStatement<'a> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn bind_scalar(&mut self, value: ToSqlOutput<'a>) {
        // check if last call was a bind
        if self.sql.ends_with("?") {
            self.write_str(", ");
        }
        // insert placeholder
        self.write_str("?");
        // add value
        self.params.push(value);
    }

    pub fn push_param(&mut self, param: ToSqlOutput<'a>) {
        self.params.push(param);
    }
    pub fn push_str(&mut self, sql: &str) {
        self.sql.push_str(sql);
    }
    pub fn push_char(&mut self, ch: char) {
        self.sql.push(ch);
    }
    pub fn clear(&mut self) {
        self.sql.clear();
        self.params.clear();
    }

    pub fn push<const N: usize>(&mut self, sql: &str, params: [ToSqlOutput<'a>; N]) {
        self.sql.push_str(sql);
        for param in params {
            self.params.push(param);
        }
    }

    pub fn sql(&self) -> &str {
        &self.sql
    }

    pub fn params(&self) -> &Vec<ToSqlOutput<'_>> {
        &self.params
    }

    pub fn execute(self, conn: &Connection) -> Result<usize, rusqlite::Error> {
        let mut stmt = conn.prepare(&self.sql)?;
        let mut cnt = 1;
        for param in self.params {
            stmt.raw_bind_parameter(cnt, param)?;
            cnt += 1;
        }
        stmt.raw_execute()
    }

    /**
     * Prepare the statement buffered.
     *
     * As Statement has a reference to Connection and Rows has a reference to Statement, we are not yet able to put the stmt() and rows() method together.
     * It might be possible to combine both into one object (statement and rows), but this is probably unsafe territory.
     * Another Idea would be to never return the statement, but to keep it inside this object.
     */
    pub fn stmt<'b>(&self, conn: &'b Connection) -> Result<Statement<'b>, rusqlite::Error> {
        conn.prepare(&self.sql)
    }

    /**
     * Bind buffered parameters to statement. The statement should be the one generated by smtm(). No other changes should be done afterwards.
     */
    pub fn rows<'b>(self, stmt: &'b mut Statement) -> Result<Rows<'b>, rusqlite::Error> {
        // Check parameter count
        if self.params.len() != stmt.parameter_count() {
            return Err(rusqlite::Error::InvalidParameterCount(
                self.params.len(),
                stmt.parameter_count(),
            ));
        }
        let mut cnt = 1;
        for param in self.params {
            stmt.raw_bind_parameter(cnt, param)?;
            cnt += 1;
        }
        let rows = stmt.raw_query();
        Ok(rows)
    }

    /**
     * Bind buffered parameters to statement. The statement should be the one generated by smtm(). No other changes should be done afterwards.
     */
    pub fn exists(self, stmt: &mut Statement) -> Result<bool, rusqlite::Error> {
        // Check parameter count
        if self.params.len() != stmt.parameter_count() {
            return Err(rusqlite::Error::InvalidParameterCount(
                self.params.len(),
                stmt.parameter_count(),
            ));
        }
        let mut cnt = 1;
        for param in self.params {
            stmt.raw_bind_parameter(cnt, param)?;
            cnt += 1;
        }
        let mut rows = stmt.raw_query();
        Ok(rows.next()?.is_some())
    }
}

impl std::cmp::PartialEq<&str> for SqlStatement<'_> {
    fn eq(&self, other: &&str) -> bool {
        if !self.params.is_empty() {
            false
        } else {
            self.sql == *other
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use explotag_macros::bind;

    #[test]
    fn bind() {
        let mut text = SqlStatement::new();
        let variable = "world".to_owned();
        let expression = &42;

        bind!(&mut text, "Hello {variable} and {expression}");

        // The macro should expand to:
        // DBQueryBuilder::push_str("Hello ", &mut text);
        // DBQueryBuilder::push_value(variable, &mut text);
        // DBQueryBuilder::push_str(" and ", &mut text);
        // DBQueryBuilder::push_value(expression, &mut text);

        // Check that the SQL string is correct
        assert_eq!(text.sql(), "Hello ? and ?");

        // Check that we have the right number of parameters
        assert_eq!(text.params().len(), 2);
    }
}
