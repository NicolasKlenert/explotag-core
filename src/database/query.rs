use super::tag::TagId;

pub struct Query {
    query: Vec<QueryToken>
    // Connections of tags (tagid/tagname and payload) with AND/OR/NOT connections.
    // This should be done by binary operation order, so no brackets are necessary.
    // We assume reverse polish notation (by using the shunting yard algorithm)
}

pub enum QueryToken {
    Tag(TagId),
    AND,
    OR,
    NOT
}