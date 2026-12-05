//! JSON parser built on the `tlajtol` lexer/parser toolkit.
mod builder;
mod decode;
mod value;

pub use value::JsonValue;

#[allow(dead_code)]
mod table {
    include!(concat!(env!("OUT_DIR"), "/json_table.rs"));
}

#[allow(dead_code)]
mod dfa {
    include!(concat!(env!("OUT_DIR"), "/json_lexer.rs"));
}
