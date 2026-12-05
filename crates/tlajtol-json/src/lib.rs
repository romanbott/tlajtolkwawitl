//! JSON parser built on the `tlajtol` lexer/parser toolkit.

#[allow(dead_code)]
mod table {
    include!(concat!(env!("OUT_DIR"), "/json_table.rs"));
}

#[allow(dead_code)]
mod dfa {
    include!(concat!(env!("OUT_DIR"), "/json_lexer.rs"));
}
