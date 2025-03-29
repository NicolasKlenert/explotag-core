pub mod ascii;
pub mod lexer;
pub mod query;

#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    MarkerTraitFound,
    NoBracketToClose,
    NoTagForCondition,
    InvalidBrackets,
    InvalidNegation,
    InvalidTagName,
    MultipleComparisons,
    InvalidPayload,
    TooManyBooleanConnections,
    // UnexptectedEnd,
}
