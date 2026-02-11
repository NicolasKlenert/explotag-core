use crate::database::{
    parser::ascii::{Ascii, seeker::AsciiSeeker},
    statement::{BuildSQL, SqlStatement, delcat},
};

enum ComponentAnchor {
    Terminal,
    Internal,
    Any,
}

/**
 * Structure representing a query for a Tag (TagQuery but this name is already occupied for now)
 */
pub struct TagNameComponentList {
    raw: String,
    start: ComponentAnchor,
    end: ComponentAnchor,
    // use smallvec as we can assume not more than 3 or 4 hierarchies
    components: Vec<u8>,
}

impl TagNameComponentList {
    pub fn new(raw: String) -> Self {
        // parse raw and check for any/none
        let mut components = Vec::new();
        let mut reader = AsciiSeeker::new(&raw);
        let mut start = ComponentAnchor::Any;
        let mut end = ComponentAnchor::Any;
        // first component
        reader.advance_until(Ascii::Colon);
        if reader.eof() {
            return Self {
                raw,
                start,
                end,
                components,
            };
        }
        components.push(reader.head() as u8);
        start = match reader.str() {
            "none" => ComponentAnchor::Terminal,
            "any" => ComponentAnchor::Internal,
            _ => ComponentAnchor::Any,
        };
        // middle components
        loop {
            reader.discard();
            reader.advance_until(Ascii::Colon);
            if reader.eof() {
                break;
            }
            components.push(reader.head() as u8);
        }
        // last component
        end = match reader.str() {
            "none" => ComponentAnchor::Terminal,
            "any" => ComponentAnchor::Internal,
            _ => ComponentAnchor::Any,
        };
        Self {
            raw,
            start,
            end,
            components,
        }
    }

    pub fn get(&self, i: usize) -> Option<&str> {
        if i == 0 {
            let end = self
                .components
                .first()
                .copied()
                .map(|val| val as usize)
                .unwrap_or(self.raw.len());
            let slice = &self.raw[0..end];
            Some(slice)
        } else {
            let start = self.components.get(i - 1).copied()? as usize;
            let end = self
                .components
                .get(i)
                .copied()
                .map(|val| val as usize)
                .unwrap_or(self.raw.len());
            let slice = &self.raw[start..end];
            Some(slice)
        }
    }
}

impl<'a> BuildSQL<'a> for &'a TagNameComponentList {
    fn build_sql(self, inserter: &mut SqlStatement<'a>) {
        inserter.push_str("SELECT DISTINCT t.* FROM tag t");
        // joins
        for i in 0..self.components.len() + 1 {
            delcat!(inserter; " JOIN tagcomponents n", i, " ON n", i, ".tagid = t.id");
        }
        // name condition
        // TODO: an iterator would be better than range with get option
        delcat!(inserter; " WHERE n0.name = ", self.get(0).expect("error in build_sql"));
        for i in 1..self.components.len() + 1 {
            delcat!(inserter; " AND n", i, ".name = ", self.get(i).expect("error in build_sql"));
        }
        // position condition
        match self.start {
            ComponentAnchor::Terminal => inserter.push_str(" AND n0.position = 0"),
            ComponentAnchor::Internal => inserter.push_str(" AND n0.position != 0"),
            ComponentAnchor::Any => { /*noop*/ }
        }
        for i in 1..self.components.len() + 1 {
            delcat!(inserter; " AND n", i, ".position = n", i-1, ".position + 1");
        }
        match self.end {
            ComponentAnchor::Terminal => {
                delcat!(inserter; " AND n", self.components.len(), ".position = t.components - 1")
            }
            ComponentAnchor::Internal => {
                delcat!(inserter; " AND n", self.components.len(), ".position != t.components - 1")
            }
            ComponentAnchor::Any => { /* noop */ }
        }
    }
}

// SELECT DISTINCT e.*
// FROM entities e
// JOIN entity_names n1 ON n1.entity_id = e.id
// JOIN entity_names n2 ON n2.entity_id = e.id
// JOIN entity_names n3 ON n3.entity_id = e.id
// WHERE n1.name = 'x'
//   AND n2.name = 'y'
//   AND n3.name = 'z'
//   AND n2.position = n1.position + 1
//   AND n3.position = n2.position + 1;
