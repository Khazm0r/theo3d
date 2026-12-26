use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};

fn call(args: &[&str], body: &str, expect: i32) -> Value {
    let temp = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_theo"))
        .current_dir(temp.path())
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if !body.is_empty() {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(body.as_bytes())
            .unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(expect),
        "{args:?} {}",
        String::from_utf8_lossy(&out.stdout)
            .chars()
            .take(350)
            .collect::<String>()
    );
    assert_eq!(out.stdout.iter().filter(|&&b| b == b'\n').count(), 1);
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 0);
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn api_version_and_install_check_do_not_need_a_checkout() {
    let info = call(&["info"], "", 0);
    assert_eq!(info["theo"], env!("CARGO_PKG_VERSION"));
    assert_eq!(info["v"], 1);
    assert_eq!(info["kind"], "info");
    assert_eq!(info["limits"]["world"]["instances"], 200_000);
    assert_eq!(info["limits"]["world"]["prototypes"], 2048);
    assert_eq!(info["limits"]["image"]["caustic_photons"], 16_777_216);
    assert!(
        info["transport"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "caustics")
    );
    assert_eq!(info["limits"]["triangles"], theo_geom::MAX_TRIANGLES);
    assert!(info.get("check").is_none());
    let mut tested = call(&["info", "--check"], "", 0);
    let check = tested.as_object_mut().unwrap().remove("check").unwrap();
    assert_eq!(check["ok"], true);
    assert_eq!(check["genus"], 1);
    assert_eq!(check["agent_solved"], true);
    assert_eq!(check["sculpt"], true);
    assert_eq!(check["normal_bake"], true);
    assert_eq!(check["nature"], true);
    assert_eq!(check["meshopt"], true);
    assert_eq!(info["meshopt"]["lossless"], true);
    assert_eq!(info["script_features"]["bounce_guides"], 4);
    assert_eq!(info["normal_bake"]["green"], "+Y");
    assert_eq!(info["brushes"].as_array().unwrap().len(), 8);
    assert_eq!(info["limits"]["sculpt"]["work"], theo_geom::MAX_SCULPT_WORK);
    assert_eq!(check["profile_triangles"], 152);
    assert_eq!(check["optics"], true);
    assert_eq!(check["instanced_mask_pixels"], 512);
    assert_eq!(info, tested);
}

#[test]
fn named_recipe_fields_cannot_accidentally_depend_on_struct_order() {
    for s in [
        r#"[1,42,{"pine":{"height":5,"tiers":5}}]"#,
        r#"{"v":1,"seed":42,"make":{"pine":[5,5,true]}}"#,
        r#"{"v":1,"seed":42,"make":{"grass":[0.5,6,false]}}"#,
        r#"{"v":1,"seed":42,"make":{"building":["gate",4,3.2,0.38]}}"#,
        r#"{"v":1,"seed":42,"make":{"terrain":[[0,0],4,2,1,1,1]}}"#,
        r#"{"v":1,"seed":42,"seed":43,"make":{"rock":{"size":1}}}"#,
        r#"{"v":1,"seed":42,"make":{"oak":{"height":5,"branches":4,"branches":8}}}"#,
    ] {
        let r = call(&["generate", "-", "-o", "new"], s, 2);
        assert_eq!(r["err"], "json");
        assert!(r["line"].as_u64().unwrap() >= 1);
        assert_eq!(r["v"], 1);
    }
}
#[test]
fn world_jobs_reject_positional_nested_records_nulls_and_excess_before_generation() {
    let source = json!({"v":1,"seed":0,"chunk":10,"view":[1,2,3],"far":8,
        "prototypes":[{"id":"a","program":"b"}],"place":[{"id":"a","at":[0,0,0]}]});
    let mut jobs = vec![];
    for (field, val) in [
        ("place", json!([["a", [0, 0, 0], 0, 1, false]])),
        ("ground", Value::Null),
        (
            "ground",
            json!([[0, 0], [1, 1], 4, 2, 1, 1, 0, [], [], false]),
        ),
        ("prototypes", json!([{"id":"a","program":"b","look":[]}])),
        ("prototypes", json!([{"id":"a","program":"b","look":null}])),
        (
            "prototypes",
            json!([{"id":"a","program":"b","lod":[9,8,7,6,5,4,3,2]}]),
        ),
        (
            "prototypes",
            json!([{"id":"a","recipe":[1,0,{"pine":{"height":5,"tiers":5}}]}]),
        ),
        (
            "prototypes",
            json!(vec![json!({"id":"a","program":"b"}); 2049]),
        ),
        (
            "scatter",
            json!([{"id":"a","count":1,"rect":[-1,-1,1,1],"exclude":vec![[0,0,1,1];33]}]),
        ),
    ] {
        let mut j = source.clone();
        j[field] = val;
        jobs.push(j);
    }
    for job in jobs {
        let r = call(&["world", "-", "-o", "new"], &job.to_string(), 2);
        assert_eq!(r["err"], "json", "{r}");
        assert!(r["path"].is_string());
    }
}

#[test]
fn ground_that_cannot_fit_is_rejected_before_tessellation() {
    let job = json!({"v":1,"seed":0,"view":[0,1,5],"chunk":12,"far":25,
        "ground":{"first":[-2,-2],"grid":[16,16],"cells":128,"size":12,"relief":2,"base":1}});
    let r = call(&["world", "-", "-o", "new"], &job.to_string(), 2);
    assert_eq!(r["resource"], "world_triangles");
}
