//! Scripts whose body the ledger covers.
use super::*;

/// A covered Script ends its body with the value of an Integer tail; any
/// other tail keeps the Script state, which prints by call.
#[test]
fn source_backed_covered_script_returns_its_integer_tail() {
    let _ = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    for (text, covered) in [("print(42)\n7", true), ("print(42)\n\"s\"", false)] {
        let completed = session()
            .complete_normal_default_program_root_catalog_lifecycle(
                callable_source(text, ParserBuildConfig::default()),
                CallableMainMaterializationPolicyV1::Omitted,
                NormalRuntimeInputSnapshotV1::empty(),
            )
            .expect("Script tail must lower");
        let (_, module, _) = completed.into_parts();
        let rows = module.functions.values().flat_map(|function| function.blocks.values());
        let checked = rows.clone()
            .any(|block| matches!(block.terminator, Some(crate::mir::MirInstruction::Invoke { .. })));
        let calls = rows.flat_map(|block| block.all_instructions())
            .any(|row| matches!(row, crate::mir::MirInstruction::Call(_)));
        assert_eq!((checked, calls), (covered, !covered), "{text}");
    }
}

/// A covered Script creates its Arrays on the checked route and ends each
/// held one; a construction the ledger does not hold stays refused.
#[test]
fn source_backed_covered_script_holds_and_ends_its_arrays() {
    let _ = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let lower = |text: &str| {
        session().complete_normal_default_program_root_catalog_lifecycle(
            callable_source(text, ParserBuildConfig::default()),
            CallableMainMaterializationPolicyV1::Omitted,
            NormalRuntimeInputSnapshotV1::empty(),
        )
    };
    let (_, module, _) = lower("local a = [1]\nlocal b = new ArrayBox()\n7")
        .expect("held Arrays must lower")
        .into_parts();
    let ends = module.functions.values().flat_map(|function| function.blocks.values())
        .filter_map(|block| block.terminator.as_ref())
        .filter(|row| matches!(row, crate::mir::MirInstruction::Invoke {
            operation: crate::mir::instruction::InvokeOperation::CountedBox(_), .. }))
        .count();
    // The normal end releases both; a failed second construction or a failed
    // append releases the first; a failed first release still ends the second.
    assert!(ends >= 3, "{ends}");
    assert!(lower("local a = new ArrayBox()\nlocal b = a\n7").is_err());
}
