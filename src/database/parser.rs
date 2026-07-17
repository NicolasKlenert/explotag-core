pub mod ascii;
// pub mod insert;
pub mod lexer;
pub mod query;

use std::fmt::Display;
use thiserror::Error;

// pub struct EmptyParseError {
//     source: TokenizedString,
// }

// impl EmptyParseError {
//     pub fn missing_identifier(self, before: usize) -> ParseError {
//         ParseError {
//             source: self.source,
//             kind: ParseErrorKind::MissingIdentifier(before),
//         }
//     }

//     pub fn negation_means_delete(self, equal_token: usize) -> ParseError {
//         ParseError {
//             source: self.source,
//             kind: ParseErrorKind::NegationMeansDelete(equal_token),
//         }
//     }

//     pub fn payload_must_be_numerical(self, expected_payload_token: usize) -> ParseError {
//         ParseError {
//             source: self.source,
//             kind: ParseErrorKind::PayloadMustBeNumerical(expected_payload_token),
//         }
//     }

//     pub fn invalid_payload(self, payload_token: usize) -> ParseError {
//         ParseError {
//             source: self.source,
//             kind: ParseErrorKind::InvalidPayload(payload_token),
//         }
//     }

//     pub fn double_negation(self, second_negation: usize) -> ParseError {
//         ParseError {
//             source: self.source,
//             kind: ParseErrorKind::DoubleNegation(second_negation),
//         }
//     }

//     pub fn invalid_identifier(self, expected_identifier_token: usize) -> ParseError {
//         ParseError {
//             source: self.source,
//             kind: ParseErrorKind::InvalidIdentifier(expected_identifier_token),
//         }
//     }
// }

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Span {
    start: usize,
    end: usize,
}

impl Span {
    //TODO: we may want to guarantee that start <= end
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub fn with_len(start: usize, len: usize) -> Self {
        Self {
            start,
            end: start + len,
        }
    }

    pub fn extend(self, other: Self) -> Self {
        Span {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }

    pub fn empty(&self) -> bool {
        self.start >= self.end
    }

    pub fn start(&self) -> usize {
        self.start
    }

    pub fn end(&self) -> usize {
        self.end
    }
}

/// Severity of the ParseError. Warnings are errors which shows potential errors (like double negation).
/// AbruptEnd are critical errors which happen at the end of the query. Critical errors results in parts of the query to not be processed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorSeverity {
    Warning,
    AbruptEnd,
    Critical,
}

// TODO: Think about what a parse error should really show!
// -> also ParseErrors are collected, as warnings may be ignored!
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub struct ParseError {
    primary_location: Span,
    affected_area: Span,
    severity: ErrorSeverity,
    message: String,
}

impl ParseError {
    pub fn critical(location: Span, message: String) -> ParseError {
        ParseError {
            primary_location: location,
            affected_area: location,
            severity: ErrorSeverity::Critical,
            message,
        }
    }

    pub fn abrupt(location: Span, message: String) -> ParseError {
        ParseError {
            primary_location: location,
            affected_area: location,
            severity: ErrorSeverity::AbruptEnd,
            message,
        }
    }

    pub fn warning(location: Span, message: String) -> ParseError {
        ParseError {
            primary_location: location,
            affected_area: location,
            severity: ErrorSeverity::Warning,
            message,
        }
    }

    pub fn affected(self, area: Span) -> Self {
        Self {
            primary_location: self.primary_location,
            affected_area: area,
            severity: self.severity,
            message: self.message,
        }
    }

    pub fn extend(self, area: Span) -> Self {
        Self {
            primary_location: self.primary_location,
            affected_area: self.primary_location.extend(area),
            severity: self.severity,
            message: self.message,
        }
    }

    pub fn location(&self) -> Span {
        self.primary_location
    }

    pub fn area(&self) -> Span {
        self.affected_area
    }
}

impl Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

// #[derive(Error, Debug, Copy, Clone, PartialEq, Eq)]
// pub enum ParseErrorKind {
//     #[error("Error not defined")]
//     NotDefined,
//     #[error("Token is invalid")]
//     InvalidToken,
//     #[error("The was no left parenthesis to close")]
//     NoBracketToClose,
//     #[error("Conditions can only be applied to tags")]
//     NoTagForCondition,
//     #[error("Parenthesis are not allowed at that spot")]
//     InvalidBrackets,
//     #[error("No Negation allowed at that spot")]
//     InvalidNegation,
//     #[error("Tagnames must start with a character, no digit or special symbol")]
//     InvalidIdentifier(usize),
//     #[error("No Tag with this name found")]
//     InvalidTagName(usize),
//     #[error("Payload seems invalid")]
//     InvalidPayload(usize),
//     #[error("Only one boolean connection inbetween tags and conditions allowed")]
//     TooManyBooleanConnections,
//     #[error("Invalid Symbol")]
//     InvalidSymbol,
//     #[error("No Identifier found")]
//     MissingIdentifier(usize),
//     #[error(
//         "Insertions do not allow negation of payload tags, as negation means deleting the tag"
//     )]
//     NegationMeansDelete(usize),
//     #[error("Payload expected, must be numerical")]
//     PayloadMustBeNumerical(usize),
//     #[error("Double Negation is not allowed")]
//     DoubleNegation(usize),
// }

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ParseErrorKind {
    DatabaseError,
    InvalidPayload,
    InvalidTagName,
}
