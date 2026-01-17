use rusqlite::ToSql;
use smallvec::SmallVec;

use crate::database::{
    statement::delcat,
    tag::{Payload, PayloadType, TagId},
    BuildSQL,
};

use super::{relation::Relation, SqlStatement};
use crate::database::statement::stack::StackExt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryConditionToken {
    Payload(Payload),
    Relation(Relation),
    And,
    Or,
    Not,
    LeftParenthesis,
    RightParenthesis,
}

impl<'a> BuildSQL<'a> for &QueryConditionToken {
    fn build_sql(self, inserter: &mut SqlStatement<'a>) {
        todo!()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringTagConditionQuery {
    pub(crate) tag: String,
    pub(crate) relation: Relation,
    pub(crate) payload: String,
}

impl StringTagConditionQuery {
    pub fn new(tag: String, relation: Relation, payload: String) -> Self {
        Self {
            tag,
            relation,
            payload,
        }
    }
}

// TODO: we only want one condition, not multiple (!)
// TODO: condition is relation operator and string payload
// TODO: TagType decides how the relation + string are rendered into sql!
// TODO: As relation and string payload may not behave independent from each other!
// TODO: still the question would be how to reduce the complexity....
// TODO: Idea: each relation could have its own designated payload? Or allowed types?
// TODO: Or: each tag type has some relation and mapping of parsing functions from the relations
// TODO: Then the created object with the relation gets translated to sql....
// TODO: Notice: Most operations only work on the same type. Well...all of them.
// TODO: So we sould parse the payload given the type! Then each type can have the relation operations!
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagConditionQuery {
    //TODO: instead of tagId, we should only have tagname! -> generic with either TagName or TagId
    pub(crate) tag: TagId,
    pub(crate) relation: Relation,
    pub(crate) payload: Payload,
    // pub(crate) payload_type: PayloadType,
    // pub(crate) conditions: SmallVec<[QueryConditionToken; 3]>,
}

impl TagConditionQuery {
    pub fn new(id: TagId, relation: Relation, payload: Payload) -> Self {
        TagConditionQuery {
            tag: id,
            relation,
            payload,
        }
    }
}

impl<'a> BuildSQL<'a> for &'a TagConditionQuery {
    fn build_sql(self, inserter: &mut SqlStatement<'a>) {
        delcat!(inserter; " EXISTS (SELECT 1 FROM ", self.payload.tablename(),
            " t2 WHERE t2.fileid = t1.id AND t2.tagid = ", self.tag.to_sql().expect("SQL Conversion failed"));
        if self.payload.is_empty() {
            inserter.push_char(')');
        } else {
            delcat!(inserter; " AND ", self.payload.columns(), &self.relation, &self.payload, ")");
        }
    }
}
