//TODO: we need to parse tags -> rule: terminator is " ", except if we are in quation marks or have a "\" before. -> implement an easy fsm

use std::{iter::Peekable, str::Chars};

use crate::{
    // query::Query,
    tag::{database::TagDatabase, tagvalue::CompactTime},
};

// Abstract Syntax Tree of the given string. As the strings are small, the parsing does not have to be fast, but the resulting query should be optimized!
// struct AstGroup {
//     nodes: Vec<AstNode>,
// }
// enum AstNode {
//     Negation(AstGroup),
//     Tag(TagId),
//     RightEdge(),
// }
/**
 * Rules for graph components: can be either AND or OR. Can be either OVERLAPPING or DISJOINT.
 */
/**
 * Maybe instead of AST, we create better and better data structs.
 * TagStrings -> TagIds
 * Edge Information between groups are saved (other things between groups are the same as graph components?)
 * Flattened Tree but with edge information?
 *
 * -> We need to create a solid graph framework to act on. Then we need to create a solid text representation we can use for terminal use.
 * -> Text representation must not support all features, but the mainly used ones! Should be elegant.
 *
 * Solution: Using the DOT language as an example, we want something which is like that which can express our "extended" graphs (with overlapping etc.)
 * Solution: As tag-strings are not unique but are only labels, we must be able to "identify" a node by a "variable", so we can reference it later on.
 * Solution: To do this, we might want to use a syntax like  id1[LABEL] > id2[Label].
 * Solution: Then we can also add more information than just use exactly one label (we may want to allow multiple different labels)
 * Solution: If we only have LABEL, then we may assume an anonymous id which will not be referenced later on.
 *
 *
 * Syntax: Like dot, but we have "{LABEL1 | LABEL2}@Id1" or simply just "LABEL1" without a reference
 * Syntax: We also have subgroups, also with "{}"
 * Syntax: Nodes may be overlapping or not in regards to the other nodes (most generic case)
 *          -> we have a binary symmetric matrix with: which node can overlap which other node.
 * Syntax: We might enforce a specific subset of edges between nodes (most generic case) -> 2^4 possiblities (4 kinds of edges, subset of these 4)
 * Syntax: Nodes can either be necessary, forbidden or allowed. THIS IS PARTIALLY(?) DONE BY THE BOOLEAN LOGIC OF SUBGRAPH MATCHING (negation there is enough)
 *
 * ----> for each edge we have 8 different values: for both direction, we can either say it is forbidden, allowed or necessary. (default is allowed)
 * ----> OR we only have normal subgraph matching and have the forbidden, allowed and necessary states through boolean logic
 * ----> Allowed but not necessary applies to subgraphs as well! Such the 3 states: allowed, necesarry and forbidden are states of groups AND NOT nodes/edges.
 * ----> Forbidden is an easy negation of the matching.
 * ----> Allowed but not necessary is basically implication of two (or more) matchings.
 * ----> Necessary is the usual matching.
 *
 * ----> Overlapping/Disjoint are also probably states of subgraphs and NOT of nodes!
 *
 * For setting new edges, we basically need to edit to current graph. This should also be done as a "dot" file.
 * Language shall be called DGC for Directed Graph Components
 *
 *
 * UNFINISHED THOUGHTS
 */

/**
 * The Lexer parses the input into tokens, the tokens are hereby simple words/numbers for which we don't need any database context.
 */
struct Lexer<'a> {
    // Has the string it "iterates" through (token by token) as an iterator of chars
    chars: Peekable<Chars<'a>>,
    buffer: String,
}

#[derive(Copy, Clone, Debug, PartialEq)]
enum Token<'a> {
    Ident(&'a str),
    Number(u32),
    Float(f32),
    Date(time::Date),
    Time(CompactTime),
    WhiteSpace,
    Colon,
    BraceOpen,
    BraceClose,
    // Negation,
    // RightEdge,
    // LeftEdge,
    // NoRightEdge,
    // NoLeftEdge,
    // BothDirections,
    // OnlyRightEdge,
    // OnlyLeftEdge,
    // NoEdge,
    // At,
    // And,
    // Or,
    // Disjoint,
    // Overlapping,
    // RightImplication,
    // LeftImplication,
    Unknown,
}

/// Rules: "            reduces special characters to only " and \
/// Rules: \            next character is seen as plain character
/// Rules: [space]      for ending the current tag string, spacer
/// Rules: !            negates tag/group
/// Rules: :            declares a category relationship OR a data specifier
/// Rules: {}           defines a group/subgraph
/// Rules: >            left tag/group has edge(s) to right tag/group
/// Rules: <            right tag/group has edge(s) to left tag/group
/// Rules: !>           forbidden right edge
/// Rules: <!           forbidden left edge
/// Rules: <>           bidirectional
/// Rules: />           only right direction
/// Rules: </           only left direction
/// Rules: // or <!>    no edge
/// Rules: @            after the group to define a reference to that group (overshadows any label)
/// Rules: & or AND     Boolean And -> applied to groups
/// Rules: | or OR      Boolean Or  -> applied to groups
/// Rules: %            disjoint node (or groups?) (default for & nodes)
/// Rules: §            overlapping nodes (or groups?) (default for | nodes)
/// Rules: =>           Implication (boolean operation sugar)
/// Rules: <=           Implication (boolean operation sugar)
/// Rules: ;            Allows multiple declarations on the same line

impl<'a> Lexer<'a> {
    pub fn new(s: &str) -> Lexer<'_> {
        Lexer {
            chars: s.chars().peekable(),
            buffer: String::new(),
        }
    }

    pub fn next_token(&mut self) -> Option<Token> {
        self.buffer.clear();
        Some(match self.chars.peek()? {
            // c if c.is_alphabetic() => self.read_ident(),
            c if c.is_whitespace() => self.read_whitespace(),
            '0'..='9' => self.read_numeral()?,
            ':' => {
                self.chars.next();
                Token::Colon
            }
            '{' => {
                self.chars.next();
                Token::BraceOpen
            }
            '}' => {
                self.chars.next();
                Token::BraceClose
            }
            _ => self.read_ident(),
        })
    }

    fn advance(&mut self) -> Option<char> {
        let char = self.chars.next();
        if let Some(c) = char {
            self.buffer.push(c);
        }
        char
    }

    fn read_whitespace(&mut self) -> Token {
        while let Some(c) = self.chars.peek() {
            if !c.is_whitespace() {
                break;
            }
            self.chars.next();
        }
        Token::WhiteSpace
    }

    fn read_ident(&mut self) -> Token {
        let mut inquote = false;
        while let Some(c) = self.chars.peek() {
            if *c == '"' {
                inquote = !inquote;
                self.chars.next();
                continue;
            }
            if *c == '\\' {
                // consume current and save next token
                self.chars.next();
                self.advance();
                continue;
            }
            if !inquote && !c.is_alphanumeric() {
                break;
            }
            self.advance();
        }
        Token::Ident(&self.buffer)
    }

    fn read_numeral(&mut self) -> Option<Token> {
        let mut float = false;
        let mut date = false;
        let mut time = false;

        while let Some(c) = self.chars.peek() {
            if *c == '.' {
                float = true;
            } else if *c == '-' {
                date = true;
            } else if *c == ':' {
                time = true;
            } else if !c.is_numeric() && *c != '_' {
                break;
            }
            self.advance();
        }

        // parse buffer
        if date {
            Some(Token::Date(
                time::Date::parse(
                    &self.buffer,
                    &time::format_description::well_known::Iso8601::DATE,
                )
                .ok()?,
            ))
        } else if time {
            let t = self.buffer.parse().ok()?;
            Some(Token::Time(t))
        } else if float {
            let number = self.buffer.parse().ok()?;
            Some(Token::Float(number))
        } else {
            let number = self.buffer.parse().ok()?;
            Some(Token::Number(number))
        }
    }
}

///
/// Notes: Groups make it possible to be more specific. If one wants to OR together two edges, one can do so by using groups:
/// Notes: {id1 < id2} | {id2 < id3}
///
/// Notes: "!Label1" means that a graph with only one node with label1 is forbidden
/// Notes: "{Label1 | Label2}@id1" means that either a graph/node with label1 or a graph/node with label2 must exist and is called id1
///
/// Notes: "*{Label2@id2 > Label3@id3}" "Label1 /> id2" means we do not allow an edge from one node to another (1->2) but node 2 and 3 are not necessary
/// Notes: "{{Label2@id2 > Label3}@g1 & {Label1 /> id2}g2} | {!g1 & !g2}"
/// Notes: "{Label2@id2 < Label3} => {Label1 /> id2}"
///
/// Notes: Labels/Ids: "id1[label1 label2 label3]" instead of "id1@{label1, label2, label3}"
/// Notes: Ids MUST be called in the start with their label(s),
/// Notes: everything else are anonymous "ids" and only are the same guaranteed identity on the same command;
/// Notes: Iff the graph has only unique labels, this problem does not exist. Otherwise the graph is not uniquely defined.
/// Notes: Such we NEED to set ids for each node or use enumeration (LABEL_1 and LABEL_2) for the same label but different intances
/// Notes: What we want: shorthand for instances with exactly one label.
/// Notes: What we want maybe: shorthand for anonymous instances, such that we do not (always) need ids
/// Notes: Maybe we want to reference WHILE building the graph? Would be more complex....
///
/// Idea: everyting is either a document (with optional fields) OR an edge to another document with an edge label.
/// If there is no edge label, it belongs to the same document.
/// Such we have a graph of documents and edges between them which are labeled. Syntax wise the edges would also have labels. Mutliedges are allowed (for multiple labels).
/// We than would have a complete graph we each edges also having each a document. Other tags would get one from the document.
/// Then we could save it as basically a list of tags, and each tags says to which edge/node it belongs to. Nodes would be the documents.
/// This would also more thightly fit with a relational database.
/// -> look at languages such as cypher https://neo4j.com/docs/cypher-manual/current/introduction/cypher-overview/
///
/// -> We might think about documents with a tag as data types. Each node can be a data type and these can be connected with edges and their data type.
/// -> A label than is basically only the "header" of such a document, which informs one which data COULD BE accessible.
/// -> Property graph!?
/// -> Property Graphs are the most descriptive option, but also feel overkill.
/// -> We want: nodes with properties (properties without values are labels). edges with at least a label/type.
/// -> Properties for a node are 99% string enums (with multiple occurences per "categroy").
/// These can either be tags (with category) or defined as custom dynamic enums. tags make most sense currently.
/// Tags act like key-value pair in which a key can exist mutliple times (multiple different values possible).
/// It could make sense to still describe entities, basically subgraphs of the file <=> docuemnts.
/// Descriptive blocks like in cypher make a lot of sense!
///
/// Thus we have: document/node character with name:xyz, hair:xyz, ...
/// These tags act like a group/cluster, the connection between them exists but is trivial.
/// -----> some data struct with tags, distinctive groups of tags (less edges, describing an entity) and a few edges between tags.
/// -----> Or even better: documents/groups with some tags and only edges between these groups, but edges can now have some properties as well -> taglist.
/// -----------> we have: entities with list of tags and (possible) edges between these entities also with tags (looks_at:xyz) etc.
///
/// THEN our assumption would be: only a few entitites with almost all edges (but still only a few) but many tags per entity/edge.
/// Edge tags and entitiy tags are disjoint, such from a tag we already know if we search for an edge or an entitiy.
/// We might but dont have to give specific source and target entities for the edge.
///
/// Tags can also be used to identify different entities (author, character etc).
/// It might be smart to write tags also as data specifier: key is a id, value is an id -> id given by "custom" enum, (can be) dependend on key.
/// For now we use the same tag database for key and values. We can have specific "start" and "end" tags to code the entitites. OR we use offsets.
/// We need offset for nodes AND edges at the same time. WE COULD define edges with some special ecoding to save the source and target entity.
///
///
/// After Lexer is the Mapper which maps TagStrings to TagIds. Afterwards we construct the Query etc.
/// Such we should write the lexer as an iterator (with lifetimes -> lending iterator?) and then use a mapping?
/// For now to make it simple, we just convert one structure to the next? Is it easier?
/// What we want to do: lexer.init(String).flat_map(|token| {let TagString(str) = token else {return Some(token)}; tagdb.id(str)})
/// Problem: mapping also means we could have some error (no such tag), which we would ignore and don't have good error correction
/// thus hand rolled parser is better in that regard!
pub struct Parser {
    // lexer: Lexer,
}

impl Parser {
    // PERF: We only need the mapping of String -> Id of the TagDatabase and only for reads
    // pub fn parse(&mut self, query: String, tagdb: &TagDatabase) -> Query {
    //     unimplemented!();
    // }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexer_string_tags() {
        let input = "author:name key:va\\:lue complex:\"This is a test\"";
        let mut lexer = Lexer::new(input);
        assert_eq!(lexer.next_token(), Some(Token::Ident("author")));
        assert_eq!(lexer.next_token(), Some(Token::Colon));
        assert_eq!(lexer.next_token(), Some(Token::Ident("name")));
        assert_eq!(lexer.next_token(), Some(Token::WhiteSpace));
        assert_eq!(lexer.next_token(), Some(Token::Ident("key")));
        assert_eq!(lexer.next_token(), Some(Token::Colon));
        assert_eq!(lexer.next_token(), Some(Token::Ident("va:lue")));
        assert_eq!(lexer.next_token(), Some(Token::WhiteSpace));
        assert_eq!(lexer.next_token(), Some(Token::Ident("complex")));
        assert_eq!(lexer.next_token(), Some(Token::Colon));
        assert_eq!(lexer.next_token(), Some(Token::Ident("This is a test")));
        assert_eq!(lexer.next_token(), None);
    }

    #[test]
    fn lexer_numbers() {
        let input = "size:12345 score:3.193 published:1994-03-28 timestamp:17:55:06.123";
        let mut lexer = Lexer::new(input);
        assert_eq!(lexer.next_token(), Some(Token::Ident("size")));
        assert_eq!(lexer.next_token(), Some(Token::Colon));
        assert_eq!(lexer.next_token(), Some(Token::Number(12345u32)));
        assert_eq!(lexer.next_token(), Some(Token::WhiteSpace));
        assert_eq!(lexer.next_token(), Some(Token::Ident("score")));
        assert_eq!(lexer.next_token(), Some(Token::Colon));
        assert_eq!(lexer.next_token(), Some(Token::Float(3.193f32)));
        assert_eq!(lexer.next_token(), Some(Token::WhiteSpace));
        assert_eq!(lexer.next_token(), Some(Token::Ident("published")));
        assert_eq!(lexer.next_token(), Some(Token::Colon));
        assert_eq!(
            lexer.next_token(),
            Some(Token::Date(
                time::Date::from_calendar_date(1994, time::Month::March, 28).unwrap()
            ))
        );
        assert_eq!(lexer.next_token(), Some(Token::WhiteSpace));
        assert_eq!(lexer.next_token(), Some(Token::Ident("timestamp")));
        assert_eq!(lexer.next_token(), Some(Token::Colon));
        // println!(
        //     "{:?}",
        //     "17:55:06.123"
        //         .parse::<CompactTime>()
        //         .unwrap()
        //         .as_hms_milli()
        // );
        assert_eq!(
            lexer.next_token(),
            Some(Token::Time(
                time::Time::from_hms_milli(17u8, 55u8, 6u8, 123u16)
                    .unwrap()
                    .into()
            ))
        );
        assert_eq!(lexer.next_token(), None);
    }

    #[test]
    fn parser_entity() {
        let input =
            "author{name:Max\\_Mustermann, score:27.71} character{name:protagonist sex:male}";
        // let tags = ; // label author, string_enum name, float score, label character, sting_enum name, string_enum sex
    }
}
