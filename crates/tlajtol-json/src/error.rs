use std::fmt;

use tlajtol::{LexingError, ParseError};

/// A JSON error with 1-based line and column positions.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct JsonError {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl JsonError {
    fn at(line: usize, column: usize, message: String) -> Self {
        Self {
            line: line + 1,
            column: column + 1,
            message,
        }
    }

    pub(crate) fn from_lexing(error: LexingError) -> Self {
        Self::at(
            error.line,
            error.column,
            format!("unexpected input near {:?}", error.context),
        )
    }
    pub(crate) fn from_parse(error: ParseError, end: (usize, usize)) -> Self {
        match error {
            ParseError::NotExpectedVerbose((token, expected)) => Self::at(
                token.position.0,
                token.position.1,
                format!(
                    "found {:?} while expecting {}",
                    token.tag,
                    expected.join(", ")
                ),
            ),
            ParseError::NotExpected((found, expected)) => Self::at(
                end.0,
                end.1,
                format!("found {found} while expecting {}", expected.join(", ")),
            ),
            ParseError::CantReduce(message) => Self::at(end.0, end.1, message),
            ParseError::EndWhileParsing => {
                Self::at(end.0, end.1, "unexpected end of input".to_string())
            }
            ParseError::BuilderError { token, error } => {
                Self::at(token.position.0, token.position.1, error.to_string())
            }
        }
    }
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}:{}: {}", self.line, self.column, self.message)
    }
}

impl std::error::Error for JsonError {}
