use std::{env, fs, path::PathBuf};

use tlajtol::{DfaData, Grammar, LALRAutomaton, Lexer, TableData, TaggedDFA};

const GRAMMAR_SPEC: &str = "spec/json.grammar";
const LEXER_SPEC: &str = "spec/json.lex";

fn main() {
    println!("cargo:rerun-if-changed={GRAMMAR_SPEC}");
    println!("cargo:rerun-if-changed={LEXER_SPEC}");

    let grammar_src = fs::read_to_string(GRAMMAR_SPEC).expect("read JSON grammar");
    let grammar = Grammar::parse_grammar(&grammar_src)
        .expect("parse JSON grammar")
        .augment();
    let lalr = LALRAutomaton::from_grammar(&grammar)
        .unwrap_or_else(|error| panic!("invalid JSON grammar: {error}"));
    let table = TableData::from_lalr(&grammar, &lalr);

    let lexer_src = fs::read_to_string(LEXER_SPEC).expect("read JSON lexer spec");
    let lexer: Lexer = lexer_src.parse().expect("parse JSON lexer spec");
    let dfa = TaggedDFA::from(&lexer).minimize();
    let dfa_data = DfaData::from_tagged(&dfa);

    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));

    fs::write(out.join("json_table.rs"), table.to_rust_source("tlajtol"))
        .expect("write json_table.rs");

    fs::write(
        out.join("json_lexer.rs"),
        dfa_data.to_rust_source("tlajtol"),
    )
    .expect("write json_lexer.rs");
}
