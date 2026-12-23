//! Scripts whose body the ledger covers.
use super::*;

/// A covered Script ends its body with the value of an Integer tail. A String
/// tail is covered too and dropped: the root holds a frame to Fault with. Any
/// other tail keeps the Script state, which prints by call.
#[test]
fn source_backed_covered_script_returns_its_integer_tail() {
    let _ = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    for (text, covered) in [("print(42)\n7", true), ("print(42)\n\"s\"", true), ("print(42)\n1.5", false)] {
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
    assert!(lower("local a = new ArrayBox()\nprint(a)\n7").is_err());
}

/// Element reads, writes and `if` take the ledger route too, also for the
/// calls nested in a branch.
#[test]
fn source_backed_covered_script_reads_and_writes_its_arrays() {
    let _ = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let rows = |text: &str| {
        let (_, module, _) = session()
            .complete_normal_default_program_root_catalog_lifecycle(
                callable_source(text, ParserBuildConfig::default()),
                CallableMainMaterializationPolicyV1::Omitted,
                NormalRuntimeInputSnapshotV1::empty(),
            )
            .unwrap_or_else(|error| panic!("{text}: {error:?}"))
            .into_parts();
        module.functions.values().flat_map(|function| function.blocks.values())
            .flat_map(|block| block.all_instructions().cloned().collect::<Vec<_>>())
            .collect::<Vec<_>>()
    };
    let body = rows(concat!(
        "local a = [1]\na.set(0, 3)\nlocal v = a.get(0)\n",
        "if a.length() == 1 {\n a.push(2)\n}\nprint(\"v=\" + a.get(1))\nprint(v)\n7",
    ));
    assert!(!body.iter().any(|row| matches!(row, crate::mir::MirInstruction::Call(_))), "{body:?}");
    // A plain rebind with no held Home enters no frame it would not use.
    assert!(!rows("local x = 4\nx = 5").iter()
        .any(|row| matches!(row, crate::mir::MirInstruction::FaultFrameEnter { .. })));
}

/// A text tail with nothing else to check still holds the frame its Fault needs.
#[test]
fn source_backed_covered_script_text_tail_holds_a_fault_frame() {
    let _ = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let frames = |text: &str| {
        let (_, module, _) = session()
            .complete_normal_default_program_root_catalog_lifecycle(
                callable_source(text, ParserBuildConfig::default()),
                CallableMainMaterializationPolicyV1::Omitted,
                NormalRuntimeInputSnapshotV1::empty(),
            )
            .unwrap_or_else(|error| panic!("{text}: {error:?}"))
            .into_parts();
        module.functions.values().flat_map(|function| function.blocks.values())
            .flat_map(|block| block.all_instructions())
            .filter(|row| matches!(row, crate::mir::MirInstruction::FaultFrameEnter { .. }))
            .count()
    };
    assert_eq!(frames("\"s\""), 1);
    assert_eq!(frames("local s = \"s\"\ns"), 1);
    assert_eq!(frames("7"), 0);
}
