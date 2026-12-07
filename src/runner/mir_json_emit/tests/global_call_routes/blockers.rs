use super::*;

#[test]
fn build_mir_json_root_emits_target_shape_child_blocker_for_unknown_child_target() {
    let module = module_with_global_call_fixture(
        "json_global_call_child_blocker_test",
        "Helper.wrapper/0",
        0,
        MirType::String,
        Target::UnknownChild("Helper.pending/0"),
    );
    let root = build_mir_json_root(&module).expect("mir json root");
    let route = &root["functions"][0]["metadata"]["global_call_routes"][0];
    assert_eq!(
        route["target_shape_reason"],
        "generic_string_global_target_shape_unknown"
    );
    assert_eq!(route["target_shape_blocker_symbol"], "Helper.pending/0");
    assert_eq!(
        route["target_shape_blocker_reason"],
        "generic_string_no_string_surface"
    );

    let plan = &root["functions"][0]["metadata"]["lowering_plan"][0];
    assert_eq!(
        plan["target_shape_reason"],
        "generic_string_global_target_shape_unknown"
    );
    assert_eq!(plan["target_shape_blocker_symbol"], "Helper.pending/0");
    assert_eq!(
        plan["target_shape_blocker_reason"],
        "generic_string_no_string_surface"
    );
}
