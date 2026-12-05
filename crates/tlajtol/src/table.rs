//! Compact, statically-generated LALR(1) tables.
//!
//! `TableData` is what `build.rs` (or `parsergen`) computes from a grammar.
//! `Table` is the `&'static` form that gets emitted as a Rust source file and
//! included by the compiler. There is no serialization format involved.

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::{
    grammar::{Grammar, Production, Symbol},
    lalr::{LALRAction, LALRAutomaton, ParseError},
    lexer::Token,
    tree_builder::{ProductionRef, TreeBuilder},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Error,
    Shift(u16),
    Reduce(u16),
    Accept,
}

/// A generated parser table. Every slice lives for the whole program.
pub struct Table {
    pub initial_state: u16,
    pub n_terminals: u16,
    pub n_nonterminals: u16,
    /// `n_states * n_terminals` entries, row-major.
    pub action: &'static [Action],
    /// `n_states * n_nonterminals` entries, row-major. `u16::MAX` means none.
    pub goto: &'static [u16],
    pub prod_lhs: &'static [u16],
    pub prod_rhs_len: &'static [u16],
    pub prod_rhs: &'static [&'static [&'static str]],
    /// Raw token tags, e.g. `IF`, `IDENTIFIER`, `<END>`.
    pub terminal_tags: &'static [&'static str],
    /// Non-terminal names, indexed by production LHS id.
    pub nonterminal_names: &'static [&'static str],
}

impl Table {
    pub fn parse<T>(&self, input: &mut Vec<Token>, tree: T) -> Result<T::Tree, ParseError>
    where
        T: TreeBuilder,
    {
        let tokens = std::mem::take(input);
        self.parse_tokens(tokens, (0, 0), tree)
    }

    pub fn parse_tokens<T>(
        &self,
        mut tokens: Vec<Token>,
        end_position: (usize, usize),
        mut tree: T,
    ) -> Result<T::Tree, ParseError>
    where
        T: TreeBuilder,
    {
        let mut state_stack: Vec<u16> = vec![self.initial_state];
        let mut nodes: Vec<Option<T::Node>> = Vec::new();

        tokens.push(Token {
            tag: "<END>".to_string(),
            value: String::new(),
            position: end_position,
        });
        tokens.reverse();

        while let Some(token) = tokens.last() {
            debug_assert_eq!(state_stack.len(), nodes.len() + 1);

            let state = *state_stack.last().expect("Empty state stack!") as usize;
            let term = match self.terminal_index(&token.tag) {
                Some(term) => term,
                None => {
                    return Err(ParseError::NotExpectedVerbose((
                        token.clone(),
                        self.expected(state),
                    )));
                }
            };

            let action = self.action[state * self.n_terminals as usize + term];

            match action {
                Action::Shift(next) => {
                    let node = tree
                        .shift(token)
                        .map_err(|error| ParseError::BuilderError {
                            token: token.clone(),
                            error,
                        })?;
                    nodes.push(node);
                    state_stack.push(next);
                    tokens.pop();
                }
                Action::Reduce(prod) => {
                    let prod = prod as usize;
                    let lhs = self.prod_lhs[prod] as usize;
                    let len = self.prod_rhs_len[prod] as usize;

                    debug_assert!(nodes.len() >= len);
                    debug_assert!(state_stack.len() > len);

                    let children = nodes
                        .split_off(nodes.len() - len)
                        .into_iter()
                        .flatten()
                        .collect();

                    let production = ProductionRef {
                        lhs: self.nonterminal_names[lhs],
                        rhs: self.prod_rhs[prod],
                    };

                    let node = tree.reduce(production, children).map_err(|error| {
                        ParseError::BuilderError {
                            token: token.clone(),
                            error,
                        }
                    })?;
                    nodes.push(Some(node));

                    state_stack.truncate(state_stack.len() - len);

                    let state = *state_stack.last().expect("Empty state stack!") as usize;

                    let next = self.goto[state * self.n_nonterminals as usize + lhs];

                    if next == u16::MAX {
                        return Err(ParseError::CantReduce(format!(
                            "no goto for {} in the state {}",
                            self.nonterminal_names[lhs], state
                        )));
                    }

                    state_stack.push(next);
                }

                Action::Accept => {
                    let root = nodes.pop().flatten().ok_or_else(|| {
                        ParseError::CantReduce("parser produced no root tree".into())
                    })?;

                    return tree.finish(root).map_err(|error| ParseError::BuilderError {
                        token: token.clone(),
                        error,
                    });
                }
                Action::Error => {
                    return Err(ParseError::NotExpectedVerbose((
                        token.clone(),
                        self.expected(state),
                    )));
                }
            }
        }

        Err(ParseError::EndWhileParsing)
    }

    fn terminal_index(&self, tag: &str) -> Option<usize> {
        self.terminal_tags.iter().position(|t| *t == tag)
    }

    fn expected(&self, state: usize) -> Vec<String> {
        (0..self.n_terminals as usize)
            .filter(|&i| self.action[state * self.n_terminals as usize + i] != Action::Error)
            .map(|i| {
                let tag = self.terminal_tags[i];
                if tag == "<END>" {
                    "<EOF>".to_string()
                } else {
                    format!("'{tag}'")
                }
            })
            .collect()
    }
}

/// Owned table data, used by the generators.
pub struct TableData {
    pub initial_state: u16,
    pub n_terminals: u16,
    pub n_nonterminals: u16,
    pub action: Vec<Action>,
    pub goto: Vec<u16>,
    pub prod_lhs: Vec<u16>,
    pub prod_rhs_len: Vec<u16>,
    pub prod_rhs: Vec<Vec<String>>,
    pub terminal_tags: Vec<String>,
    pub nonterminal_names: Vec<String>,
}

impl TableData {
    pub fn from_lalr(grammar: &Grammar<'_>, lalr: &LALRAutomaton<'_>) -> Self {
        let terminals: Vec<Symbol> = lalr.terminals.clone();
        let nonterminals: Vec<Symbol> = grammar.non_terminals.iter().copied().collect();

        let term_ids: HashMap<Symbol, u16> = terminals
            .iter()
            .enumerate()
            .map(|(i, s)| (*s, i as u16))
            .collect();
        let nt_ids: HashMap<Symbol, u16> = nonterminals
            .iter()
            .enumerate()
            .map(|(i, s)| (*s, i as u16))
            .collect();
        let prod_ids: HashMap<Production, u16> = grammar
            .productions
            .iter()
            .cloned()
            .enumerate()
            .map(|(i, p)| (p, i as u16))
            .collect();

        let n_terminals = terminals.len() as u16;
        let n_nonterminals = nonterminals.len() as u16;
        let n_prods = grammar.productions.len();
        let n_states = lalr
            .table
            .keys()
            .map(|(state, _)| *state)
            .max()
            .unwrap_or(lalr.initial_state)
            + 1;

        let mut action = vec![Action::Error; n_states * n_terminals as usize];
        let mut goto = vec![u16::MAX; n_states * n_nonterminals as usize];

        for ((state, symbol), act) in &lalr.table {
            let state = *state;
            match act {
                LALRAction::Shift(next) => {
                    let term = term_ids[symbol] as usize;
                    action[state * n_terminals as usize + term] = Action::Shift(*next as u16);
                }
                LALRAction::Reduce(prod) => {
                    let term = term_ids[symbol] as usize;
                    let prod = prod_ids[prod];
                    action[state * n_terminals as usize + term] = Action::Reduce(prod);
                }
                LALRAction::Accept => {
                    let term = term_ids[symbol] as usize;
                    action[state * n_terminals as usize + term] = Action::Accept;
                }
                LALRAction::Goto(next) => {
                    let nt = nt_ids[symbol] as usize;
                    goto[state * n_nonterminals as usize + nt] = *next as u16;
                }
            }
        }

        let prod_lhs: Vec<u16> = grammar
            .productions
            .iter()
            .map(|p| nt_ids[&p.left])
            .collect();
        let prod_rhs_len: Vec<u16> = grammar
            .productions
            .iter()
            .map(|p| p.right.len() as u16)
            .collect();

        debug_assert_eq!(prod_lhs.len(), n_prods);
        debug_assert_eq!(prod_rhs_len.len(), n_prods);

        let prod_rhs: Vec<Vec<String>> = grammar
            .productions
            .iter()
            .map(|production| production.right.iter().map(symbol_name).collect())
            .collect();

        debug_assert_eq!(prod_rhs.len(), n_prods);

        TableData {
            initial_state: lalr.initial_state as u16,
            n_terminals,
            n_nonterminals,
            action,
            goto,
            prod_lhs,
            prod_rhs_len,
            prod_rhs,
            terminal_tags: terminals.iter().map(symbol_name).collect(),
            nonterminal_names: nonterminals.iter().map(symbol_name).collect(),
        }
    }

    pub fn to_rust_source(&self, crate_path: &str) -> String {
        let mut out = String::new();

        out.push_str(&format!("use {crate_path}::{{Action, Table}};\n\n"));
        out.push_str("pub static TABLE: Table = Table {\n");
        writeln!(out, "    initial_state: {},", self.initial_state).unwrap();
        writeln!(out, "    n_terminals: {},", self.n_terminals).unwrap();
        writeln!(out, "    n_nonterminals: {},", self.n_nonterminals).unwrap();

        out.push_str("    action: &[\n");
        for (i, action) in self.action.iter().enumerate() {
            if i % 10 == 0 {
                out.push_str("        ");
            }
            out.push_str(&action_source(*action));
            out.push_str(", ");
            if i % 10 == 9 {
                out.push('\n');
            }
        }
        out.push_str("\n    ],\n");

        out.push_str("    goto: &[\n");
        for (i, state) in self.goto.iter().enumerate() {
            if i % 20 == 0 {
                out.push_str("        ");
            }
            write!(out, "{state}, ").unwrap();
            if i % 20 == 19 {
                out.push('\n');
            }
        }
        out.push_str("\n    ],\n");

        writeln!(out, "    prod_lhs: &{:?},", self.prod_lhs).unwrap();
        writeln!(out, "    prod_rhs_len: &{:?},", self.prod_rhs_len).unwrap();

        out.push_str("    prod_rhs: &[\n");
        for rhs in &self.prod_rhs {
            out.push_str("        &[");
            for (i, symbol) in rhs.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write!(out, "{symbol:?}").unwrap();
            }
            out.push_str("],\n");
        }
        out.push_str("    ],\n");

        out.push_str("    terminal_tags: &[");
        for (i, tag) in self.terminal_tags.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            write!(out, "{tag:?}").unwrap();
        }
        out.push_str("],\n");

        out.push_str("    nonterminal_names: &[");
        for (i, name) in self.nonterminal_names.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            write!(out, "{name:?}").unwrap();
        }
        out.push_str("],\n");

        out.push_str("};\n");
        out
    }
}

fn symbol_name(symbol: &Symbol<'_>) -> String {
    match symbol {
        Symbol::Terminal(name) => (*name).to_string(),
        Symbol::NonTerminal(name) => (*name).to_string(),
        Symbol::End => "<END>".to_string(),
        Symbol::Start => "Start".to_string(),
        Symbol::Epsilon => "epsilon".to_string(),
    }
}

fn action_source(action: Action) -> String {
    match action {
        Action::Error => "Action::Error".to_string(),
        Action::Shift(state) => format!("Action::Shift({state})"),
        Action::Reduce(prod) => format!("Action::Reduce({prod})"),
        Action::Accept => "Action::Accept".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        Action, ParseError, ProductionRef, Table, TableData, Token, TreeBuilder, TreeBuilderError,
    };

    #[test]
    fn rust_source_includes_prod_rhs() {
        let data = TableData {
            initial_state: 0,
            n_terminals: 1,
            n_nonterminals: 1,
            action: vec![Action::Error],
            goto: vec![u16::MAX],
            prod_lhs: vec![0],
            prod_rhs_len: vec![1],
            prod_rhs: vec![vec!["S".to_string()]],
            terminal_tags: vec!["a".to_string()],
            nonterminal_names: vec!["Start".to_string()],
        };

        let source = data.to_rust_source("tlajtol");
        assert!(source.contains("prod_rhs"));
        assert!(source.contains("&[\"S\"]"));
    }

    struct StringBuilder;

    impl TreeBuilder for StringBuilder {
        type Tree = String;
        type Node = String;

        fn shift(&mut self, token: &Token) -> Result<Option<Self::Node>, TreeBuilderError> {
            if token.tag == "PUNCT" {
                Ok(None)
            } else {
                Ok(Some(token.tag.clone()))
            }
        }

        fn reduce(
            &mut self,
            production: ProductionRef<'_>,
            children: Vec<Self::Node>,
        ) -> Result<Self::Node, TreeBuilderError> {
            Ok(format!("{}({})", production.lhs, children.join(",")))
        }

        fn finish(self, root: Self::Node) -> Result<Self::Tree, TreeBuilderError> {
            Ok(root)
        }
    }
    static ACTION: &[Action] = &[
        // state 0: on 'a'
        Action::Shift(2),
        Action::Error,
        // state 1: on '<END>'
        Action::Error,
        Action::Accept,
        // state 2: on '<END>'
        Action::Error,
        Action::Reduce(1),
    ];

    static GOTO: &[u16] = &[
        // state 0: Start, S
        u16::MAX,
        1,
        // state 1
        u16::MAX,
        u16::MAX,
        // state 2
        u16::MAX,
        u16::MAX,
    ];

    static PROD_LHS: &[u16] = &[0, 1];
    static PROD_RHS_LEN: &[u16] = &[1, 1];
    static PROD_RHS: &[&[&str]] = &[&["S"], &["a"]];
    static TERMINAL_TAGS: &[&str] = &["a", "<END>"];
    static NONTERMINAL_NAMES: &[&str] = &["Start", "S"];

    #[test]
    fn parses_with_the_new_tree_builder() {
        let table = Table {
            initial_state: 0,
            n_terminals: 2,
            n_nonterminals: 2,
            action: ACTION,
            goto: GOTO,
            prod_lhs: PROD_LHS,
            prod_rhs_len: PROD_RHS_LEN,
            prod_rhs: PROD_RHS,
            terminal_tags: TERMINAL_TAGS,
            nonterminal_names: NONTERMINAL_NAMES,
        };

        let tokens = vec![Token {
            tag: "a".to_string(),
            value: "a".to_string(),
            position: (0, 0),
        }];

        let tree = table.parse_tokens(tokens, (0, 1), StringBuilder).unwrap();

        assert_eq!(tree, "S(a)".to_string());
    }

    static PUNCT_ACTION: &[Action] = &[
        // state 0: on 'PUNCT', 'a', '<END>'
        Action::Shift(2),
        Action::Error,
        Action::Error,
        // state 1
        Action::Error,
        Action::Error,
        Action::Accept,
        // state 2: on 'a'
        Action::Error,
        Action::Shift(3),
        Action::Error,
        // state 3: on '<END>'
        Action::Error,
        Action::Error,
        Action::Reduce(1),
    ];

    static PUNCT_GOTO: &[u16] = &[
        // state 0: Start, S
        u16::MAX,
        1,
        // state 1
        u16::MAX,
        u16::MAX,
        // state 2
        u16::MAX,
        u16::MAX,
        // state 3
        u16::MAX,
        u16::MAX,
    ];

    static PUNCT_PROD_LHS: &[u16] = &[0, 1];
    static PUNCT_PROD_RHS_LEN: &[u16] = &[1, 2];
    static PUNCT_PROD_RHS: &[&[&str]] = &[&["S"], &["PUNCT", "a"]];
    static PUNCT_TERMINAL_TAGS: &[&str] = &["PUNCT", "a", "<END>"];
    static PUNCT_NONTERMINAL_NAMES: &[&str] = &["Start", "S"];

    #[test]
    fn ignored_punctuation_is_removed_from_children() {
        let table = Table {
            initial_state: 0,
            n_terminals: 3,
            n_nonterminals: 2,
            action: PUNCT_ACTION,
            goto: PUNCT_GOTO,
            prod_lhs: PUNCT_PROD_LHS,
            prod_rhs_len: PUNCT_PROD_RHS_LEN,
            prod_rhs: PUNCT_PROD_RHS,
            terminal_tags: PUNCT_TERMINAL_TAGS,
            nonterminal_names: PUNCT_NONTERMINAL_NAMES,
        };

        let tokens = vec![
            Token {
                tag: "PUNCT".to_string(),
                value: ",".to_string(),
                position: (0, 0),
            },
            Token {
                tag: "a".to_string(),
                value: "a".to_string(),
                position: (0, 1),
            },
        ];

        let tree = table.parse_tokens(tokens, (0, 2), StringBuilder).unwrap();

        assert_eq!(tree, "S(a)".to_string());
    }

    struct FailingShiftBuilder;

    impl TreeBuilder for FailingShiftBuilder {
        type Tree = ();
        type Node = ();

        fn shift(&mut self, _token: &Token) -> Result<Option<Self::Node>, TreeBuilderError> {
            Err(TreeBuilderError::shift("bad token"))
        }

        fn reduce(
            &mut self,
            _production: ProductionRef<'_>,
            _children: Vec<Self::Node>,
        ) -> Result<Self::Node, TreeBuilderError> {
            unreachable!("shift should fail first")
        }

        fn finish(self, _root: Self::Node) -> Result<Self::Tree, TreeBuilderError> {
            Ok(())
        }
    }

    struct FailingReduceBuilder;

    impl TreeBuilder for FailingReduceBuilder {
        type Tree = ();
        type Node = ();

        fn shift(&mut self, _token: &Token) -> Result<Option<Self::Node>, TreeBuilderError> {
            Ok(Some(()))
        }

        fn reduce(
            &mut self,
            _production: ProductionRef<'_>,
            _children: Vec<Self::Node>,
        ) -> Result<Self::Node, TreeBuilderError> {
            Err(TreeBuilderError::reduce("bad reduction"))
        }

        fn finish(self, _root: Self::Node) -> Result<Self::Tree, TreeBuilderError> {
            Ok(())
        }
    }

    fn single_char_table() -> Table {
        Table {
            initial_state: 0,
            n_terminals: 2,
            n_nonterminals: 2,
            action: ACTION,
            goto: GOTO,
            prod_lhs: PROD_LHS,
            prod_rhs_len: PROD_RHS_LEN,
            prod_rhs: PROD_RHS,
            terminal_tags: TERMINAL_TAGS,
            nonterminal_names: NONTERMINAL_NAMES,
        }
    }

    #[test]
    fn builder_shift_error_keeps_token_position() {
        let tokens = vec![Token {
            tag: "a".to_string(),
            value: "a".to_string(),
            position: (2, 7),
        }];

        let error = single_char_table()
            .parse_tokens(tokens, (3, 0), FailingShiftBuilder)
            .unwrap_err();

        match error {
            ParseError::BuilderError { token, error } => {
                assert_eq!(token.position, (2, 7));
                assert_eq!(error.to_string(), "shift failed: bad token");
            }
            other => panic!("expected BuilderError, got {other:?}"),
        }
    }

    #[test]
    fn builder_reduce_error_keeps_lookahead_position() {
        let tokens = vec![Token {
            tag: "a".to_string(),
            value: "a".to_string(),
            position: (0, 0),
        }];

        let error = single_char_table()
            .parse_tokens(tokens, (4, 2), FailingReduceBuilder)
            .unwrap_err();

        match error {
            ParseError::BuilderError { token, error } => {
                assert_eq!(token.tag, "<END>");
                assert_eq!(token.position, (4, 2));
                assert_eq!(error.to_string(), "reduce failed: bad reduction");
            }
            other => panic!("expected BuilderError, got {other:?}"),
        }
    }
}
