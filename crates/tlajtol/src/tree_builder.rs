use core::fmt;

use crate::lexer::Token;

#[derive(Debug, Clone, Copy)]
pub struct ProductionRef<'a> {
    pub lhs: &'a str,
    pub rhs: &'a [&'a str],
}

#[derive(Debug)]
pub enum TreeBuilderError {
    ShiftError(String),
    ReduceError(String),
}

impl fmt::Display for TreeBuilderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ShiftError(message) => write!(f, "shift failed: {message}"),
            Self::ReduceError(message) => write!(f, "reduce failed: {message}"),
        }
    }
}

impl std::error::Error for TreeBuilderError {}

pub trait TreeBuilder {
    type Tree;
    fn shift<'a, 'b>(&'a mut self, token: &'b Token) -> Result<(), TreeBuilderError>;
    fn reduce<'a, 'b>(&'a mut self, left: &str, right_len: usize) -> Result<(), TreeBuilderError>;
    fn to_tree(self) -> Self::Tree;
}

#[derive(Debug)]
pub struct Node {
    value: String,
    children: Vec<Node>,
}

impl Node {
    fn leaf(value: String) -> Self {
        Node {
            value,
            children: Vec::new(),
        }
    }
}

#[derive(Default)]
pub struct BasicTreeBuilder {
    stack: Vec<Node>,
}

impl BasicTreeBuilder {
    pub fn new() -> Self {
        BasicTreeBuilder { stack: Vec::new() }
    }
}

impl TreeBuilder for BasicTreeBuilder {
    type Tree = Node;
    fn shift<'a, 'b>(&'a mut self, token: &'b Token) -> Result<(), TreeBuilderError> {
        self.stack.push(Node::leaf(token.tag.clone()));
        return Ok(());
    }

    fn reduce<'a, 'b>(&'a mut self, left: &str, right_len: usize) -> Result<(), TreeBuilderError> {
        let to_match = right_len;

        let children = self.stack.split_off(self.stack.len() - to_match);

        self.stack.push(Node {
            value: left.to_string(),
            children,
        });
        return Ok(());
    }

    fn to_tree(mut self) -> Node {
        self.stack.pop().unwrap()
    }
}
