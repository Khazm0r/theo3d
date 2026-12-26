//! What one start of the program leaves for the next: finished parts of the
//! last run of a script, in the cache folder of the user. Tools often start
//! Theo anew for each edit. Everything in here is known by all that it depends
//! on, so an old entry can only save time and never change a result. Whatever
//! cannot be read is made anew, whatever cannot be written is left out.
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use theo_geom::{Print, Vec3};

const MAGIC: &[u8; 8] = b"theokeep";
const TAIL: &str = "keep";
/// Bytes of one script and of all of them together.
const FILE: usize = 96 << 20;
const FOLDER: u64 = 384 << 20;

/// Values as plain bytes. Reading ends with `None` where something is wrong.
pub(crate) trait Keep: Sized {
    fn write(&self, out: &mut Vec<u8>);
    fn read(from: &mut &[u8]) -> Option<Self>;
}
macro_rules! numbers {
    ($($t:ty),*) => {$(
        impl Keep for $t {
            fn write(&self, out: &mut Vec<u8>) {
                out.extend(self.to_le_bytes());
            }
            fn read(from: &mut &[u8]) -> Option<Self> {
                let (head, rest) = from.split_first_chunk()?;
                *from = rest;
                Some(Self::from_le_bytes(*head))
            }
        }
    )*};
}
numbers!(u8, u32, u64, i64, u128, f32, f64);
/// A number that is mostly small, seven bits in each byte.
pub(crate) fn write_small(mut n: u32, out: &mut Vec<u8>) {
    while n > 127 {
        out.push(n as u8 | 128);
        n >>= 7;
    }
    out.push(n as u8);
}
pub(crate) fn read_small(from: &mut &[u8]) -> Option<u32> {
    let mut n = 0;
    for k in 0..5 {
        let b = u8::read(from)?;
        n |= u32::from(b & 127) << (7 * k);
        if b < 128 {
            return Some(n);
        }
    }
    None
}
/// Maps with large entries, on all cores.
pub(crate) fn write_large<K, V>(map: &HashMap<K, V>, out: &mut Vec<u8>)
where
    K: Keep + Ord + Sync,
    V: Keep + Sync,
{
    let mut all: Vec<_> = map.iter().collect();
    all.sort_unstable_by(|a, b| a.0.cmp(b.0));
    let make = |_, (k, v): (&K, &V)| {
        let mut part = vec![];
        k.write(&mut part);
        v.write(&mut part);
        Ok::<_, std::convert::Infallible>(part)
    };
    let parts = theo_geom::try_parts(all.into_iter(), usize::MAX, |_| 1, make)
        .unwrap_or_else(|e| match e {});
    parts.len().write(out);
    for part in parts {
        part.len().write(out);
        out.extend(part);
    }
}
pub(crate) fn read_large<K, V>(from: &mut &[u8]) -> Option<HashMap<K, V>>
where
    K: Keep + Eq + std::hash::Hash + Send,
    V: Keep + Send,
{
    let mut parts = vec![];
    for _ in 0..usize::read(from)? {
        let n = usize::read(from)?;
        let (part, rest) = from.split_at_checked(n)?;
        *from = rest;
        parts.push(part);
    }
    let make = |_, mut part: &[u8]| {
        let entry = <(K, V)>::read(&mut part).ok_or(())?;
        part.is_empty().then_some(entry).ok_or(())
    };
    let all = theo_geom::try_parts(parts.into_iter(), usize::MAX, |_| 1, make).ok()?;
    Some(all.into_iter().collect())
}
impl Keep for usize {
    fn write(&self, out: &mut Vec<u8>) {
        (*self as u64).write(out);
    }
    fn read(from: &mut &[u8]) -> Option<Self> {
        u64::read(from)?.try_into().ok()
    }
}
impl Keep for bool {
    fn write(&self, out: &mut Vec<u8>) {
        out.push(u8::from(*self));
    }
    fn read(from: &mut &[u8]) -> Option<Self> {
        match u8::read(from)? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
}
impl Keep for Vec3 {
    fn write(&self, out: &mut Vec<u8>) {
        self.to_array().write(out);
    }
    fn read(from: &mut &[u8]) -> Option<Self> {
        Keep::read(from).map(Self::from_array)
    }
}
impl<T: Keep, const N: usize> Keep for [T; N] {
    fn write(&self, out: &mut Vec<u8>) {
        self.iter().for_each(|v| v.write(out));
    }
    fn read(from: &mut &[u8]) -> Option<Self> {
        let list: Option<Vec<T>> = (0..N).map(|_| T::read(from)).collect();
        list?.try_into().ok()
    }
}
impl<T: Keep> Keep for Vec<T> {
    fn write(&self, out: &mut Vec<u8>) {
        self.len().write(out);
        self.iter().for_each(|v| v.write(out));
    }
    fn read(from: &mut &[u8]) -> Option<Self> {
        let n = usize::read(from)?;
        // Each entry takes a byte or more, so no wrong length takes memory.
        let mut list = Self::with_capacity(n.min(from.len() / size_of::<T>().max(1)));
        for _ in 0..n {
            list.push(T::read(from)?);
        }
        Some(list)
    }
}
impl<T: Keep> Keep for Option<T> {
    fn write(&self, out: &mut Vec<u8>) {
        self.is_some().write(out);
        self.iter().for_each(|v| v.write(out));
    }
    fn read(from: &mut &[u8]) -> Option<Self> {
        Some(match bool::read(from)? {
            true => Some(T::read(from)?),
            false => None,
        })
    }
}
impl<A: Keep, B: Keep> Keep for (A, B) {
    fn write(&self, out: &mut Vec<u8>) {
        self.0.write(out);
        self.1.write(out);
    }
    fn read(from: &mut &[u8]) -> Option<Self> {
        Some((A::read(from)?, B::read(from)?))
    }
}
impl<K: Keep + Ord + std::hash::Hash, V: Keep> Keep for HashMap<K, V> {
    fn write(&self, out: &mut Vec<u8>) {
        let mut all: Vec<_> = self.iter().collect();
        all.sort_unstable_by(|a, b| a.0.cmp(b.0));
        all.len().write(out);
        for (k, v) in all {
            k.write(out);
            v.write(out);
        }
    }
    fn read(from: &mut &[u8]) -> Option<Self> {
        Some(Vec::<(K, V)>::read(from)?.into_iter().collect())
    }
}

fn check(body: &[u8]) -> u128 {
    let mut print = Print::default();
    print.bytes(body);
    print.finish()
}
/// Another version of the program may count differently.
fn version() -> u128 {
    let mut print = Print::default();
    print.text(env!("CARGO_PKG_VERSION"));
    print.text(env!("THEO_SOURCE_ID"));
    print.text(std::env::consts::ARCH);
    print.text(std::env::consts::OS);
    print.finish()
}

/// `THEO_CACHE` names another folder, or `off` for none.
fn folder() -> Option<PathBuf> {
    if let Some(own) = std::env::var_os("THEO_CACHE") {
        return (!own.is_empty() && own != "off").then(|| own.into());
    }
    let var = |name| {
        let path = PathBuf::from(std::env::var_os(name)?);
        path.is_absolute().then_some(path)
    };
    let base = if cfg!(windows) {
        var("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Caches"))
    } else {
        var("XDG_CACHE_HOME").or_else(|| var("HOME").map(|h| h.join(".cache")))
    };
    Some(base?.join("theo3d"))
}

/// The file of one script.
pub(crate) struct Shelf {
    path: PathBuf,
    /// Fingerprint of what lies in it.
    held: Option<u128>,
}
impl Shelf {
    pub fn new(script: &Path) -> Option<Self> {
        if script == Path::new("-") {
            return None;
        }
        Some(Self::within(&folder()?, &fs::canonicalize(script).ok()?))
    }
    fn within(folder: &Path, script: &Path) -> Self {
        let name = check(script.as_os_str().as_encoded_bytes());
        Self {
            path: folder.join(format!("{name:032x}.{TAIL}")),
            held: None,
        }
    }
    /// What the last run has left, if it is whole and of this version.
    pub fn load(&mut self) -> Option<Vec<u8>> {
        let mut file = File::open(&self.path).ok()?;
        let mut all = vec![];
        (&mut file)
            .take(FILE as u64 + 64)
            .read_to_end(&mut all)
            .ok()?;
        let mut head = &all[..];
        let magic = <[u8; 8]>::read(&mut head)?;
        if magic != *MAGIC || u128::read(&mut head)? != version() {
            return None;
        }
        let sum = u128::read(&mut head)?;
        if sum != check(head) {
            return None;
        }
        self.held = Some(sum);
        let n = all.len() - head.len();
        all.drain(..n);
        Some(all)
    }
    /// Put it in place as a whole. Of two programs the last one stays.
    pub fn save(&mut self, body: &[u8]) {
        let sum = check(body);
        if body.len() > FILE || self.held == Some(sum) {
            return;
        }
        if self.replace(body, sum).is_some() {
            self.held = Some(sum);
        }
    }
    fn replace(&self, body: &[u8], sum: u128) -> Option<()> {
        let folder = self.path.parent()?;
        fs::create_dir_all(folder).ok()?;
        let mut file = tempfile::Builder::new()
            .suffix(&format!(".{TAIL}"))
            .tempfile_in(folder)
            .ok()?;
        let mut head = MAGIC.to_vec();
        version().write(&mut head);
        sum.write(&mut head);
        file.write_all(&head).ok()?;
        file.write_all(body).ok()?;
        file.persist(&self.path).ok()?;
        sweep(folder, FOLDER, &self.path);
        Some(())
    }
}
/// Remove the oldest files until the rest fits. A half file of a program that
/// was stopped is one of them some day.
fn sweep(folder: &Path, most: u64, new: &Path) {
    let Ok(list) = fs::read_dir(folder) else {
        return;
    };
    let mut files: Vec<(SystemTime, u64, PathBuf)> = list
        .filter_map(|e| {
            let e = e.ok()?;
            let path = e.path();
            let data = e.metadata().ok()?;
            let ours = path.extension().is_some_and(|t| t == TAIL) && data.is_file();
            ours.then_some((data.modified().ok()?, data.len(), path))
        })
        .collect();
    files.sort();
    let mut sum: u64 = files.iter().map(|f| f.1).sum();
    for (_, size, path) in files.iter().filter(|f| f.2 != new) {
        if sum <= most {
            break;
        }
        if fs::remove_file(path).is_ok() {
            sum -= size;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn only_whole_files_of_this_version_come_back() {
        let dir = tempfile::tempdir().unwrap();
        let shelf = || Shelf::within(dir.path(), Path::new("village.ths"));
        assert!(shelf().load().is_none());
        let body = b"rooms and things".repeat(40);
        shelf().save(&body);
        assert_eq!(shelf().load().as_deref(), Some(&body[..]));
        assert!(
            Shelf::within(dir.path(), Path::new("b.ths"))
                .load()
                .is_none()
        );
        let path = shelf().path;
        let good = fs::read(&path).unwrap();
        for (at, why) in [(3, "kind"), (12, "version"), (30, "sum"), (70, "body")] {
            let mut bad = good.clone();
            bad[at] ^= 4;
            fs::write(&path, bad).unwrap();
            assert!(shelf().load().is_none(), "{why}");
        }
        fs::write(&path, &good[..good.len() - 9]).unwrap();
        assert!(shelf().load().is_none());
        // The next run repairs it.
        shelf().save(&body);
        assert!(shelf().load().is_some());
    }
    #[test]
    fn values_come_back_and_wrong_lengths_do_not() {
        type All = (HashMap<u128, Vec<Option<f32>>>, ([i64; 2], bool));
        let all: All = (
            HashMap::from([(7, vec![Some(-0.), None]), (1 << 90, vec![])]),
            ([-3, 9], true),
        );
        let mut out = vec![];
        all.write(&mut out);
        assert_eq!(All::read(&mut &out[..]).as_ref(), Some(&all));
        assert!(All::read(&mut &out[..out.len() - 1]).is_none());
        for n in [0, 127, 128, 70_000, u32::MAX] {
            let mut small = vec![];
            write_small(n, &mut small);
            assert_eq!(read_small(&mut &small[..]), Some(n));
        }
        let mut large = vec![];
        write_large(&all.0, &mut large);
        assert_eq!(read_large(&mut &large[..]), Some(all.0));
        assert!(read_large::<u128, bool>(&mut &large[..]).is_none());
        u64::MAX.write(&mut out);
        let end = out.len() - 8;
        assert!(Vec::<u64>::read(&mut &out[end..]).is_none());
    }
    #[test]
    fn the_oldest_files_make_room() {
        let dir = tempfile::tempdir().unwrap();
        for (i, name) in ["a.keep", "b.keep", "c.keep", "mine.txt"]
            .iter()
            .enumerate()
        {
            let path = dir.path().join(name);
            fs::write(&path, [0; 100]).unwrap();
            let time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1000 + i as u64);
            File::options()
                .write(true)
                .open(&path)
                .unwrap()
                .set_modified(time)
                .unwrap();
        }
        sweep(dir.path(), 200, &dir.path().join("a.keep"));
        let left = |n: &str| dir.path().join(n).exists();
        assert!(left("a.keep") && !left("b.keep") && left("c.keep") && left("mine.txt"));
    }
    #[test]
    fn two_programs_at_once_leave_one_whole_file() {
        let dir = tempfile::tempdir().unwrap();
        let bodies = [vec![1u8; 300_000], vec![2u8; 200_000]];
        std::thread::scope(|s| {
            for body in &bodies {
                s.spawn(|| {
                    for _ in 0..20 {
                        let mut shelf = Shelf::within(dir.path(), Path::new("one.ths"));
                        shelf.save(body);
                        if let Some(b) = shelf.load() {
                            assert!(bodies.contains(&b));
                        }
                    }
                });
            }
        });
        let last = Shelf::within(dir.path(), Path::new("one.ths")).load();
        assert!(last.is_some_and(|b| bodies.contains(&b)));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
