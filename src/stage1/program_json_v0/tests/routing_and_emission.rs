use super::*;

#[test]
fn source_to_program_json_v0_strict_rejects_script_body_without_static_main() {
    let source = r#"
print(42)
return 0
"#;
    let error = source_to_program_json_v0_strict(source).expect_err("script body should fail-fast");
    assert!(
        error.contains("expected `static box Main { main() { ... } }`")
            || error.contains("parse error (Rust parser, v0 subset):"),
        "unexpected error: {error}"
    );
}

#[test]
fn source_to_program_json_v0_strict_accepts_stage1_cli_env_source() {
    let source = include_str!("../../../../lang/src/runner/stage1_cli_env.hako");
    let json = source_to_program_json_v0_strict(source).expect("program json");
    let value: serde_json::Value = serde_json::from_str(&json).expect("valid json");
    assert_eq!(value["kind"], "Program");
    assert_eq!(value["version"], 0);
}

#[test]
fn source_to_program_json_v0_emits_static_data_plans_for_static_const_table() {
    let source = r#"
static const SIZE_CLASS: u16[] = [8 + 8, 3 * 8, 1 << 5, (40 - 8) | 1]
static box Main {
  main() {
    return 0
  }
}
"#;
    let json = source_to_program_json_v0_strict(source).expect("program json");
    let root: serde_json::Value = serde_json::from_str(&json).expect("valid json");
    let plans = root["static_data_plans"]
        .as_array()
        .expect("static_data_plans array");
    let specs = root["static_table_contract_specs"]
        .as_array()
        .expect("static_table_contract_specs array");

    assert_eq!(plans.len(), 1);
    assert_eq!(plans[0]["source_name"], "SIZE_CLASS");
    assert_eq!(plans[0]["symbol"], ".hako.static.SIZE_CLASS");
    assert_eq!(plans[0]["element"], "u16");
    assert_eq!(plans[0]["align"], 2);
    assert_eq!(plans[0]["linkage"], "private");
    assert_eq!(plans[0]["unnamed_addr"], true);
    assert_eq!(plans[0]["values"], serde_json::json!([16, 24, 32, 33]));
    assert_eq!(specs.len(), 1);
    assert_eq!(specs[0]["declaration_name"], "SIZE_CLASS");
    assert_eq!(specs[0]["element"], "u16");
    assert_eq!(specs[0]["values"], serde_json::json!([16, 24, 32, 33]));
}

#[test]
fn source_to_program_json_v0_strict_rejects_dev_local_alias_sugar() {
    let source = r#"
static box Main {
  main() {
@x = 41
return x + 1
  }
}
"#;
    let error = source_to_program_json_v0_strict(source)
        .expect_err("strict path should reject @local sugar");
    assert!(
        error.contains("parse error (Rust parser, v0 subset):"),
        "unexpected error: {error}"
    );
}
