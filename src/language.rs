//! Version 3. Text is compiled, JSON is decoded. Only a checked Plan can
//! allocate geometric data. Both paths use the same immutable graph.
mod cache;
pub(crate) use cache::Cache;
mod compile;
mod dimensions;
#[cfg(test)]
mod fuzz;
mod graph;
mod influence;
pub(crate) use influence::Influence;
mod json;
mod literals;
mod migration;
mod signatures;
pub(crate) use literals::{Literal, literals};
mod syntax;
#[cfg(test)]
mod tests;
mod types;
pub(crate) use signatures::SPEC as FUNCTIONS;

use crate::diagnostic::{Diagnostic, Result};
use graph::{Graph, Plan};
use serde::Deserialize;

const MAX_BYTES: usize = 512 * 1024;
const MAX_NODES: usize = 1024;
const MAX_BOOLEANS: usize = 128;
const MAX_DEPTH: usize = 32;
const MAX_EVALUATIONS: usize = 65_536;
const MAX_BINDINGS: usize = 256;
const MAX_TOKENS: usize = 32_768;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Span {
    at: usize,
    end: usize,
    line: usize,
    col: usize,
}

impl Span {
    fn annotate(self, d: Diagnostic) -> Diagnostic {
        d.detail("at", self.at)
            .detail("end", self.end)
            .detail("line", self.line)
            .detail("col", self.col)
    }
    fn through(self, last: Self) -> Self {
        Self {
            end: last.end,
            ..self
        }
    }
    fn error(self, need: &str) -> Diagnostic {
        self.annotate(Diagnostic::syntax(self.at, need))
    }
}

#[derive(Clone, Copy, Debug)]
enum Site {
    Text(Span),
    Node(usize),
    Result,
}
impl Site {
    fn at(self, d: Diagnostic) -> Diagnostic {
        match self {
            Self::Text(span) => span.annotate(d),
            Self::Node(i) => d.detail("path", format!("nodes[{i}]")),
            Self::Result => d.detail("path", "result"),
        }
    }
}

pub enum Input<'a> {
    Compact(&'a str),
    Document,
    Text,
    Graph,
}

pub fn detect(input: &str) -> Result<Input<'_>> {
    #[derive(Deserialize)]
    struct Header {
        v: u32,
    }
    let mut s = input.trim_start();
    if s.starts_with(['{', '[']) {
        return Ok(
            if s.starts_with('{') && serde_json::from_str::<Header>(s).is_ok_and(|h| h.v == 3) {
                Input::Graph
            } else {
                Input::Document
            },
        );
    }
    while s.starts_with('#') {
        s = s.split_once('\n').map_or("", |(_, tail)| tail.trim_start());
    }
    let head = s.split([';', '\n', '#']).next().unwrap_or("").trim_end();
    match head {
        "v3" => Ok(Input::Text),
        "v1" => Ok(Input::Compact(&s[2..])),
        _ if head.starts_with('v')
            && head.len() > 1
            && head[1..].bytes().all(|c| c.is_ascii_digit()) =>
        {
            Err(Diagnostic::new(
                "version",
                serde_json::json!({"need":[1,3]}),
                "expected v1 or v3",
            ))
        }
        _ => Ok(Input::Compact(input)),
    }
}

pub fn plan(input: &str, form: Input<'_>, budget: Option<usize>) -> Result<Plan> {
    if matches!(form, Input::Text) && input.len() > MAX_BYTES {
        return Err(Diagnostic::limit("v3 bytes", MAX_BYTES));
    }
    let graph = match form {
        Input::Text => compile::program(syntax::parse(input)?)?,
        Input::Graph => json::decode(input)?,
        Input::Compact(code) => migration::lower(crate::compact::parse(code)?, budget)?,
        Input::Document => migration::lower(crate::document::parse(input)?, budget)?,
    };
    graph.check(budget)
}
