use serde_json::{Value, json};
use std::hint::black_box;
use std::time::Instant;

pub fn sample<T>(phase: &str, batch: usize, mut op: impl FnMut() -> T) -> Value {
    // Drop the result inside the timed interval, just as in the warm-up.
    for _ in 0..3 {
        for _ in 0..batch {
            black_box(op());
        }
    }
    let raw: Vec<u64> = (0..31)
        .map(|_| {
            let now = Instant::now();
            for _ in 0..batch {
                black_box(op());
            }
            (now.elapsed().as_nanos() / batch as u128) as u64
        })
        .collect();
    let mut sorted = raw.clone();
    sorted.sort_unstable();
    json!({"phase":phase,"batch":batch,"median_ns":sorted[15],"p95_ns":sorted[29],"samples_ns":raw})
}
