use super::*;

#[test]
fn mixed_source_reaches_semantic_package_without_compatibility_retry() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        let source = crate::mir::test_support::callable_source(
            "static box Helpers { helper(value: i64): i64 { return value } }\n\
             static box Main { main() { return Helpers.helper(2) } }",
            crate::parser::ParserBuildConfig::default(),
        );
        let result = MirCompiler::with_options(false)
            .compile_normal(NormalCompileRequestV1::for_mir_mode_callable_source(
                source,
                Some("a3-mixed-package.hako"),
                HashMap::new(),
            ))
            .expect("source-backed package handoff");
        let helper = hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::static_box_method(
            "Helpers", "helper", 1,
        );
        assert_eq!(
            result.module.canonical_callable_definition_symbol(&helper),
            Some("Helpers.helper/1")
        );
    });
}
