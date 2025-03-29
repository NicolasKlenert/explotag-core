pub mod ascii;
pub mod insert;
pub mod lexer;
pub mod query;

#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    InvalidToken,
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
