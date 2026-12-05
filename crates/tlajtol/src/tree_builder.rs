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

impl TreeBuilderError {
    pub fn shift(message: impl Into<String>) -> Self {
        Self::ShiftError(message.into())
    }

    pub fn reduce(message: impl Into<String>) -> Self {
        Self::ReduceError(message.into())
    }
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
    type Node;

    fn shift<'a, 'b>(
        &'a mut self,
        token: &'b Token,
    ) -> Result<Option<Self::Node>, TreeBuilderError>;
    fn reduce<'a, 'b>(
        &'a mut self,
        production: ProductionRef<'_>,
        children: Vec<Self::Node>,
    ) -> Result<Self::Node, TreeBuilderError>;
    fn finish(self, root: Self::Node) -> Result<Self::Tree, TreeBuilderError>;
}

#[derive(Debug)]
pub struct Node {
    pub symbol: String,
    pub token: Option<Token>,
    pub children: Vec<Node>,
}

#[derive(Default)]
pub struct BasicTreeBuilder;

impl BasicTreeBuilder {
    pub fn new() -> Self {
        Self
    }
}

impl TreeBuilder for BasicTreeBuilder {
    type Tree = Node;
    type Node = Node;

    fn shift<'a, 'b>(
        &'a mut self,
        token: &'b Token,
    ) -> Result<Option<Self::Node>, TreeBuilderError> {
        Ok(Some(Node {
            symbol: token.tag.clone(),
            token: Some(token.clone()),
            children: Vec::new(),
        }))
    }

    fn reduce<'a, 'b>(
        &'a mut self,
        production: ProductionRef<'_>,
        children: Vec<Self::Node>,
    ) -> Result<Self::Node, TreeBuilderError> {
        Ok(Node {
            symbol: production.lhs.to_string(),
            token: None,
            children,
        })
    }

    fn finish(self, root: Self::Node) -> Result<Self::Tree, TreeBuilderError> {
        Ok(root)
    }
}
