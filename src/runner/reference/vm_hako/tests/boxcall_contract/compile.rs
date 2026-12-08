use super::super::super::*;

#[test]
fn compile_v0_emits_mir_call_open_with_two_args() {
    let runner = NyashRunner::new(crate::cli::CliConfig::default());
    let source = r#"
static box Main {
  main() {
    local f = new FileBox()
    return f.open("/tmp/phase29y_missing_input.txt", "r")
  }
}
"#;
    let mir_json = compile_source_to_mir_json_v0(&runner, "<inline>", source)
        .expect("compile_source_to_mir_json_v0 should succeed");
    let root: serde_json::Value = serde_json::from_str(&mir_json).expect("valid mir json");
    let inst = root["functions"]
        .as_array()
        .and_then(|funcs| funcs.iter().find(|f| f["name"].as_str() == Some("main")))
        .and_then(|main| main["blocks"].as_array())
        .and_then(|blocks| {
            blocks.iter().find_map(|b| {
                b["instructions"].as_array().and_then(|insts| {
                    insts.iter().find(|inst| {
                        inst["op"].as_str() == Some("mir_call")
                            && inst["mir_call"]["callee"]["type"].as_str() == Some("Method")
                            && inst["mir_call"]["callee"]["name"].as_str() == Some("open")
                    })
                })
            })
        })
        .cloned()
        .expect("main mir_call(open) must exist");
    let args_len = inst["mir_call"]["args"]
        .as_array()
        .map(|a| a.len())
        .unwrap_or(0);
    assert!(args_len >= 2, "unexpected open args shape: {}", inst);
    assert!(
        inst["mir_call"]["callee"]["receiver"].is_number(),
        "open mir_call must carry receiver: {}",
        inst
    );
}
