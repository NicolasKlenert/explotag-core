pub mod ascii;
pub mod insert;
pub mod lexer;
pub mod query;

use thiserror::Error;

#[derive(Error, Debug, PartialEq, Eq)]
pub enum ParseError {
    #[error("Token is invalid")]
    InvalidToken,
    #[error("The was no left parenthesis to close")]
    NoBracketToClose,
    #[error("Conditions can only be applied to tags")]
    NoTagForCondition,
    #[error("Parenthesis are not allowed at that spot")]
    InvalidBrackets,
    #[error("No Negation allowed at that spot")]
    InvalidNegation,
    #[error("No Tag with this name found")]
    InvalidTagName,
    #[error("Payload seems invalid")]
    InvalidPayload,
    #[error("Only one boolean connection inbetween tags and conditions allowed")]
    TooManyBooleanConnections,
    // UnexptectedEnd,
}
