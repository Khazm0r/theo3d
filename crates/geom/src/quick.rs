//! A short hash for maps of small numbers that are only looked up.
use std::hash::{BuildHasherDefault, Hasher};

/// Whole numbers of a grid need no safe hash, and a search asks for millions.
#[derive(Clone, Default)]
pub struct Mix(u64);
impl Mix {
    fn add(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}
impl Hasher for Mix {
    fn write(&mut self, bytes: &[u8]) {
        let words = bytes.chunks_exact(8);
        let rest = words.remainder();
        words.for_each(|w| self.add(u64::from_le_bytes(w.try_into().unwrap())));
        if !rest.is_empty() {
            let mut last = [0; 8];
            last[..rest.len()].copy_from_slice(rest);
            self.add(u64::from_le_bytes(last));
        }
    }
    fn write_i32(&mut self, n: i32) {
        self.add(u64::from(n as u32));
    }
    fn write_u32(&mut self, n: u32) {
        self.add(u64::from(n));
    }
    fn write_usize(&mut self, n: usize) {
        self.add(n as u64);
    }
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 32
    }
}
/// For a `HashMap` or `HashSet` whose order nobody reads.
pub type Quick = BuildHasherDefault<Mix>;
