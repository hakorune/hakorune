use super::normal_default_root_catalog_lifecycle_tests::{callable_source, session};
use crate::mir::builder::{CallableMainMaterializationPolicyV1, NormalRuntimeInputSnapshotV1};
use crate::mir::instruction::{InvokeOperation, MapInvokeOperation};
use crate::mir::{BasicBlockId, MirInstruction, MirModule, ValueId};
use crate::parser::ParserBuildConfig;

/// A `me.` callee that owns two Maps. The callee closes each of them exactly
/// once on the clean chain and keeps closing them on the Fault chains. The
/// artifact validator is consumed by one check, so each check lowers afresh.
fn child_with_two_maps() -> (MirModule, impl FnOnce(&MirModule) -> Result<(), String>) {
    let _ = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let source = callable_source(
        r#"static box Main {
            main() { return me.helper(10) }
            helper(value: i64): i64 {
                local n = %{"b" => value}
                local p = %{"c" => value}
                return value
            }
        }"#,
        ParserBuildConfig::default(),
    );
    let completed = session()
        .complete_normal_default_program_root_catalog_lifecycle(
            source,
            CallableMainMaterializationPolicyV1::Omitted,
            NormalRuntimeInputSnapshotV1::empty(),
        )
        .expect("a me. callee with Map locals lowers through the package route");
    let (_, module, validate) = completed.into_artifact_parts();
    (module, move |module: &MirModule| validate(module).map(|_| ()).map_err(|error| error.to_string()))
}

fn rejects(block: BasicBlockId, edit: impl FnOnce(&mut MirInstruction)) -> bool {
    let (mut module, validate) = child_with_two_maps();
    edit_helper_terminator(&mut module, block, edit);
    validate(&module).is_err()
}

/// Every `MapEnd` of the callee: block, closed Map, normal and Fault landings.
fn helper_ends(module: &MirModule) -> Vec<(BasicBlockId, ValueId, BasicBlockId, BasicBlockId)> {
    let helper = module
        .functions
        .values()
        .find(|function| function.signature.name.contains("helper"))
        .expect("cataloged helper definition");
    let mut ends: Vec<_> = helper
        .blocks
        .iter()
        .filter_map(|(id, block)| match &block.terminator {
            Some(MirInstruction::Invoke {
                operation: InvokeOperation::Map(MapInvokeOperation::End { map }),
                normal_landing,
                fault_landing,
                ..
            }) => Some((*id, *map, *normal_landing, *fault_landing)),
            _ => None,
        })
        .collect();
    ends.sort();
    ends
}

fn edit_helper_terminator(
    module: &mut MirModule,
    block: BasicBlockId,
    edit: impl FnOnce(&mut MirInstruction),
) {
    let helper = module
        .functions
        .values_mut()
        .find(|function| function.signature.name.contains("helper"))
        .expect("cataloged helper definition");
    let terminator = helper.blocks.get_mut(&block).expect("End block").terminator.as_mut();
    edit(terminator.expect("End terminator"));
}

fn set_closed_map(instruction: &mut MirInstruction, replacement: ValueId) {
    let MirInstruction::Invoke {
        operation: InvokeOperation::Map(MapInvokeOperation::End { map }),
        ..
    } = instruction
    else {
        panic!("MapEnd terminator")
    };
    *map = replacement;
}

#[test]
fn child_map_release_drift_rejects_at_artifact_validation() {
    let (original, validate) = child_with_two_maps();
    validate(&original).expect("the unchanged artifact is accepted");
    let ends = helper_ends(&original);
    let mut maps: Vec<_> = ends.iter().map(|(_, map, ..)| *map).collect();
    maps.sort();
    maps.dedup();
    let [first, second] = maps.as_slice() else {
        panic!("the callee closes exactly its two Maps: {maps:?}")
    };
    assert!(ends.len() >= 4, "clean and Fault chains both close: {ends:?}");
    for (block, map, normal, _) in &ends {
        let other = if map == first { *second } else { *first };
        // Another live partner: one Map is closed twice, the other never.
        assert!(
            rejects(*block, |row| set_closed_map(row, other)),
            "double close accepted at {block:?}"
        );
        // A partner which is not a Map at all.
        assert!(
            rejects(*block, |row| set_closed_map(row, ValueId(999))),
            "partner drift accepted at {block:?}"
        );
        // The release is gone: the Map is never closed on this chain.
        let target = *normal;
        assert!(
            rejects(*block, |row| *row = MirInstruction::Jump { target, edge_args: None }),
            "missing close accepted at {block:?}"
        );
    }
}
