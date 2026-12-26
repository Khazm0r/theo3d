//! One picture of a style: a hall, furniture, a cave and every material.
use super::*;
use crate::canvas::{Canvas, PAPER};
use crate::script::{self, catalog};
use theo_render::{Picture, write_rgba};

const TEXT: [u8; 3] = [225, 228, 232];
const GAP: u32 = 8;
const MAIN: [u32; 2] = [848, 566];
const SIDE: [u32; 2] = [408, 279];
const STRIP: [u32; 2] = [1264, 292];

const THINGS: &str = "put table 0,0
put chair 0,-.85 yaw=180
put chair -1.35,.1 yaw=-90
put jug on=table shift=.3,.1
put candle on=table shift=-.25,.1
put bench 0,.95
put chest 1.7,.5 yaw=-25
put barrel 2.1,1.5
put crate -2.1,1.4 yaw=20
put shelf .3,2.3
";
const HALL: &str = "world Sheet seed=7\nquality standard\n";

fn text(own: &Own, body: &str) -> Result<String> {
    let mut out = String::from(HALL);
    own.write("Sheet", &mut out)?;
    out.push_str(body);
    Ok(out)
}

/// Every space and every thing must build in this style.
pub(super) fn check(own: &Own) -> Result<()> {
    let body = format!(
        "hall 10,14,5 style=Sheet\ncave 8,10,4 style=Sheet at=30,0\n{THINGS}put bed 3,3\nput tent -3,-3\nput fence 3,-3"
    );
    let args = script::Args {
        check: true,
        ..Default::default()
    };
    let source = text(own, &body)?.replace("standard", "blockout");
    script::execute(
        &args,
        &Library::default(),
        &source,
        Path::new(""),
        None,
        None,
    )?;
    Ok(())
}

pub(super) fn rows<'a>(
    styles: impl Iterator<Item = (&'a String, &'a Arc<Own>)>,
    needle: &str,
    details: bool,
) -> Result<Value> {
    let mut all = json!({});
    for (name, own) in styles {
        if name.to_ascii_lowercase().contains(needle) {
            all[name] = own.describe(details)?;
        }
    }
    Ok(all)
}

fn plain(name: &str) -> Result<Arc<Own>> {
    let text = format!("style Sheet from={name}");
    let blocks = catalog::scan(&text)?;
    Ok(Arc::new(blocks[0].read()?.1))
}

/// The built-in styles, as they are without any change.
pub(super) fn builtin(find: &str, details: bool) -> Result<Value> {
    let find = find.to_ascii_lowercase();
    let mut value = json!({"ok":true,"v":1});
    for (key, names) in ["halls", "caves"].into_iter().zip(catalog::builtin()) {
        let mut all = Styles::new();
        for name in names {
            let own = plain(&name)?;
            all.insert(name, own);
        }
        value[key] = rows(all.iter(), &find, details)?;
    }
    Ok(value)
}

fn pick(source: &str, name: Option<&str>) -> Result<(String, Arc<Own>)> {
    if catalog::builtin().iter().flatten().any(|s| s == source) {
        if name.is_some() {
            return Err(error("name a style only behind a file"));
        }
        return Ok((source.to_owned(), plain(source)?));
    }
    let path = Path::new(source);
    if !path.is_file() {
        return Err(error(format!(
            "{source:.200} is neither a built-in style nor a file, see theo library list"
        )));
    }
    let all = if path.extension().is_some_and(|e| e == "thlib") {
        Library::file(path, 1)?.0.styles
    } else {
        let text = crate::read_source(None, Some(path))?;
        let mut all = Styles::new();
        for block in catalog::scan(text.trim_start_matches('\u{feff}'))? {
            let (name, own) = block.read()?;
            all.insert(name, Arc::new(own));
        }
        all
    };
    let names: Vec<_> = all.keys().map(String::as_str).collect();
    let found = match name {
        Some(name) => all.get_key_value(name),
        None if all.len() == 1 => all.first_key_value(),
        None => None,
    };
    let (name, own) = found.ok_or_else(|| {
        error(if names.is_empty() {
            "this file has no style".to_owned()
        } else {
            format!("name one of its styles: {}", names.join(", "))
        })
    })?;
    Ok((name.clone(), own.clone()))
}

fn studio(size: [u32; 2], samples: u32) -> String {
    format!(
        "lighting overcast size={},{} samples={samples} mist=0\n",
        size[0], size[1]
    )
}

/// The middle of a label and its text.
type Label = ([f64; 2], String);

/// Balls in two rows. Returns the script and where each label belongs.
fn balls(own: &Own, samples: u32) -> Result<(String, Vec<Label>)> {
    let all = own.swatches()?;
    let across = all.len().div_ceil(2);
    let [w, h] = STRIP.map(f64::from);
    let (step, high) = (1.35_f64, 1.75_f64);
    let tall = (2. * high).max(across as f64 * step * h / w);
    let away = 0.5 * tall / (4_f64.to_radians()).tan();
    let mut out = String::from(
        "world Sheet\nmat Back 4a4d52 rough=.95\nmodel Wall at=0,0\n  box Back 0,1.4,0 60,.1,30\nend\n",
    );
    let mut labels = vec![];
    for (i, (label, settings)) in all.iter().enumerate() {
        let x = ((i % across) as f64 - 0.5 * (across - 1) as f64) * step;
        let z = if i < across { 0.5 } else { -0.5 } * high + 0.12;
        out += &format!(
            "material Ball{i} {settings}\nmodel Show{i} at={x},0,{z}\n  orb Ball{i} 0,0,0 .56,.56,.56 sides=64\nend\n"
        );
        let scale = h / tall;
        labels.push((
            [0.5 * w + x * scale, 0.5 * h - (z - 0.76) * scale],
            label.to_ascii_uppercase(),
        ));
    }
    out += &format!("camera 0,{},0 0,0,0 fov=8\n", -away);
    out += studio(STRIP, samples).trim_end();
    out += " sun=2.6 exposure=.5
";
    Ok((out, labels))
}

pub(super) fn run(
    source: &str,
    name: Option<&str>,
    out: &Path,
    device: &str,
    samples: u32,
) -> Result<Value> {
    if out.exists() {
        return Err(error("the picture exists already, choose a new name"));
    }
    let (name, own) = pick(source, name)?;
    let near = "camera -3.1,-4.1,2.3 .1,.6,.55 fov=46\n";
    let (main, side, things) = if own.rocky() {
        (
            "cave 18,26,9 style=Sheet\n".to_owned(),
            ("CANYON", "canyon 8,40,14 style=Sheet\n"),
            format!("cave 14,14,5 style=Sheet pillars=0 stones=0 drops=6\n{THINGS}{near}"),
        )
    } else {
        (
            "hall 14,24,8 style=Sheet\nrow table 3 -3.6,-5,0 0,3.2,0 yaw=90\nrow bench 3 -2.6,-5,0 0,3.2,0 yaw=90\nput chest 3,-4.5 yaw=-60\nput barrel 3.8,-3\n"
                .to_owned(),
            ("CAVE", "cave 14,18,7 style=Sheet\n"),
            format!("hall 9,9,4 style=Sheet columns=0\n{THINGS}{near}"),
        )
    };
    let (strip, labels) = balls(&own, samples)?;
    let right = GAP + MAIN[0] + GAP;
    let views = [
        (
            if own.rocky() { "CAVE" } else { "HALL" },
            main,
            MAIN,
            [GAP, GAP],
        ),
        (side.0, side.1.to_owned(), SIDE, [right, GAP]),
        ("THINGS", things, SIDE, [right, 2 * GAP + SIDE[1]]),
    ];
    let mut jobs = vec![];
    for (label, body, size, at) in views {
        jobs.push((label, text(&own, &(body + &studio(size, samples)))?, at));
    }
    jobs.push(("", strip, [GAP, 2 * GAP + MAIN[1]]));

    let size = [2 * GAP + STRIP[0], 3 * GAP + MAIN[1] + STRIP[1]];
    let mut canvas = Canvas {
        size,
        pixels: [PAPER[0], PAPER[1], PAPER[2], 255].repeat((size[0] * size[1]) as usize),
    };
    let dir = tempfile::tempdir()?;
    for (i, (label, source, at)) in jobs.iter().enumerate() {
        let to = dir.path().join(i.to_string());
        let args = script::Args::picture(device);
        script::execute(&args, &Library::default(), source, &to, None, None)?;
        paste(
            &mut canvas,
            &crate::concept::open(&to.join("world.png"))?,
            *at,
        );
        if !label.is_empty() {
            let half = 6. * label.len() as f64;
            let x = f64::from(at[0]) + half + 8.;
            canvas.text([x, f64::from(at[1]) + 14.], label, 3, TEXT);
        }
    }
    let [left, top] = [GAP, 2 * GAP + MAIN[1]].map(f64::from);
    for ([x, y], label) in labels {
        canvas.text([left + x, top + y], &label, 2, TEXT);
    }
    let parent = out.parent().filter(|p| !p.as_os_str().is_empty());
    let mut tmp = tempfile::Builder::new()
        .prefix(".theo-")
        .tempfile_in(parent.unwrap_or(Path::new(".")))?;
    write_rgba(canvas.size, &canvas.pixels, &mut tmp)?;
    tmp.persist_noclobber(out).map_err(|e| e.error)?;
    let mut value = own.describe(false)?;
    value = json!({"ok":true,"v":1,"style":name,"about":value.take(),"file":out.to_string_lossy(),"size":size});
    Ok(value)
}

fn paste(canvas: &mut Canvas, picture: &Picture, at: [u32; 2]) {
    let row = 3 * picture.size[0] as usize;
    for (y, line) in picture.rgb.chunks_exact(row).enumerate() {
        let start = (at[1] as usize + y) * canvas.size[0] as usize + at[0] as usize;
        for (x, rgb) in line.chunks_exact(3).enumerate() {
            let to = 4 * (start + x);
            canvas.pixels[to..to + 3].copy_from_slice(rgb);
        }
    }
}
