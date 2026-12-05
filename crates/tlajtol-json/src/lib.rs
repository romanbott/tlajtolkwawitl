//! JSON parser built on the `tlajtol` lexer/parser toolkit.
mod builder;
mod decode;
mod value;

pub use value::JsonValue;

mod table {
    include!(concat!(env!("OUT_DIR"), "/json_table.rs"));
}

mod dfa {
    include!(concat!(env!("OUT_DIR"), "/json_lexer.rs"));
}
