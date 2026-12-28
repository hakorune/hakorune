//! A `main` without `return` publishes the same Unit root as a bare `return`.

use super::super::NormalCompileRequestV1;
use super::{CompiledEntryRootResultV1, PublishedMirBackendView};
use crate::mir::instruction::{CountedBoxInvokeOperation, InvokeOperation};
use crate::mir::{MirCompiler, MirInstruction, MirModule, ValueId};

const BODIES: [&str; 7] = [
    "",
    "local a = 1",
    "print(\"x\")",
    "local a = [10, 20]",
    // A typed Local writes its number beside a counted Home and owns nothing.
    "local a = [7] local k: i64 = 5 print(k)",
    "local a = [1] local b = [2]",
    "local p = new P(1)",
];

fn request(body: &str, ending: &str, header: &str) -> NormalCompileRequestV1 {
    let boxes = if body.contains("new P") { "box P { birth(x) { } }" } else { "" };
    let source = format!("{boxes} static box Main {{ {header} {{ {body} {ending} }} }}");
    let source = crate::mir::test_support::callable_source(&source, crate::parser::ParserBuildConfig::default());
    NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default())
}

fn releases(module: &MirModule) -> Vec<(String, crate::mir::BasicBlockId, ValueId)> {
    module.functions.iter().flat_map(|(name, function)| function.blocks.iter().filter_map(move |(id, block)| {
        let MirInstruction::Invoke { operation: InvokeOperation::CountedBox(
            CountedBoxInvokeOperation::Release { value, .. }), .. } = block.terminator.as_ref()? else { return None };
        Some((name.clone(), *id, *value))
    })).collect()
}

fn publish(body: &str, ending: &str, header: &str, check: impl FnOnce(&PublishedMirBackendView<'_>)) {
    MirCompiler::with_options(false)
        .compile_normal_with_published(request(body, ending, header), |view, _| -> Result<(), String> {
            assert_eq!(view.issue_lifecycle_physical_abi_input()?.entry().root_result(), CompiledEntryRootResultV1::Unit);
            check(&view);
            Ok(())
        })
        .unwrap_or_else(|error| panic!("{header} {body:?} {ending:?}: {error}"));
}

#[test]
fn falling_main_ends_the_same_homes_as_a_bare_return() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        for header in ["main()", "main(): void"] {
            for body in BODIES {
                let mut explicit = 0;
                publish(body, "return", header, |view| explicit = releases(view.module()).len());
                publish(body, "", header, |view| {
                    assert_eq!(releases(view.module()).len(), explicit, "{header} {body:?}");
                });
            }
        }
    });
}

/// Dropping one End, or ending one Array twice and another never, fails the
/// independent verification of the finished module.
#[test]
fn falling_main_rejects_a_missing_or_repeated_end() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
        publish("local a = [1] local b = [2]", "", "main()", |view| {
            let handoff = view.retained_handoff.expect("original finalized source");
            let verify = |module: &MirModule| crate::mir::verification::MirVerifier::new()
                .verify_module_with_finalized_root(module, Some(handoff));
            verify(view.module()).expect("finished module verifies");
            let ends = releases(view.module());
            assert!(ends.len() >= 2);
            for (name, block, _) in &ends {
                let mut module = view.module().clone();
                let block = module.functions.get_mut(name).unwrap().blocks.get_mut(block).unwrap();
                let Some(MirInstruction::Invoke { normal_landing, .. }) = block.terminator.clone() else { panic!("Invoke End") };
                block.terminator = Some(MirInstruction::Jump { target: normal_landing, edge_args: None });
                let id = block.id;
                assert!(verify(&module).is_err(), "missing End accepted: {name} {id:?}");
            }
            let other = ends.iter().find(|row| row.2 != ends[0].2).expect("two Arrays").clone();
            let mut module = view.module().clone();
            let block = module.functions.get_mut(&other.0).unwrap().blocks.get_mut(&other.1).unwrap();
            let Some(MirInstruction::Invoke { operation: InvokeOperation::CountedBox(
                CountedBoxInvokeOperation::Release { value, .. }), .. }) = block.terminator.as_mut() else { panic!("Invoke End") };
            *value = ends[0].2;
            assert!(verify(&module).is_err(), "repeated End accepted");
        });
    });
}
