//! Deterministic parser/property sweep, independent of geometry execution.
//! Increase THEO_LANG_CASES to extend it, or use THEO_LANG_START to replay.
use super::{Input, plan};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Random(u64);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 32) as usize) % n
    }
    fn pick<'a>(&mut self, values: &'a [&'a str]) -> &'a str {
        values[self.below(values.len())]
    }
}

fn sample(case: u64) -> (String, bool) {
    let mut r = Random(0x2353_98ff_ab9e_63b1 ^ case);
    let atoms = [
        "b", "width", "1e-500", "u", "c", "mm", "0", "2", "let", "@", ".", ";", "#", "\n", "📐",
        "ü", "\u{0}", "repeat", "-", "/", "(", ")", "°", "e-3", "_", "=", "*", "[", "]", "&",
        "1rad", "+", ",", " ", "\r", "{", "}", "\"", "x",
    ];
    let leaf = r.pick(&[
        "b(2mm)",
        "c(1,2,7)",
        "f(b(),0,1,.1)",
        "k()",
        "s(1,8,4)",
        "a()",
        "p()",
        "i()",
        "t()",
    ]);
    let n = 1 + r.below(8);
    let mut text=match case%8 {
        0=>format!("v3;pin={leaf};pin-row(pin@x({n}),{n},y(1))"),
        1=>format!("v3; # Größe\r\nα={n}mm;pin=b(α);repeat(i,{n},r(pin@x(α*i),i*1deg))"),
        2=>format!("v3;let hole=2cm;cap=box(width=hole*{n},height=1mm);cap&({leaf}+c(hole))"),
        3=>format!("v3;parts(a={leaf},b=scale({leaf},[1,{n},-1]))"),
        4=>json!({"v":3,"nodes":[["box",n,1,1],["move",0,n,0,0],["difference",0,1]],"result":2}).to_string(),
        5=>json!({"v":3,"nodes":[["prepare",["cylinder",1,2,n+3],[["rotate",0,0,30],["move",2,0,0]]]],"result":[["piece",0]]}).to_string(),
        _=>{
            let mut s=String::from("v3;");
            for _ in 0..r.below(96){s.push_str(r.pick(&atoms));}
            return (s,false);
        }
    };
    let wire = matches!(case % 8, 4 | 5);
    for _ in 0..r.below(7) {
        let i = r.below(text.chars().count() + 1);
        let at = text.char_indices().nth(i).map_or(text.len(), |(p, _)| p);
        match r.below(5) {
            0 if at < text.len() => {
                text.remove(at);
            }
            1 => text.insert_str(at, r.pick(&atoms)),
            2 => text.insert_str(
                at,
                r.pick(&[
                    "1e600", "00", "1.1", "repeat(", "#\n", "前", "\u{1}", "-0.0",
                ]),
            ),
            3 if at < text.len() => {
                let ch = text[at..].chars().next().unwrap();
                text.insert(at, ch);
            }
            _ => text.truncate(at),
        }
    }
    (text, wire)
}

fn trial(case: u64) -> bool {
    let (p, wire) = sample(case);
    let compile = || {
        plan(&p, if wire { Input::Graph } else { Input::Text }, None)
            .map(|x| x.json())
            .map_err(|d| d.render(false))
    };
    let out = compile();
    assert_eq!(out, compile(), "nondeterministic case {case}: {p:?}");
    match out {
        Ok(v) => {
            let json = v.to_string();
            let reread = plan(&json, Input::Graph, None)
                .unwrap_or_else(|e| panic!("case {case}: {p:?} -> {json} {e:?}"));
            assert_eq!(reread.json(), v, "case {case}: {p:?}");
            true
        }
        Err(d) => {
            assert!(d["err"].is_string(), "case {case}: {p:?} {d}");
            if let (Value::Number(a), Value::Number(b)) = (&d["at"], &d["end"]) {
                let (a, b) = (a.as_u64().unwrap() as usize, b.as_u64().unwrap() as usize);
                assert!(p.get(a..b).is_some(), "case {case}: {p:?} {d}");
                let prefix = &p[..a];
                assert_eq!(
                    d["line"],
                    prefix.bytes().filter(|&b| b == b'\n').count() + 1,
                    "case {case}: {p:?}"
                );
                assert_eq!(
                    d["col"],
                    prefix.rsplit('\n').next().unwrap().chars().count() + 1,
                    "case {case}: {p:?}"
                );
            }
            false
        }
    }
}

#[test]
fn seeded_text_and_graph_mutations() {
    let number = |key, default| {
        std::env::var(key)
            .ok()
            .map_or(default, |s| s.parse::<u64>().unwrap())
    };
    let first = number("THEO_LANG_START", 0);
    let count = number("THEO_LANG_CASES", 8192);
    assert!(count > 0);
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(32)
        .min(count as usize);
    let accepted = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for i in 0..workers {
            let successes = &accepted;
            scope.spawn(move || {
                let mut n = 0;
                for case in (first + i as u64..first + count).step_by(workers) {
                    n += usize::from(trial(case));
                }
                successes.fetch_add(n, Relaxed);
            });
        }
    });
    let accepted = accepted.into_inner();
    println!(
        "cases={count} first={first} accepted={accepted} rejected={} workers={workers}",
        count - accepted as u64
    );
    if first == 0 && count >= 8192 {
        assert!(accepted > 0 && accepted < count as usize);
    }
}

#[test]
fn deeply_nested_legal_and_illegal_programs_fit_the_test_stack() {
    for f in ["instance", "x", "union"] {
        for depth in [15, 30, 31, 32, 33, 256] {
            let code = format!(
                "v3;{}b(){}",
                format!("{f}(").repeat(depth),
                ")".repeat(depth)
            );
            let out = plan(&code, Input::Text, None);
            assert_eq!(out.is_ok(), depth <= 31 && f == "instance", "{f} {depth}");
        }
    }
    let code = format!("v3;{}1{}", "x(".repeat(31), ")".repeat(31));
    assert!(plan(&code, Input::Text, None).is_err());
    let levels = 32768;
    let deep = format!(
        r#"{{"v":3,"nodes":[{}0{}],"result":0}}"#,
        "[".repeat(levels),
        "]".repeat(levels)
    );
    assert!(plan(&deep, Input::Graph, None).is_err());
}
