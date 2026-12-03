use super::*;

#[test]
fn test_compilation_context_creation() {
    let ctx = CompilationContext::new();
    assert!(ctx.current_static_box.is_none());
    assert!(ctx.user_defined_boxes.is_empty());
}

#[test]
fn test_user_defined_box() {
    let mut ctx = CompilationContext::new();
    assert!(!ctx.user_defined_boxes.contains_key("MyBox"));

    ctx.register_user_box("MyBox".to_string());
    assert!(ctx.user_defined_boxes.contains_key("MyBox"));
}

#[test]
fn test_static_box_mode() {
    let mut builder = super::super::MirBuilder::new();
    assert!(builder.comp_ctx.current_static_box.is_none());

    let error = builder
        .capture_legacy_function_pending_session_v1("Main.method/0", |child| {
            assert_eq!(child.comp_ctx.current_static_box.as_deref(), Some("Main"));
            Err("end static-box fixture without publication".to_owned())
        })
        .err()
        .expect("fixture stops before publication");
    assert!(error.to_string().contains("end static-box fixture without publication"));
    assert_eq!(builder.comp_ctx.current_static_box.as_deref(), None);
}

#[test]
fn test_weak_field_registry() {
    use super::super::instance_box_declaration_metadata::PreparedInstanceBoxDeclarationMetadataV1;

    let mut builder = super::super::MirBuilder::new();
    builder.enter_function_for_test("weak_field_registry/0".to_owned());
    PreparedInstanceBoxDeclarationMetadataV1::prepare(
        "MyBox",
        &crate::ast::BoxMethodInventoryV1::from_legacy_ast_map(HashMap::new()),
        &["weakField".to_owned(), "strongField".to_owned()],
        &["weakField".to_owned()],
    )
    .lower_with_builder_v1(&mut builder)
    .unwrap();
    let weak_fields = &builder.comp_ctx.weak_fields_by_box;
    assert!(weak_fields["MyBox"].contains("weakField"));
    assert!(!weak_fields["MyBox"].contains("strongField"));
    assert!(!weak_fields.contains_key("OtherBox"));
}

#[test]
fn test_property_getter_registry() {
    let mut ctx = CompilationContext::new();

    assert!(ctx.register_property_getter_method("MyBox".to_string(), "__get_computed"));
    assert!(ctx.register_property_getter_method("MyBox".to_string(), "__get_once_cached"));
    assert!(ctx.register_property_getter_method("MyBox".to_string(), "__get_birth_config"));
    assert!(!ctx.register_property_getter_method("MyBox".to_string(), "__compute_birth_config"));

    assert_eq!(
        ctx.property_getter_method_name("MyBox", "computed"),
        Some("__get_computed".to_string())
    );
    assert_eq!(
        ctx.property_getter_method_name("MyBox", "cached"),
        Some("__get_once_cached".to_string())
    );
    assert_eq!(
        ctx.property_getter_method_name("MyBox", "config"),
        Some("__get_birth_config".to_string())
    );
    assert_eq!(ctx.property_getter_method_name("MyBox", "other"), None);
}

#[test]
fn test_field_origin_tracking() {
    let mut builder = super::super::MirBuilder::new();
    let base_id = ValueId::new(10);

    builder.comp_ctx.field_origin_class
        .insert((base_id, "name".to_owned()), "StringBox".to_owned());
    assert_eq!(
        builder.inferred_field_result_class(base_id, "name").as_deref(),
        Some("StringBox")
    );
    assert_eq!(builder.inferred_field_result_class(base_id, "other"), None);
}

fn insert_tail_fixture(builder: &mut super::super::MirBuilder, symbol: &str) {
    let module = builder.current_module.get_or_insert_with(|| crate::mir::MirModule::new("tail_fixture".into()));
    let signature = crate::mir::FunctionSignature {
        name: symbol.into(),
        params: Vec::new(),
        return_type: MirType::Void,
        effects: crate::mir::EffectMask::PURE,
    };
    module.functions.insert(symbol.to_owned(), crate::mir::MirFunction::new(signature, crate::mir::BasicBlockId::new(0)));
}

#[test]
fn test_method_tail_index() {
    let mut builder = super::super::MirBuilder::new();
    insert_tail_fixture(&mut builder, "XmlNode.str/0");
    insert_tail_fixture(&mut builder, "JsonNode.str/0");
    assert_eq!(builder.method_candidates("str", 0), ["JsonNode.str/0", "XmlNode.str/0"]);
}

#[test]
fn test_method_tail_index_rebuild() {
    let mut builder = super::super::MirBuilder::new();
    insert_tail_fixture(&mut builder, "First.run/1");
    assert_eq!(builder.method_candidates("run", 1), ["First.run/1"]);
    assert_eq!(builder.comp_ctx.method_tail_index.source_len, 1);
    assert_eq!(builder.method_candidates("run", 1), ["First.run/1"]);
    insert_tail_fixture(&mut builder, "Second.run/1");
    assert_eq!(builder.method_candidates("run", 1), ["First.run/1", "Second.run/1"]);
    assert_eq!(builder.comp_ctx.method_tail_index.source_len, 2);
}

#[test]
fn clearing_method_tail_index_resets_freshness_witness() {
    let mut builder = super::super::MirBuilder::new();
    insert_tail_fixture(&mut builder, "Old.run/1");
    assert_eq!(builder.method_candidates("run", 1), ["Old.run/1"]);

    builder.comp_ctx.clear_method_tail_index();

    assert_eq!(builder.comp_ctx.method_tail_index.source_len, 0);
    assert!(!builder.comp_ctx.method_tail_index.index.contains_key(".run/1"));
    builder.current_module.as_mut().unwrap().functions.clear();
    insert_tail_fixture(&mut builder, "New.run/1");
    assert_eq!(builder.method_candidates("run", 1), ["New.run/1"]);
}
