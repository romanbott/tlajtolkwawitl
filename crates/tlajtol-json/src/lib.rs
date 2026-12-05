//! JSON parser built on the `tlajtol` lexer/parser toolkit.
mod builder;
mod decode;
mod error;
mod value;

pub use error::JsonError;
pub use value::JsonValue;

use tlajtol::{Lexer, Token};

mod table {
    include!(concat!(env!("OUT_DIR"), "/json_table.rs"));
}

mod dfa {
    include!(concat!(env!("OUT_DIR"), "/json_lexer.rs"));
}

/// Parse a JSON document.
pub fn parse(input: &str) -> Result<JsonValue, JsonError> {
    let tokens = Lexer::scan(&dfa::DFA, input).map_err(JsonError::from_lexing)?;

    let tokens: Vec<Token> = tokens
        .into_iter()
        .filter(|token| token.tag != "WHITE_SPACE")
        .collect();

    let end = end_position(input);

    table::TABLE
        .parse_tokens(tokens, end, builder::JsonValueBuilder)
        .map_err(|error| JsonError::from_parse(error, end))
}

fn end_position(input: &str) -> (usize, usize) {
    let mut line = 0;
    let mut column = 0;

    for c in input.chars() {
        if c == '\n' {
            line += 1;
            column = 0;
        } else {
            column += 1;
        }
    }

    (line, column)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_null() {
        assert_eq!(parse("null").unwrap(), JsonValue::Null);
    }

    #[test]
    fn parses_true() {
        assert_eq!(parse("true").unwrap(), JsonValue::Bool(true));
    }

    #[test]
    fn reports_lexing_error_position() {
        let error = parse("\"\\q\"").unwrap_err();

        assert_eq!(error.line, 1);
        assert_eq!(error.column, 1);
    }
}
