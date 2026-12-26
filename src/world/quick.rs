//! A short hash for maps of small numbers that are only looked up.
use std::hash::{BuildHasherDefault, Hasher};

/// Whole numbers of a grid need no safe hash, and a search asks for millions.
#[derive(Default)]
pub(super) struct Mix(u64);
impl Hasher for Mix {
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|b| self.write_i32(i32::from(*b)));
    }
    fn write_i32(&mut self, n: i32) {
        self.0 = (self.0.rotate_left(5) ^ u64::from(n as u32)).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    fn write_usize(&mut self, n: usize) {
        self.write_i32(n as i32);
    }
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 32
    }
}
pub(super) type Quick = BuildHasherDefault<Mix>;
