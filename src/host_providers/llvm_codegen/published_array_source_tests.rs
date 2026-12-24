//! Natural-source cutover witnesses; no manual MIR or dummy selection Call.
use super::*;
use crate::mir::{ConstructionTarget, MirCompiler, MirInstruction, NormalCompileRequestV1};

#[test]
#[ignore = "requires selected C FFI and release kernel"]
fn intrinsic_array_untyped_source_exe_and_linked_object() {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
            for (case, source, allocations, writes) in [
                ("empty", "local a = []\n30", 1, 0),
                ("populated", "local a = [10, 20]\n30", 1, 2),
                ("nested", "local a = [[10], [20]]\n30", 3, 4),
                (
                    "shadow",
                    "box ArrayBox { birth() {} }\nlocal a = []\n30",
                    1,
                    0,
                ),
                (
                    "generic-shadow",
                    "box ArrayBox<T> { birth() {} }\nlocal a = []\n30",
                    1,
                    0,
                ),
            ] {
                use crate::runner::modes::common_util::normal_callable::{
                    materialize_normal_callable_program_v1, NormalCallableMaterializationOutcomeV1,
                };
                let NormalCallableMaterializationOutcomeV1::SourceBacked(source) =
                    materialize_normal_callable_program_v1(
                        source.to_owned(),
                        crate::parser::ParserBuildConfig::default(),
                    )
                    .unwrap()
                else {
                    panic!("source identity required")
                };
                let request = NormalCompileRequestV1::for_mir_mode_callable_source(
                    source,
                    None,
                    Default::default(),
                );
                let result = MirCompiler::with_options(false)
                    .compile_normal(request)
                    .unwrap_or_else(|e| panic!("{case}: {e}"));
                assert!(
                    result.verification_result.is_ok(),
                    "{case}: {:?}",
                    result.verification_result
                );
                let instructions: Vec<_> = result
                    .module
                    .functions
                    .values()
                    .flat_map(|f| f.blocks.values())
                    .flat_map(|b| &b.instructions)
                    .collect();
                assert_eq!(
                    instructions
                        .iter()
                        .filter(|i| matches!(
                            i,
                            MirInstruction::NewBox {
                                target: ConstructionTarget::IntrinsicArray,
                                ..
                            }
                        ))
                        .count(),
                    allocations,
                    "{case}"
                );
                assert_eq!(
                    instructions
                        .iter()
                        .filter(|i| matches!(i, MirInstruction::ArrayElementWrite { .. }))
                        .count(),
                    writes,
                    "{case}"
                );
                let view =
                    crate::mir::function::PublishedMirBackendView::try_new(&result.module).unwrap();
                let dir = std::env::temp_dir()
                    .join(format!("hako-array-source-{case}-{}", std::process::id()));
                std::fs::create_dir_all(&dir).unwrap();
                let direct = dir.join("direct");
                let object = dir.join("source.o");
                assert!(emit_published_view_exe(
                    &view,
                    direct.to_str().unwrap(),
                    &crate::host_providers::llvm_codegen::RuntimeDirectoryV1::for_test(Some("target/release")),
                    &crate::host_providers::llvm_codegen::HostToolsV1::repository_for_test(),
                    None
                )
                .unwrap());
                compile_published_view_object(&view, object.to_str().unwrap(), None, &crate::host_providers::llvm_codegen::HostToolsV1::repository_for_test()).unwrap();
                let linked = dir.join("linked");
                super::super::link_object_capi_v2(
                    &object,
                    &linked,
                    Path::new("target/release/libnyash_kernel.a"),
                    &crate::host_providers::llvm_codegen::HostToolsV1::repository_for_test(),
                    None,
                )
                .unwrap();
                for exe in [direct, linked] {
                    let out = std::process::Command::new(exe)
                        .env("HAKO_NYRT_PLUGIN_HOST", "off")
                        .output()
                        .unwrap();
                    assert_eq!(
                        out.status.code(),
                        Some(30),
                        "{case}: {}",
                        String::from_utf8_lossy(&out.stderr)
                    );
                }
                std::fs::remove_dir_all(dir).unwrap();
            }
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn intrinsic_and_named_source_construction_stay_distinct() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let source =
        "static box Main { main() { local literal = []\nlocal named = new ArrayBox()\nreturn 30 } }";
    let ast = crate::parser::NyashParser::parse_from_string(source).unwrap();
    let request = NormalCompileRequestV1::for_mir_mode(ast, None, Default::default()).unwrap();
    let result = MirCompiler::with_options(false)
        .compile_normal(request)
        .unwrap();
    let targets: Vec<_> = result
        .module
        .functions
        .values()
        .flat_map(|f| f.blocks.values())
        .flat_map(|b| &b.instructions)
        .filter_map(|i| match i {
            MirInstruction::NewBox { target, .. } => Some(target),
            _ => None,
        })
        .collect();
    assert!(targets.contains(&&ConstructionTarget::IntrinsicArray));
    assert!(targets.contains(&&ConstructionTarget::Named("ArrayBox".into())));
}

#[test]
fn instance_declaration_only_retains_unit_completion() {
    use crate::runner::modes::common_util::normal_callable::{
        materialize_normal_callable_program_v1, NormalCallableMaterializationOutcomeV1,
    };
    let NormalCallableMaterializationOutcomeV1::SourceBacked(source) =
        materialize_normal_callable_program_v1(
            "box Only { birth() {} }",
            crate::parser::ParserBuildConfig::default(),
        )
        .unwrap()
    else {
        panic!("source identity required")
    };
    let request =
        NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default());
    let result = MirCompiler::with_options(false)
        .compile_normal(request)
        .unwrap();
    assert!(result.verification_result.is_ok());
    let root = result.module.functions.get("main").expect("Script root");
    let unit_values: Vec<_> = root
        .blocks
        .values()
        .flat_map(|b| &b.instructions)
        .filter_map(|i| match i {
            MirInstruction::Const {
                dst,
                value: crate::mir::ConstValue::Void,
            } => Some(*dst),
            _ => None,
        })
        .collect();
    assert!(root.blocks.values().flat_map(|b| b.terminator.iter()).any(|i|
        matches!(i, MirInstruction::Return { value: Some(value) } if unit_values.contains(value))));
}
