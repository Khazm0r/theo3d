//! craft.glsl as WGSL. The file keeps to a small part of GLSL, so word by
//! word replacements suffice. The tests parse the result.

/// Host declarations that differ in more than spelling.
const HEAD: &str = "
struct Fields { f:array<vec4f,9> }
struct Craft { slope:vec3f, value:f32, tint:f32, gloss:f32, fill:f32 }
struct Aged { color:vec3f, slope:vec3f, under:vec3f, rough:f32, bare:f32, metal:f32 }
";
const TYPES: [(&str, &str); 9] = [
    ("float", "f32"),
    ("int", "i32"),
    ("uint", "u32"),
    ("vec2", "vec2f"),
    ("vec3", "vec3f"),
    ("vec4", "vec4f"),
    ("Craft", "Craft"),
    ("Aged", "Aged"),
    ("Fields", "Fields"),
];
fn kind(word: &str) -> Option<&'static str> {
    TYPES.iter().find(|t| t.0 == word).map(|t| t.1)
}
/// `vec3 p` as `p:vec3f`.
fn declared(text: &str) -> Option<String> {
    let (word, name) = text.trim().split_once(' ')?;
    Some(format!("{}:{}", name.trim(), kind(word)?))
}
/// Constructors and casts share the names of the types.
fn calls(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            word.push(c);
            continue;
        }
        out.push_str(if c == '(' {
            kind(&word).unwrap_or(&word)
        } else {
            &word
        });
        word.clear();
        out.push(c);
    }
    out + &word
}

pub(super) fn wgsl(source: &str) -> String {
    let mut out = String::from(HEAD);
    for row in source.lines() {
        let text = row.trim_start();
        let first = text
            .split_once(' ')
            .and_then(|(w, rest)| Some((kind(w)?, rest)));
        let line = match first {
            _ if text.starts_with("//") => continue,
            Some((result, rest)) if text.ends_with(") {") => {
                let (name, args) = rest.split_once('(').expect("function head");
                let args: Vec<_> = args
                    .trim_end_matches(") {")
                    .split(',')
                    .filter_map(declared)
                    .collect();
                // Arguments are constant in WGSL. Shadow the one that changes.
                let copy = if name == "ageing" { "\nvar s=s_;" } else { "" };
                let args = args.join(",").replace("s:Aged", "s_:Aged");
                format!("fn {name}({args})->{result}{{{copy}")
            }
            Some((result, rest)) => match rest.split_once('=') {
                Some((name, value)) => {
                    format!("var {}:{result}={}", name.trim(), calls(value))
                }
                None => format!("var {}:{result};", rest.trim_end_matches(';')),
            },
            _ if text.starts_with("for (int ") => {
                let (name, rest) = text["for (int ".len()..].split_once(" = ").expect("loop");
                format!("for (var {name}:i32={rest}")
            }
            _ => calls(text),
        };
        out.push_str(&line);
        out.push('\n');
    }
    out
}
