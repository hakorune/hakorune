use super::super::build_mir_json_root;
use super::make_function;

#[test]
fn build_mir_json_root_preserves_empty_map_lookup_fusion_key() {
    let mut module = crate::mir::MirModule::new("json_map_lookup_fusion_routes_test".to_string());
    module.add_function(make_function("main", true));

    let root = build_mir_json_root(&module).expect("mir json root");
    assert_eq!(
        root["functions"][0]["metadata"]["map_lookup_fusion_routes"],
        serde_json::json!([])
    );
}
