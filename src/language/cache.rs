//! Optional single-request history for stdin sessions. No file I/O and no
//! persistent state after exit. Node identity is a complete operation plus
//! identical predecessors, never a hash or an approximate geometric match.
use super::{
    graph::{Body, Op},
    json::encode_op,
};
use serde_json::{Value, json};
use std::rc::Rc;

struct Entry {
    key: String,
    body: Option<Rc<Body>>,
}

pub(crate) struct Cache {
    max: usize,
    entries: Vec<Entry>,
    triangles: usize,
    hits: usize,
    built: usize,
}
impl Cache {
    pub fn new(max: usize) -> Self {
        Self {
            max,
            entries: vec![],
            triangles: 0,
            hits: 0,
            built: 0,
        }
    }
    pub fn cleared(&self) -> Self {
        Self::new(self.max)
    }
    pub fn stats(&self) -> Value {
        let nodes = self.entries.iter().filter(|e| e.body.is_some()).count();
        json!({"max":self.max,"triangles":self.triangles,"stored":nodes,"hits":self.hits,"built":self.built})
    }
}

// Build the replacement separately. Only the session can commit it, and
// only after the new model has also passed the requested export.
pub(super) struct Pending<'a> {
    prev: &'a Cache,
    same: Vec<bool>,
    pub next: Cache,
}
impl<'a> Pending<'a> {
    pub fn new(prev: &'a Cache) -> Self {
        Self {
            prev,
            same: vec![],
            next: prev.cleared(),
        }
    }

    pub fn lookup(&mut self, op: &Op) -> Option<Rc<Body>> {
        let i = self.same.len();
        // Encoding is lossless for admitted numbers, including signed zero.
        let key = encode_op(op).to_string();
        let same = self.prev.entries.get(i).is_some_and(|p| p.key == key)
            && op.inputs().all(|j| self.same[j]);
        self.same.push(same);
        self.next.entries.push(Entry { key, body: None });
        if same {
            self.prev.entries[i].body.clone()
        } else {
            None
        }
    }

    pub fn retain(&mut self, i: usize, body: &Body, reused: Option<Rc<Body>>) {
        if reused.is_some() {
            self.next.hits += 1;
        } else {
            self.next.built += 1;
        }
        let size = body.set.size().triangles;
        if self.next.triangles + size <= self.next.max {
            self.next.entries[i].body = Some(reused.unwrap_or_else(|| Rc::new(body.clone())));
            self.next.triangles += size;
        }
    }
}
