//! `main` bodies which the ledger covers.
use super::*;

fn main_of(body: &str) -> String {
    format!("static box Main {{ main() {{ {body} }} }}")
}

/// `main` creates its Arrays on the checked route and ends each held one; a construction the ledger does not hold stays refused.
#[test]
fn source_backed_main_holds_and_ends_its_arrays() {
    let _ = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let lower = |text: &str| {
        session().complete_normal_default_program_root_catalog_lifecycle(
            callable_source(&main_of(text), ParserBuildConfig::default()),
            CallableMainMaterializationPolicyV1::Omitted,
            NormalRuntimeInputSnapshotV1::empty(),
        )
    };
    let (_, module, _) = lower("local a = [1]\nlocal b = new ArrayBox()\nreturn 7")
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
    assert!(lower("local a = new ArrayBox()\nprint(a)\nreturn 7").is_err());
}

/// Element reads, writes and `if` take the ledger route too, also for the
/// calls nested in a branch.
#[test]
fn source_backed_main_reads_and_writes_its_arrays() {
    let _ = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let rows = |text: &str| {
        let (_, module, _) = session()
            .complete_normal_default_program_root_catalog_lifecycle(
                callable_source(&main_of(text), ParserBuildConfig::default()),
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
        "if a.length() == 1 {\n a.push(2)\n}\nprint(\"v=\" + a.get(1))\nprint(v)\nreturn 7",
    ));
    assert!(!body.iter().any(|row| matches!(row, crate::mir::MirInstruction::Call(_))), "{body:?}");
}

/// Both arms return without a normal continuation in the verified root.
pub(super) fn assert_closed_returns() {
    use crate::mir::{MirInstruction, MirType};
    for (program, symbol, expected) in [
        ("static box Main { main() { local n = 1 if n == 1 { return } else { return } } }",
            "main", MirType::Void),
        ("static box Main { main() { local n = 1 if n == 1 { return 3 } else { return 4 } } }",
            "main", MirType::Integer),
        ("static box Main { decide(n: i64): i64 { if n == 1 { return 3 } else { return 4 } } main() { return 0 } }",
            "Main.decide/1", MirType::Integer),
    ] {
        let completed = session().complete_normal_default_program_root_catalog_lifecycle(
            callable_source(program, ParserBuildConfig::default()),
            CallableMainMaterializationPolicyV1::Omitted, NormalRuntimeInputSnapshotV1::empty(),
        ).unwrap();
        let (_, module, validate) = completed.into_artifact_parts();
        validate(&module).expect("both explicit returns must seal");
        let function = &module.functions[symbol];
        assert_eq!(function.signature.return_type, expected);
        assert_eq!(function.blocks.values().filter(|block|
            matches!(block.terminator, Some(MirInstruction::Return { .. }))).count(), 2);
    }
    let birth = "box P { birth() { if 1 == 1 { return } else { return } } } static box Main { main() { local p = new P() print(\"x\") return 0 } }";
    let refused = session().complete_normal_default_program_root_catalog_lifecycle(
        callable_source(birth, ParserBuildConfig::default()),
        CallableMainMaterializationPolicyV1::Omitted, NormalRuntimeInputSnapshotV1::empty(),
    );
    let refused = refused.err().expect("the original birth boundary must refuse");
    let error = refused.error().to_string();
    assert!(error.contains("ordinary-new/local-commit/lexical-call-prior-home-unavailable"), "{error}");
}
