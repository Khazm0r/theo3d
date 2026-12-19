use super::{Input, detect, plan};
use crate::diagnostic::Diagnostic;
use serde_json::{Value, json};

fn check(p: &str) -> Result<Value, Diagnostic> {
    Ok(plan(p, detect(p)?, None)?.json())
}
fn error(p: &str) -> Value {
    check(p).unwrap_err().render(false)
}

#[test]
fn diagnostics_include_exact_utf8_slices_and_character_columns() {
    for (code, witness, expected) in [
        (
            "v3; größe=2mm; b(größe+1deg)",
            "größe+1deg",
            json!({"at":19,"col":18,"end":31,"err":"type","got":"length + angle","line":1,"need":"compatible operands"}),
        ),
        (
            "# mü\r\nv3;\r\nw=1mm\r\nb(w+2deg)",
            "w+2deg",
            json!({"at":21,"col":3,"end":27,"err":"type","got":"length + angle","line":4,"need":"compatible operands"}),
        ),
        (
            "v3;b(1,width=2)",
            "width",
            json!({"arg":"width","at":7,"col":8,"end":12,"err":"argument","fn":"box","line":1,"why":"duplicate"}),
        ),
        (
            "v3;box(widht=3)",
            "widht",
            json!({"arg":"widht","at":7,"col":8,"end":12,"err":"argument","fn":"box","line":1,"why":"unknown"}),
        ),
        (
            "v3;z=42;z=5;b(z)",
            "z",
            json!({"at":8,"col":9,"end":9,"err":"binding","line":1,"name":"z"}),
        ),
        (
            "v3;@",
            "@",
            json!({"at":3,"col":4,"end":4,"err":"syntax","line":1,"need":"expression"}),
        ),
        (
            "v3;w=1mm/0;b(w)",
            "1mm/0",
            json!({"at":5,"col":6,"end":10,"err":"arithmetic","line":1,"why":"division by zero"}),
        ),
        (
            "v3;w=2mm;box(width=w,height=wrong)",
            "wrong",
            json!({"at":28,"col":29,"end":33,"err":"undefined","line":1,"name":"wrong"}),
        ),
    ] {
        let d = error(code);
        assert_eq!(d, expected, "{code}");
        let at = d["at"].as_u64().unwrap() as usize;
        let end = d["end"].as_u64().unwrap() as usize;
        assert_eq!(&code[at..end], witness);
    }
}

#[test]
fn graph_is_pure_ordered_and_reuses_nodes() {
    let p = "v3; let w=2cm; a=box(width=w,depth=2*w,height=w/2); parts(left=a,right=instance(a,x(5cm)))";
    let g = check(p).unwrap();
    assert_eq!(
        g,
        json!({"v":3,"nodes":[["box",0.02,0.04,0.01],["move",0,0.05,0,0]],"result":[["left",0],["right",1]]})
    );
    assert_eq!(check(&g.to_string()).unwrap(), g);
    let looped = check("v3;pin=b(); repeat(i,3,pin@x(3*i))").unwrap();
    assert_eq!(looped["nodes"].as_array().unwrap().len(), 4);
    assert_eq!(looped["result"], json!([1, 2, 3]));
    assert_eq!(looped["nodes"][3], json!(["move", 0, 6, 0, 0]));
    let graph = check("v3;a=b(2);a-a@x(1)&a+a").unwrap();
    assert_eq!(
        graph["nodes"],
        json!([
            ["box", 2, 2, 2],
            ["move", 0, 1, 0, 0],
            ["intersection", 1, 0],
            ["difference", 0, 2],
            ["union", 3, 0]
        ])
    );
}

#[test]
fn parse_then_type_check_then_budget_before_geometry() {
    // These polygons exceed the pair limit. The earlier type and static
    // budget errors must be reported without generating either surface.
    let p = "v3;a=i(1,6);b=a-a@x(0.1);b+oops";
    assert_eq!(error(p)["err"], "undefined");
    let p = "v3;a=i(1,6);b=a-a@x(0.1);b";
    let d = plan(p, Input::Text, Some(12)).err().unwrap().render(false);
    assert_eq!(d["err"], "budget");
    assert_eq!(d["stage"], "input");
    assert_eq!(d["need"], 163840);
    let p = "v3;a=i(1,6);ignored=a-a@x(0.1);b()";
    assert!(plan(p, Input::Text, Some(12)).unwrap().evaluate().is_ok());
    // A reachable graph with a shared chart is still charged per instance.
    let p = "v3;pin=b();row(pin,3,x(4))";
    assert_eq!(
        plan(p, Input::Text, Some(35)).err().unwrap().render(false)["need"],
        36
    );
    assert!(plan(p, Input::Text, Some(36)).unwrap().evaluate().is_ok());
}

#[test]
fn reject_bad_names_units_arithmetic_and_iteration() {
    for (p, code) in [
        ("v3;read(b())", "function"),
        ("v3;import(1)", "function"),
        ("v3;a=a+1;b(a)", "undefined"),
        ("v3;a=w;w=1;b(a)", "undefined"),
        ("v3;n=1;repeat(n,2,b())", "binding"),
        ("v3;repeat(i,2,b());b(i)", "syntax"),
        ("v3;items=repeat(i,2,b());b(i)", "undefined"),
        ("v3;repeat(i,0,b())", "count"),
        ("v3;row(b(),257,x(2))", "count"),
        ("v3;repeat(i,2.1,b())", "integer"),
        ("v3;c(1,2,8mm)", "type"),
        ("v3;scale(b(),2mm)", "type"),
        ("v3;b()@[3cm,0,1rad]", "type"),
        ("v3;r(b(),[1mm,0,0])", "type"),
        ("v3;b(2mm+2)", "type"),
        ("v3;b(2mm*3mm)", "type"),
        ("v3;b(1in)", "unit"),
        ("v3;b(1e-500)", "syntax"),
        ("v3;b(1e-240*1e-240)", "arithmetic"),
        ("v3;b(1e308*1000)", "arithmetic"),
        ("v3;b(1e)", "syntax"),
        ("v3;b(width=1,2)", "argument"),
        ("v3;move(b())", "argument"),
        ("v3;c(1,2,3,4)", "argument"),
        ("v3;[b(),1]", "type"),
        ("v3;pick([b()],1)", "index"),
        ("v3;[1,2,3]", "type"),
        ("v3;f(b(),1,1,2)", "edge"),
        ("v3;sc(b(),[1,0,2])", "transform"),
        ("v3;parts(a=b(),a=b())", "duplicate_id"),
        ("v3;u([])", "syntax"),
        ("v3;1+1", "type"),
        ("v4;b()", "version"),
    ] {
        assert_eq!(error(p)["err"], code, "{p}");
    }
}

#[test]
fn full_limits_and_controlled_depth_failures() {
    for p in [
        format!("v3;{}b(){}", "(".repeat(8192), ")".repeat(8192)),
        format!("v3;b({}1)", "-".repeat(8192)),
        format!("v3;b(1{})", "+1".repeat(8192)),
        format!("v3;{}1{}", "x(".repeat(7000), ")".repeat(7000)),
        format!("v3;b({})", "8".repeat(129)),
        format!("v3;{}", ";".repeat(32768)),
        format!("v3;{}b()", " ".repeat(512 * 1024)),
        "v3;pin=b();cut(b(20),row(pin,129,x(3)))".to_owned(),
        "v3;pin=b();repeat(i,256,pick(repeat(j,256,pin),i))".to_owned(),
    ] {
        assert_eq!(error(&p)["err"], "limit", "{}", p.len());
    }
    let code = format!("v3;{}b(){}", "(".repeat(31), ")".repeat(31));
    assert!(check(&code).is_ok());
    assert!(check("v3;row(b(),256,x(3))").is_ok());
}

#[test]
fn wire_graph_rejects_cycles_underflow_unknown_fields_and_wrong_arities() {
    for s in [
        r#"{"v":3,"nodes":[],"result":0}"#,
        r#"{"v":3,"nodes":[["move",0,1,2,3]],"result":0}"#,
        r#"{"v":3,"nodes":[["move",1,1,2,3],["box",1,1,1]],"result":1}"#,
        r#"{"v":3,"nodes":[["box",1,1,1]],"result":1}"#,
        r#"{"v":3,"nodes":[["box",1,1,1]],"result":[]}"#,
        r#"{"v":3,"nodes":[["box",1,1,1]],"result":0,"other":2}"#,
        r#"{"v":3,"nodes":[["box",1,1,1]],"result":0,"result":0}"#,
        r#"{"v":3,"nodes":[["box",1,1,1]],"result":0,"v":3}"#,
        r#"{"v":3,"nodes":[["cone",1,2,1e-500,32]],"result":0}"#,
        r#"{"v":3,"nodes":[["box",1,2,"3"]],"result":0}"#,
        r#"{"v":3,"nodes":[["sphere",1,32,8,2]],"result":0}"#,
        r#"{"v":3,"nodes":[["file","c:/"]],"result":0}"#,
        r#"{"v":3,"nodes":[["box",1,2,3]],"result":[["a",0],["a",0]]}"#,
        r#"{"v":3,"nodes":[["box",1,2,3]],"result":[["bad name",0]]}"#,
    ] {
        assert!(check(s).is_err(), "{s}");
    }
    assert_eq!(
        error(r#"{"v":3,"nodes":[["move",0,1,2,3]],"result":0}"#)["path"],
        "nodes[0]"
    );
}

#[test]
fn graph_limits_are_enforced_before_allocating_large_meshes() {
    let graph = |node: &str, n: usize| {
        format!(
            r#"{{"v":3,"nodes":[{}],"result":0}}"#,
            vec![node; n].join(",")
        )
    };
    let bad = error(&graph("0", 50000));
    assert_eq!(bad["resource"], "nodes");
    assert_eq!(bad["path"], "nodes");
    assert!(check(&graph(r#"["box",1,1,1]"#, 1024)).is_ok());
    let arity = error(&graph(r#"["chamfer",0,1,2,1,1,1]"#, 1));
    assert_eq!(arity["resource"], "node fields");
    let edge = error("v3;split(rotate(b(),45),0,8)");
    assert_eq!(edge["err"], "edge");
    assert_eq!(edge["stage"], "plan");
    assert_eq!(edge["max_exclusive"], 8);
    assert!(check("v3;split(split(b(),0,1),0,8)").is_ok());
    let huge = format!("v3;{}i(1,7){}", "instance(".repeat(15), ")".repeat(15));
    let refused = error(&huge);
    assert_eq!(refused["resource"], "graph triangle work");
    assert_eq!(refused["stage"], "plan");
    // Graph references are acyclic, but expanded cost can grow exponentially.
    let mut graph = json!({"v":3,"nodes":[["box",1,1,1]],"result":100});
    for i in 0..100 {
        graph["nodes"]
            .as_array_mut()
            .unwrap()
            .push(json!(["union", i, i]));
    }
    assert_eq!(error(&graph.to_string())["err"], "limit");
}

#[test]
fn executable_reference_and_all_declared_aliases_agree() {
    let guide = include_str!("../../skills/theo/references/v3.md");
    let mut plans = vec![];
    for (marker, n) in [("```theo\n", 5), ("```json\n", 1)] {
        let mut count = 0;
        for text in guide.split(marker).skip(1) {
            let p = text.split("```").next().unwrap();
            let graph = plan(p, detect(p).unwrap(), None).unwrap();
            plans.push(graph.json());
            let mut glb = Vec::new();
            graph
                .evaluate()
                .unwrap()
                .scene
                .unwrap()
                .write(theo_io::Format::Glb, &mut glb)
                .unwrap();
            assert!(glb.starts_with(b"glTF"));
            count += 1;
        }
        assert_eq!(count, n);
    }
    assert_eq!(plans[0], plans[1]);
    let sample = |name: &str| match name {
        "x" | "y" | "z" => format!("v3;box()@{name}(1)"),
        "move" => format!("v3;{name}(b(),x(1))"),
        "scale" | "rotate" => format!("v3;{name}(b(),2)"),
        "split" => format!("v3;{name}(b(),0,1)"),
        "chamfer" => format!("v3;{name}(b(),0,1,.2)"),
        "instance" => format!("v3;{name}(b())"),
        "row" => format!("v3;{name}(b(),2,x(3))"),
        "ring" => format!("v3;{name}(b(),2)"),
        "repeat" => format!("v3;{name}(i,2,b())"),
        "union" | "intersection" => format!("v3;{name}([b(),b()])"),
        "difference" => format!("v3;{name}(b(),b())"),
        "pick" => format!("v3;{name}([b()],0)"),
        _ => format!("v3;{name}()"),
    };
    let mut names = std::collections::BTreeSet::new();
    for line in super::FUNCTIONS.lines() {
        let mut words = line.split_ascii_whitespace();
        assert_eq!(words.next(), Some("fn"));
        let head = words.next().unwrap();
        let name = head.split('|').next().unwrap();
        let p = sample(name);
        let canonical = check(&p).unwrap();
        for alias in head.split('|') {
            assert!(names.insert(alias));
            let code = p.replacen(&format!("{name}("), &format!("{alias}("), 1);
            assert_eq!(check(&code).unwrap(), canonical, "{code}");
        }
    }
}

#[test]
fn frozen_corpus_has_three_equivalent_inputs_and_unique_corrections() {
    let corpus: Vec<Value> =
        serde_json::from_str(include_str!("../../tools/measure/language.json")).unwrap();
    assert_eq!(corpus.len(), 24);
    for task in corpus {
        let code = task["short"].as_str().unwrap();
        for text in [
            code,
            task["named"].as_str().unwrap(),
            &task["graph"].to_string(),
        ] {
            assert_eq!(check(text).unwrap(), task["graph"], "{}", task["id"]);
        }
        let edit = &task["fault"];
        let key = edit[0].as_str().unwrap();
        let bad = edit[1].as_str().unwrap();
        let text = code.replace(key, bad);
        assert_eq!(text.matches(bad).count(), 1);
        assert_eq!(text.replace(bad, key), code);
        let d = plan(&text, Input::Text, None)
            .and_then(|g| g.evaluate())
            .err()
            .unwrap()
            .render(false);
        assert_eq!(d["err"], edit[2], "{}", task["id"]);
    }
}
