use std::error::Error;
use std::fmt::Display;
use std::fs::File;
use std::io::{Read, Write};
use std::num::NonZero;
use std::path::Path;
use std::str::{FromStr, from_utf8};

use regex::{CaptureNames, Captures, Regex};
use serde::ser::SerializeStruct;

use crate::constants::{MAX_BYTES_TEMPLATE, MAX_FALLBACKS_PER_INSERTION, MAX_INSERTIONS_PER_RULE};
use crate::database::parser::Span;
use crate::database::tag::{Payload, PayloadType};

use crate::database::parser::ascii::Ascii;
use crate::database::parser::ascii::seeker::AsciiSeeker;

#[derive(Debug, thiserror::Error)]
pub enum DataCaptureRuleError {
    #[error("unknown error occured")]
    Unknown,
    #[error("syntax error in regex")]
    SyntaxError,
    #[error("regex too complicated")]
    TooSlow,
    #[error("payload type does not exist")]
    InvalidPayloadType,
    #[error("payload could not be parsed")]
    InvalidPayload,
    #[error("max length of string exceeded")]
    MaxLengthExceeded,
    #[error("max number of insertions reached")]
    MaxInsertionsExceeded,
    #[error("Capture group did not capture")]
    CaptureNotFound,
    #[error("Insertion argument can not be parsed to int")]
    CaptureParseError,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum InsertionArgKind {
    Empty,
    Constant,
    Index,
    Named,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
struct InsertionArg {
    start: u8,
    end: u8,
}

impl InsertionArg {
    pub fn parse(s: &str, span: Span) -> InsertionArg {
        let (start, end) = if let Some(inner) = s[span.start()..span.end()].strip_prefix('@') {
            // try to parse number
            match inner.parse::<u8>() {
                Ok(n) => (n, 0),
                Err(_) => (span.start() as u8, span.end() as u8),
            }
        } else {
            (span.start() as u8, span.end() as u8)
        };
        Self { start, end }
    }

    pub fn kind(&self, bytes: &[u8]) -> InsertionArgKind {
        if self.start == 0 {
            InsertionArgKind::Empty
        } else if self.end == 0 {
            InsertionArgKind::Index
        } else if Ascii::CommercialAt.to_u8() == bytes[self.start as usize] {
            InsertionArgKind::Named
        } else {
            InsertionArgKind::Constant
        }
    }

    pub fn index(&self) -> usize {
        self.start as usize
    }

    pub fn name<'b>(&self, bytes: &'b [u8]) -> &'b str {
        from_utf8(&bytes[self.start as usize + 1..self.end as usize]).unwrap()
    }

    pub fn constant<'b>(&self, bytes: &'b [u8]) -> &'b str {
        from_utf8(&bytes[self.start as usize..self.end as usize]).unwrap()
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
struct InsertionLocation {
    pub start: u8,
    pub end: u8,
    pub args: [InsertionArg; MAX_FALLBACKS_PER_INSERTION + 1],
}

impl Default for InsertionLocation {
    fn default() -> Self {
        Self::new()
    }
}

// PERF: InsertionLocation parses the same string again.
// PERF: A better option would be to parse at the start of LeftCurlyBracket and return the position of the RightCurlyBracket
impl InsertionLocation {
    pub fn new() -> Self {
        Self {
            start: 0,
            end: 0,
            args: [Default::default(); MAX_FALLBACKS_PER_INSERTION + 1],
        }
    }

    /**
     * Parses the span for arguments. The span also gives the start and end locations.
     */
    pub fn parse(s: &str, span: Span) -> Result<InsertionLocation, DataCaptureRuleError> {
        let mut counter = 0;
        let mut args = [Default::default(); MAX_FALLBACKS_PER_INSERTION + 1];

        let mut seeker = AsciiSeeker::start_from(s, span.start());
        while seeker
            .current()
            .is_some_and(|a| a != Ascii::RightCurlyBracket)
        {
            seeker.discard();
            seeker.advance_until_either(Ascii::VerticalLine, Ascii::RightCurlyBracket);
            args[counter] = InsertionArg::parse(s, seeker.collect());
            counter += 1;
        }

        Ok(Self {
            start: span.start() as u8,
            end: span.end() as u8,
            args,
        })
    }

    pub fn empty(&self) -> bool {
        self.start == self.end
    }

    /**
     * Tries all fallbacks. If no fallback worked, None is returned.
     *
     * SAFETY: The given bytes must be the same utf8 string which were used for creating the argument.
     */
    pub fn evaluate<'b>(&self, bytes: &'b [u8], captures: &'b Captures<'_>) -> Option<&'b str> {
        for arg in self.args {
            match arg.kind(bytes) {
                InsertionArgKind::Empty => return None,
                InsertionArgKind::Constant => {
                    return Some(arg.constant(bytes));
                }
                InsertionArgKind::Index => {
                    if let Some(val) = captures.get(arg.index()) {
                        return Some(val.as_str());
                    }
                }
                InsertionArgKind::Named => {
                    if let Some(val) = captures.name(arg.name(bytes)) {
                        return Some(val.as_str());
                    }
                }
            }
        }
        None
    }
}

/**
 * InsertionTemplates are created by some string with {name} or {@n} as places for insertion, where n is a number regarding the argument to be inserted.
 */
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct InsertionTemplate {
    // We keep the whole template and parse where the insertions are
    template: [u8; MAX_BYTES_TEMPLATE],
    size: u8,
    // The insertions locations
    insertions: [InsertionLocation; MAX_INSERTIONS_PER_RULE],
}

impl Default for InsertionTemplate {
    fn default() -> Self {
        Self {
            template: [0; MAX_BYTES_TEMPLATE],
            size: 0,
            insertions: [Default::default(); MAX_INSERTIONS_PER_RULE],
        }
    }
}

impl Display for InsertionTemplate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // As InsertionTemplates are only created via utf8, this is always valid
        f.write_str(from_utf8(&self.template[..self.size as usize]).unwrap())
    }
}

impl InsertionTemplate {
    pub fn new(template: &str) -> Result<Self, DataCaptureRuleError> {
        let mut t = InsertionTemplate::default();
        t.parse(template)?;
        Ok(t)
    }

    pub fn empty(&self) -> bool {
        self.size == 0
    }

    pub fn parse(&mut self, template: &str) -> Result<(), DataCaptureRuleError> {
        if template.len() > MAX_BYTES_TEMPLATE {
            return Err(DataCaptureRuleError::MaxLengthExceeded);
        }
        self.size = template.len() as u8;
        self.template[0..template.len()].copy_from_slice(template.as_bytes());
        // parse and find locations {name} or {@1}
        let mut seeker = AsciiSeeker::new(template);
        seeker.advance_until(Ascii::LeftCurlyBracket);
        let mut counter = 0;
        while !seeker.eof() {
            seeker.discard_tail();
            let range = seeker.collect_to(Ascii::RightCurlyBracket);
            self.insertions[counter] = InsertionLocation::parse(template, range)?;
            seeker.advance_until(Ascii::LeftCurlyBracket);
            counter += 1;
        }
        Ok(())
    }

    pub fn as_str(&self) -> &str {
        // As InsertionTemplates are only created via utf8, this is always valid
        from_utf8(&self.template[..self.size as usize]).unwrap()
    }

    /**
     * Interpolate template and create a string (we could use a byte array)
     */
    pub fn interpolate(&self, captures: &Captures<'_>) -> Result<String, DataCaptureRuleError> {
        let mut res = String::with_capacity(MAX_BYTES_TEMPLATE);
        let mut head = 0;
        for insertion in self.insertions {
            if insertion.empty() {
                break;
            }
            // add string before insertion
            res.push_str(
                from_utf8(&self.template[head as usize..insertion.start as usize])
                    .expect("invalid utf8"),
            );
            // add interpolation
            res.push_str(
                insertion
                    .evaluate(&self.template, captures)
                    .ok_or(DataCaptureRuleError::CaptureNotFound)?,
            );
            head = insertion.end;
            if insertion.end >= self.size {
                break;
            }
        }
        // add last string
        res.push_str(
            from_utf8(&self.template[head as usize..self.size as usize]).expect("invalid utf8"),
        );
        Ok(res)
    }

    pub fn number_of_insertions(&self) -> usize {
        let mut counter = 0;
        while counter < self.insertions.len() && !self.insertions[counter].empty() {
            counter += 1;
        }
        counter
    }
}

impl FromStr for InsertionTemplate {
    type Err = DataCaptureRuleError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        InsertionTemplate::new(s)
    }
}

#[derive(Debug, Clone)]
pub struct DataCaptureRule {
    regex: Regex,
    tagname: InsertionTemplate,
    payload: InsertionTemplate,
    payload_type: PayloadType,
}

impl PartialEq for DataCaptureRule {
    fn eq(&self, other: &Self) -> bool {
        self.regex.as_str() == other.regex.as_str()
            && self.tagname == other.tagname
            && self.payload == other.payload
            && self.payload_type == other.payload_type
    }
}

impl Eq for DataCaptureRule {}

impl serde::Serialize for DataCaptureRule {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut state = serializer.serialize_struct("DataCaptureRule", 4)?;
        state.serialize_field("regex", self.regex.as_str())?;
        state.serialize_field("tagname", self.tagname.as_str())?;
        state.serialize_field("payload", self.payload.as_str())?;
        state.serialize_field("type", self.payload_type.as_str())?;
        state.end()
    }
}

impl<'de> serde::Deserialize<'de> for DataCaptureRule {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        use serde::de::{Error, Visitor};

        #[derive(serde::Deserialize)]
        #[serde(field_identifier, rename_all = "lowercase")]
        enum Field {
            Regex,
            Tagname,
            Payload,
            Type,
        }

        struct RuleVisitor;

        impl<'de> Visitor<'de> for RuleVisitor {
            type Value = DataCaptureRule;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("struct DataCaptureRule")
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::SeqAccess<'de>,
            {
                let regex = seq
                    .next_element()?
                    .ok_or_else(|| Error::invalid_length(0, &self))?;
                let tagname = seq
                    .next_element()?
                    .ok_or_else(|| Error::invalid_length(1, &self))?;
                let payload = seq
                    .next_element()?
                    .ok_or_else(|| Error::invalid_length(1, &self))?;
                let payload_type = seq.next_element()?.unwrap_or("none");
                DataCaptureRule::new(regex, tagname, payload, payload_type)
                    .map_err(|_| Error::invalid_value(serde::de::Unexpected::Str(regex), &self))
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::MapAccess<'de>,
            {
                let mut regex = None;
                let mut tagname = None;
                let mut payload = None;
                let mut payload_type = None;
                while let Some(key) = map.next_key()? {
                    match key {
                        Field::Regex => {
                            if regex.is_some() {
                                return Err(Error::duplicate_field("regex"));
                            }
                            regex = Some(map.next_value()?);
                        }
                        Field::Tagname => {
                            if tagname.is_some() {
                                return Err(Error::duplicate_field("tagname"));
                            }
                            tagname = Some(map.next_value()?);
                        }
                        Field::Payload => {
                            if payload.is_some() {
                                return Err(Error::duplicate_field("payload"));
                            }
                            payload = Some(map.next_value()?);
                        }
                        Field::Type => {
                            if payload_type.is_some() {
                                return Err(Error::duplicate_field("type"));
                            }
                            payload_type = Some(map.next_value()?);
                        }
                    }
                }
                let regex = regex.ok_or_else(|| Error::missing_field("regex"))?;
                let tagname = tagname.ok_or_else(|| Error::missing_field("tagname"))?;
                let payload = payload.ok_or_else(|| Error::missing_field("payload"))?;
                let payload_type = payload_type.unwrap_or("none");
                DataCaptureRule::new(regex, tagname, payload, payload_type)
                    .map_err(|_| Error::invalid_value(serde::de::Unexpected::Str(regex), &self))
            }
        }

        const FIELDS: &[&str] = &["regex", "tagname", "payload", "type"];
        deserializer.deserialize_struct("DataCaptureRule", FIELDS, RuleVisitor)
    }
}

impl DataCaptureRule {
    pub fn load_csv(path: &Path) -> Result<Vec<Self>, Box<dyn Error>> {
        Self::load_csv_reader(File::open(path)?)
    }

    pub fn load_csv_reader<R: Read>(reader: R) -> Result<Vec<Self>, Box<dyn Error>> {
        let mut res = Vec::new();
        let mut reader = csv::Reader::from_reader(reader);
        for result in reader.deserialize() {
            let record: DataCaptureRule = result?;
            res.push(record);
        }
        Ok(res)
    }

    pub fn save_csv(path: &Path, rules: &Vec<DataCaptureRule>) -> Result<(), Box<dyn Error>> {
        Self::save_csv_writer(File::create(path)?, rules)
    }

    pub fn save_csv_writer<W: Write>(
        writer: W,
        rules: &Vec<DataCaptureRule>,
    ) -> Result<(), Box<dyn Error>> {
        let mut writer = csv::Writer::from_writer(writer);
        for rule in rules {
            writer.serialize(rule)?;
        }
        Ok(())
    }

    pub fn new(
        pattern: &str,
        tagname: &str,
        payload: &str,
        payload_type: &str,
    ) -> Result<Self, DataCaptureRuleError> {
        Ok(Self {
            regex: Regex::new(pattern).map_err(|err| match err {
                regex::Error::Syntax(_) => DataCaptureRuleError::SyntaxError,
                regex::Error::CompiledTooBig(_) => DataCaptureRuleError::TooSlow,
                _ => DataCaptureRuleError::Unknown,
            })?,
            tagname: tagname.parse()?,
            payload: payload.parse()?,
            payload_type: payload_type
                .parse()
                .map_err(|_| DataCaptureRuleError::InvalidPayloadType)?,
        })
    }

    /**
     * Returns Some(Tagname, Payload) IFF capture rules matches
     */
    pub fn extract(
        &self,
        path: &str,
    ) -> Result<Option<(String, String, PayloadType)>, DataCaptureRuleError> {
        let Some(captures) = self.regex.captures(path) else {
            return Ok(None);
        };
        let tagname = self.tagname.interpolate(&captures)?;
        let payload_string = self.payload.interpolate(&captures)?;
        // let payload = self
        //     .payload_type
        //     .parse(&payload_string)
        //     .map_err(|_| DataCaptureRuleError::InvalidPayload)?;
        Ok(Some((
            tagname.to_owned(),
            payload_string.to_owned(),
            self.payload_type,
        )))
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Seek};

    use regex::Regex;

    use crate::{
        constants::MAX_BYTES_TEMPLATE,
        datacatpure::{DataCaptureRule, InsertionTemplate},
    };

    #[test]
    fn test_insertion_template() {
        // create a regex with capture groups 1 and "named" (2)
        let regex = Regex::new(r"(\w*)-(?<named>\w*)").unwrap();
        let captures = regex.captures("firstarg-secondarg").unwrap();
        assert_eq!(captures.get(1).unwrap().as_str(), "firstarg");
        assert_eq!(captures.name("named").unwrap().as_str(), "secondarg");

        let haystack = "name:{@1}:othername:{@named}";
        let expection = "name:firstarg:othername:secondarg";
        let template = InsertionTemplate::new(haystack).unwrap();
        assert_eq!(template.number_of_insertions(), 2);
        assert_eq!(template.interpolate(&captures).unwrap(), expection);

        // max length test
        let mut max = String::with_capacity(MAX_BYTES_TEMPLATE);
        for _ in 0..MAX_BYTES_TEMPLATE - haystack.len() {
            max.push('a');
        }
        let mut input = max.clone();
        input.push_str(haystack);
        assert_eq!(input.len(), MAX_BYTES_TEMPLATE);
        let mut output = max.clone();
        output.push_str(expection);
        let template = InsertionTemplate::new(&input).unwrap();
        assert_eq!(template.interpolate(&captures).unwrap(), output);

        // fallback test
        let haystack = "name:{@10|fallback}:othername:{@named}";
        let expection = "name:fallback:othername:secondarg";
        let template = InsertionTemplate::new(haystack).unwrap();
        assert_eq!(template.interpolate(&captures).unwrap(), expection);
    }

    #[test]
    fn test_capture_rules_io() {
        let mut buffer = Cursor::new(Vec::new());
        let rules = vec![
            DataCaptureRule::new(
                r"(?<year>\d{4})-(?<month>\d{2})(-(?<day>\d{2}))?",
                "date:created",
                "{@year}-{@month}-{@day|?}",
                "date",
            )
            .unwrap(),
            DataCaptureRule::new(r"drawn_by_(\w+)_", "author", "{@1}", "creator").unwrap(),
            DataCaptureRule::new(r"\.(?<lang>en|de|fr|es|it|ja|zh)\.", "{@lang}", "", "none")
                .unwrap(),
            DataCaptureRule::new(
                r"/camera/(?<brand>[A-Z]+)/(?<model>[A-Z0-9_-]+)/",
                "camera:{@brand}:{@model}",
                "",
                "none",
            )
            .unwrap(),
            DataCaptureRule::new(
                r"/(photos|videos|documents|audio)/",
                "category",
                "{@1}",
                "none",
            )
            .unwrap(),
        ];
        DataCaptureRule::save_csv_writer(&mut buffer, &rules).expect("should work");
        // reset to start
        buffer.rewind().unwrap();
        let result = DataCaptureRule::load_csv_reader(&mut buffer).expect("should work");
        assert_eq!(rules, result);
    }
}
