use std::error::Error;
use std::fmt::Display;
use std::fs::File;
use std::io::{Read, Seek, Write};
use std::num::NonZero;
use std::path::Path;
use std::str::{FromStr, from_utf8};

use regex::{CaptureNames, Captures, Regex};
use serde::ser::{SerializeStruct, SerializeTuple};

use crate::constants::{MAX_BYTES_TEMPLATE, MAX_FALLBACKS_PER_INSERTION, MAX_INSERTIONS_PER_RULE};
use crate::database::parser::Span;
use crate::database::parser::ascii::tokenizer::AsciiTokenizer;
use crate::database::tag::{NamedTag, Payload, PayloadType};

use crate::database::parser::ascii::Ascii;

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
    pub fn new(start: u8, end: u8) -> Self {
        Self { start, end }
    }

    pub fn parse(s: &str, span: Span) -> InsertionArg {
        let (start, end) = if let Some(inner) = s.strip_prefix('@') {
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

    pub fn parse(seeker: &mut AsciiTokenizer) -> Result<InsertionLocation, DataCaptureRuleError> {
        let mut res = Self::new();
        let mut counter = 0;

        seeker.until_ascii(Ascii::LeftCurlyBracket);
        res.start = seeker.head() as u8;

        while seeker
            .peek_ascii()
            .is_some_and(|a| a != Ascii::RightCurlyBracket)
        {
            seeker.next_ascii();
            let (arg, span) = seeker
                .until_ascii_fn(|a| a == Ascii::VerticalLine || a == Ascii::RightCurlyBracket);
            res.args[counter] = InsertionArg::parse(arg, span);
            counter += 1;
        }

        // discard right curly bracket
        seeker.next_ascii();
        res.end = seeker.head() as u8;

        Ok(res)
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
        // parse and find locations {@name} or {@1}
        let mut seeker = AsciiTokenizer::new(template);
        let mut counter = 0;
        while !seeker.eof() {
            self.insertions[counter] = InsertionLocation::parse(&mut seeker)?;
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

// serde serialize methods
impl DataCaptureRule {
    pub fn serialize_as_full_struct<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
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

    pub fn serialize_as_min_struct<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        if self.payload_type == PayloadType::None {
            let mut state = serializer.serialize_struct("DataCaptureRule", 2)?;
            state.serialize_field("regex", self.regex.as_str())?;
            state.serialize_field("tagname", self.tagname.as_str())?;
            state.end()
        } else {
            self.serialize_as_full_struct(serializer)
        }
    }

    pub fn serialize_as_full_tuple<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut state = serializer.serialize_tuple(4)?;
        state.serialize_element(self.regex.as_str())?;
        state.serialize_element(self.tagname.as_str())?;
        state.serialize_element(self.payload.as_str())?;
        state.serialize_element(self.payload_type.as_str())?;
        state.end()
    }

    pub fn serialize_as_min_tuple<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        if self.payload_type == PayloadType::None {
            let mut state = serializer.serialize_tuple(2)?;
            state.serialize_element(self.regex.as_str())?;
            state.serialize_element(self.tagname.as_str())?;
            state.end()
        } else {
            self.serialize_as_full_tuple(serializer)
        }
    }
}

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
                    .next_element::<String>()?
                    .ok_or_else(|| Error::invalid_length(0, &self))?;
                let tagname = seq
                    .next_element::<String>()?
                    .ok_or_else(|| Error::invalid_length(1, &self))?;
                let payload = seq.next_element::<String>()?.unwrap_or_default();
                let payload_type = seq.next_element::<String>()?.unwrap_or("none".to_string());
                DataCaptureRule::new(&regex, &tagname, &payload, &payload_type).map_err(|err| {
                    match err {
                        DataCaptureRuleError::Unknown
                        | DataCaptureRuleError::SyntaxError
                        | DataCaptureRuleError::TooSlow
                        | DataCaptureRuleError::MaxLengthExceeded
                        | DataCaptureRuleError::MaxInsertionsExceeded => {
                            Error::invalid_value(serde::de::Unexpected::Str(&regex), &self)
                        }
                        DataCaptureRuleError::InvalidPayloadType => {
                            Error::invalid_value(serde::de::Unexpected::Str(&payload_type), &self)
                        }
                        DataCaptureRuleError::InvalidPayload => {
                            Error::invalid_value(serde::de::Unexpected::Str(&payload), &self)
                        }
                        DataCaptureRuleError::CaptureNotFound
                        | DataCaptureRuleError::CaptureParseError => unreachable!(),
                    }
                })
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
                            regex = Some(map.next_value::<String>()?);
                        }
                        Field::Tagname => {
                            if tagname.is_some() {
                                return Err(Error::duplicate_field("tagname"));
                            }
                            tagname = Some(map.next_value::<String>()?);
                        }
                        Field::Payload => {
                            if payload.is_some() {
                                return Err(Error::duplicate_field("payload"));
                            }
                            payload = Some(map.next_value::<String>()?);
                        }
                        Field::Type => {
                            if payload_type.is_some() {
                                return Err(Error::duplicate_field("type"));
                            }
                            payload_type = Some(map.next_value::<String>()?);
                        }
                    }
                }
                let regex = regex.ok_or_else(|| Error::missing_field("regex"))?;
                let tagname = tagname.ok_or_else(|| Error::missing_field("tagname"))?;
                let payload = payload.unwrap_or_default();
                let payload_type = payload_type.unwrap_or_else(|| "none".to_string());
                DataCaptureRule::new(&regex, &tagname, &payload, &payload_type).map_err(|err| {
                    match err {
                        DataCaptureRuleError::Unknown
                        | DataCaptureRuleError::SyntaxError
                        | DataCaptureRuleError::TooSlow
                        | DataCaptureRuleError::MaxLengthExceeded
                        | DataCaptureRuleError::MaxInsertionsExceeded => {
                            Error::invalid_value(serde::de::Unexpected::Str(&regex), &self)
                        }
                        DataCaptureRuleError::InvalidPayloadType => {
                            Error::invalid_value(serde::de::Unexpected::Str(&payload_type), &self)
                        }
                        DataCaptureRuleError::InvalidPayload => {
                            Error::invalid_value(serde::de::Unexpected::Str(&payload), &self)
                        }
                        DataCaptureRuleError::CaptureNotFound
                        | DataCaptureRuleError::CaptureParseError => unreachable!(),
                    }
                })
            }
        }

        const FIELDS: &[&str] = &["regex", "tagname", "payload", "type"];
        deserializer.deserialize_struct("DataCaptureRule", FIELDS, RuleVisitor)
    }
}

impl DataCaptureRule {
    pub fn new(
        pattern: &str,
        tagname: &str,
        payload: &str,
        payload_type: &str,
    ) -> Result<Self, DataCaptureRuleError> {
        let payload_type = payload_type
            .parse()
            .map_err(|_| DataCaptureRuleError::InvalidPayloadType)?;
        // payload must be empty if payload_type is none
        if !payload.is_empty() && payload_type == PayloadType::None {
            return Err(DataCaptureRuleError::InvalidPayload);
        }
        Ok(Self {
            regex: Regex::new(pattern).map_err(|err| match err {
                regex::Error::Syntax(_) => DataCaptureRuleError::SyntaxError,
                regex::Error::CompiledTooBig(_) => DataCaptureRuleError::TooSlow,
                _ => DataCaptureRuleError::Unknown,
            })?,
            tagname: tagname.parse()?,
            payload: payload.parse()?,
            payload_type,
        })
    }

    pub fn no_payload(pattern: &str, tagname: &str) -> Result<Self, DataCaptureRuleError> {
        Self::new(pattern, tagname, "", "")
    }

    /**
     * Returns Some(Tagname, Payload) IFF capture rules matches
     */
    pub fn extract(&self, path: &str) -> Result<Option<NamedTag>, DataCaptureRuleError> {
        let Some(captures) = self.regex.captures(path) else {
            return Ok(None);
        };
        let tagname = self.tagname.interpolate(&captures)?;
        let payload_string = self.payload.interpolate(&captures)?;
        let payload = self
            .payload_type
            .parse(&payload_string)
            .map_err(|_| DataCaptureRuleError::InvalidPayload)?;
        Ok(Some(NamedTag { tagname, payload }))
    }
}

/**
 * Wrapper around a list of DataCaptureRules
 */
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct DataCaptureRules {
    rules: Vec<DataCaptureRule>,
}

impl DataCaptureRules {
    pub fn new(rules: Vec<DataCaptureRule>) -> Self {
        DataCaptureRules { rules }
    }

    pub fn load_csv(path: &Path) -> Result<Self, std::io::Error> {
        Self::load_csv_reader(File::open(path)?)
    }

    pub fn load_csv_reader<R: Read>(reader: R) -> Result<Self, std::io::Error> {
        let mut res = Vec::new();
        let mut reader = csv::Reader::from_reader(reader);
        for result in reader.deserialize() {
            let record: DataCaptureRule = result?;
            res.push(record);
        }
        Ok(DataCaptureRules { rules: res })
    }

    pub fn save_csv(&self, path: &Path) -> Result<(), std::io::Error> {
        Self::save_csv_writer(self, File::create(path)?)
    }

    pub fn save_csv_writer<W: Write>(&self, writer: W) -> Result<(), std::io::Error> {
        let mut writer = csv::Writer::from_writer(writer);
        for rule in self.rules.iter() {
            writer.serialize(rule)?;
        }
        Ok(())
    }

    pub fn iter(&self) -> std::slice::Iter<'_, DataCaptureRule> {
        self.rules.iter()
    }
}

impl IntoIterator for DataCaptureRules {
    type Item = DataCaptureRule;
    type IntoIter = <Vec<DataCaptureRule> as IntoIterator>::IntoIter;

    fn into_iter(self) -> Self::IntoIter {
        self.rules.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Seek};

    use regex::Regex;

    use crate::{
        constants::MAX_BYTES_TEMPLATE,
        database::parser::Span,
        datacatpure::{
            DataCaptureRule, DataCaptureRules, InsertionArg, InsertionLocation, InsertionTemplate,
        },
    };

    fn find(haystack: &str, needle: &str) -> InsertionLocation {
        let mut loc = InsertionLocation::new();
        let start = haystack.find(needle).unwrap();
        let end = start + needle.len();
        loc.start = start as u8;
        loc.end = end as u8;
        let mut counter = start + 1;
        for (index, split) in needle[1..needle.len() - 1].split("|").enumerate() {
            loc.args[index] = InsertionArg::parse(split, Span::new(counter, counter + split.len()));
            counter += split.len() + 1;
        }
        loc
    }

    #[test]
    fn test_insertion_locations() {
        let haystack = "name:{@1}:othername:{@named}";
        let template = InsertionTemplate::new(haystack).unwrap();
        assert_eq!(template.number_of_insertions(), 2);
        assert_eq!(template.insertions[0], find(haystack, "{@1}"));
        assert_eq!(template.insertions[1], find(haystack, "{@named}"));

        // fallback test
        let haystack = "name:{@10|fallback}:othername:{@named}";
        let template = InsertionTemplate::new(haystack).unwrap();
        assert_eq!(template.number_of_insertions(), 2);
        assert_eq!(template.insertions[0], find(haystack, "{@10|fallback}"));
        assert_eq!(template.insertions[1], find(haystack, "{@named}"));
    }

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
    fn test_capture_rule_constructor() {
        assert!(
            DataCaptureRule::new(
                r"(?<year>\d{4})-(?<month>\d{2})(-(?<day>\d{2}))?",
                "date:created",
                "{@year}-{@month}-{@day|?}",
                "date",
            )
            .is_ok()
        );

        // payload but payload type is none
        assert!(
            DataCaptureRule::new(
                r"/(photos|videos|documents|audio)/",
                "category",
                "{@1}",
                "none",
            )
            .is_err()
        );
    }

    #[test]
    fn test_capture_rules_csv() {
        let mut buffer = Cursor::new(Vec::new());
        let rules = DataCaptureRules::new(vec![
            DataCaptureRule::new(
                r"(?<year>\d{4})-(?<month>\d{2})(-(?<day>\d{2}))?",
                "date:created",
                "{@year}-{@month}-{@day|?}",
                "date",
            )
            .unwrap(),
            DataCaptureRule::new(r"drawn_by_(\w+)_", "author", "{@1}", "creator").unwrap(),
            DataCaptureRule::no_payload(r"\.(?<lang>en|de|fr|es|it|ja|zh)\.", "{@lang}").unwrap(),
            DataCaptureRule::no_payload(
                r"/camera/(?<brand>[A-Z]+)/(?<model>[A-Z0-9_-]+)/",
                "camera:{@brand}:{@model}",
            )
            .unwrap(),
            DataCaptureRule::no_payload(r"/(photos|videos|documents|audio)/", "category:{@1}")
                .unwrap(),
        ]);
        rules.save_csv_writer(&mut buffer).expect("test");
        // reset to start
        buffer.rewind().unwrap();
        let result = DataCaptureRules::load_csv_reader(&mut buffer).expect("test");
        assert_eq!(rules, result);
    }

    #[test]
    fn test_capture_rule_json() {
        let rules = [
            DataCaptureRule::new(
                r"(?<year>\d{4})-(?<month>\d{2})(-(?<day>\d{2}))?",
                "date:created",
                "{@year}-{@month}-{@day|?}",
                "date",
            )
            .unwrap(),
            DataCaptureRule::new(r"drawn_by_(\w+)_", "author", "{@1}", "creator").unwrap(),
            DataCaptureRule::no_payload(r"\.(?<lang>en|de|fr|es|it|ja|zh)\.", "{@lang}").unwrap(),
            DataCaptureRule::no_payload(
                r"/camera/(?<brand>[A-Z]+)/(?<model>[A-Z0-9_-]+)/",
                "camera:{@brand}:{@model}",
            )
            .unwrap(),
            DataCaptureRule::no_payload(r"/(photos|videos|documents|audio)/", "category").unwrap(),
        ];

        let mut buffer = Cursor::new(Vec::new());
        for i in 0..4 {
            for rule in rules.iter() {
                buffer.rewind().expect("test");
                buffer.get_mut().clear();
                // bracket to drop serializer
                {
                    let mut ser = serde_json::Serializer::new(&mut buffer);
                    match i {
                        0 => rule.serialize_as_full_struct(&mut ser).expect("test"),
                        1 => rule.serialize_as_min_struct(&mut ser).expect("test"),
                        2 => rule.serialize_as_full_tuple(&mut ser).expect("test"),
                        3 => rule.serialize_as_min_tuple(&mut ser).expect("test"),
                        _ => panic!("should be unreachable"),
                    }
                }

                let string_result = std::str::from_utf8(buffer.get_ref()).expect("test");
                let result: DataCaptureRule = serde_json::from_str(string_result).expect("test");
                assert_eq!(rule, &result);
            }
        }
    }

    #[test]
    fn test_capture_rules_json() {
        let rules = DataCaptureRules::new(vec![
            DataCaptureRule::new(
                r"(?<year>\d{4})-(?<month>\d{2})(-(?<day>\d{2}))?",
                "date:created",
                "{@year}-{@month}-{@day|?}",
                "date",
            )
            .unwrap(),
            DataCaptureRule::new(r"drawn_by_(\w+)_", "author", "{@1}", "creator").unwrap(),
            DataCaptureRule::no_payload(r"\.(?<lang>en|de|fr|es|it|ja|zh)\.", "{@lang}").unwrap(),
            DataCaptureRule::no_payload(
                r"/camera/(?<brand>[A-Z]+)/(?<model>[A-Z0-9_-]+)/",
                "camera:{@brand}:{@model}",
            )
            .unwrap(),
            DataCaptureRule::no_payload(r"/(photos|videos|documents|audio)/", "category").unwrap(),
        ]);

        let serde_struct = serde_json::to_string(&rules).expect("test");
        let de_struct: DataCaptureRules = serde_json::from_str(&serde_struct).expect("test");
        assert_eq!(rules, de_struct);
    }
}
