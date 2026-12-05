use std::collections::BTreeSet;

use tlajtol::{ProductionRef, Token, TreeBuilder, TreeBuilderError};

use crate::decode::{decode_number, decode_string};

use crate::JsonValue;

pub(crate) enum Node {
    Value(JsonValue),
    String(String),
    Number(f64),
    Pair(String, JsonValue),
    Members(Vec<(String, JsonValue)>),
    Elements(Vec<JsonValue>),
}

pub(crate) struct JsonValueBuilder;

impl TreeBuilder for JsonValueBuilder {
    type Tree = JsonValue;

    type Node = Node;

    fn shift(&mut self, token: &Token) -> Result<Option<Self::Node>, TreeBuilderError> {
        let node = match token.tag.as_str() {
            "STRING" => Node::String(decode_string(&token.value).map_err(TreeBuilderError::shift)?),
            "NUMBER" => Node::Number(decode_number(&token.value).map_err(TreeBuilderError::shift)?),
            "TRUE" => Node::Value(JsonValue::Bool(true)),
            "FALSE" => Node::Value(JsonValue::Bool(false)),
            "NULL" => Node::Value(JsonValue::Null),
            _ => return Ok(None),
        };

        Ok(Some(node))
    }

    fn reduce(
        &mut self,
        production: ProductionRef<'_>,
        children: Vec<Self::Node>,
    ) -> Result<Self::Node, TreeBuilderError> {
        let mut iter = children.into_iter();
        let first = iter.next();
        let second = iter.next();
        let third = iter.next();
        match production.lhs {
            "Json_object" => match (first, second) {
                (Some(value), None) => Ok(value),
                _ => Err(reduce_error("Json_object -> Value")),
            },

            "Value" => match (first, second) {
                (Some(Node::String(value)), None) => Ok(Node::Value(JsonValue::String(value))),
                (Some(Node::Number(value)), None) => Ok(Node::Value(JsonValue::Number(value))),
                (Some(Node::Value(value)), None) => Ok(Node::Value(value)),
                _ => Err(reduce_error("Value")),
            },
            "Pair" => match (first, second, third) {
                (Some(Node::String(key)), Some(Node::Value(value)), None) => {
                    Ok(Node::Pair(key, value))
                }
                _ => Err(reduce_error("Pair -> STRING COLON Value")),
            },
            "Members" => match (first, second, third) {
                (Some(Node::Pair(key, value)), None, None) => Ok(Node::Members(vec![(key, value)])),
                (Some(Node::Pair(key, value)), Some(Node::Members(rest)), None) => {
                    let mut members = Vec::with_capacity(rest.len() + 1);
                    members.push((key, value));
                    members.extend(rest);
                    Ok(Node::Members(members))
                }
                _ => Err(reduce_error("Members")),
            },
            "Elements" => match (first, second, third) {
                (Some(Node::Value(value)), None, None) => Ok(Node::Elements(vec![value])),
                (Some(Node::Value(value)), Some(Node::Elements(rest)), None) => {
                    let mut elements = Vec::with_capacity(rest.len() + 1);
                    elements.push(value);
                    elements.extend(rest);
                    Ok(Node::Elements(elements))
                }
                _ => Err(reduce_error("Elements")),
            },
            "Object" => match (first, second) {
                (None, None) => Ok(Node::Value(JsonValue::Object(Vec::new()))),
                (Some(Node::Members(members)), None) => {
                    reject_duplicate_keys(&members)?;
                    Ok(Node::Value(JsonValue::Object(members)))
                }
                _ => Err(reduce_error("Object")),
            },
            "Array" => match (first, second) {
                (None, None) => Ok(Node::Value(JsonValue::Array(Vec::new()))),
                (Some(Node::Elements(elements)), None) => {
                    Ok(Node::Value(JsonValue::Array(elements)))
                }
                _ => Err(reduce_error("Array")),
            },
            other => Err(TreeBuilderError::reduce(format!(
                "unexpected production {other}"
            ))),
        }
    }

    fn finish(self, root: Self::Node) -> Result<Self::Tree, TreeBuilderError> {
        match root {
            Node::Value(value) => Ok(value),
            _ => Err(TreeBuilderError::reduce("root is not a JSON value")),
        }
    }
}

fn reduce_error(production: &str) -> TreeBuilderError {
    TreeBuilderError::reduce(format!("invalid children for {production}"))
}

fn reject_duplicate_keys(members: &[(String, JsonValue)]) -> Result<(), TreeBuilderError> {
    let mut seen = BTreeSet::new();

    for (key, _) in members {
        if !seen.insert(key.as_str()) {
            return Err(TreeBuilderError::reduce(format!(
                "duplicate object key {key:?}"
            )));
        }
    }

    Ok(())
}
