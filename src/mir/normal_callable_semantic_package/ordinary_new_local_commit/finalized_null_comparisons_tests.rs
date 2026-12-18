//! A computed Local initializer compared with null fits only through its own
//! finished root: every mutation of that relation is refused.
use crate::mir::{MirFunction, MirInstruction, ValueId};

/// The compared non-null operand and the root it reaches through Copies.
fn compared_root(function: &MirFunction) -> (ValueId, ValueId) {
    let rows: Vec<_> = function.blocks.values().flat_map(|block| block.all_instructions()).cloned().collect();
    let definition = |value: ValueId| rows.iter().find(|row| row.dst_value() == Some(value)).cloned();
    let (lhs, rhs) = rows.iter().find_map(|row| match row {
        MirInstruction::NullCompare { lhs, rhs, .. } => Some((*lhs, *rhs)),
        _ => None,
    }).expect("one NullCompare");
    // The null side is a literal; the read is the Copy of the Local.
    let is_copy = |value| matches!(definition(value), Some(MirInstruction::Copy { .. }));
    let other = if is_copy(lhs) { lhs } else { rhs };
    assert!(is_copy(other) && !is_copy(if other == lhs { rhs } else { lhs }), "one read Copy");
    let mut root = other;
    while let Some(MirInstruction::Copy { src, .. }) = definition(root) {
        root = src;
    }
    assert!(matches!(definition(root), Some(MirInstruction::BinOp { .. })), "computed root");
    (other, root)
}

fn mutate(function: &mut MirFunction, mut edit: impl FnMut(&mut MirInstruction)) {
    for block in function.blocks.values_mut() {
        for row in block.instructions.iter_mut() {
            edit(row);
        }
    }
}

#[test]
fn computed_null_comparison_refuses_foreign_child_swapped_missing_and_constant_roots() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    for (text, other_operator) in [
        ("static box Main { main() { local a = 3 local x = a + 1 local z = 9 - 2 if x == null { return 1 } return z } }", crate::mir::BinaryOp::Sub),
        ("static box Main { main() { local a = 3 local x = a - 1 local z = 9 + 2 if x == null { return 1 } return z } }", crate::mir::BinaryOp::Add),
    ] {
        hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DISABLE", "1", || {
            let source = crate::mir::test_support::callable_source(text, crate::parser::ParserBuildConfig::default());
            let request = crate::mir::NormalCompileRequestV1::for_mir_mode_callable_source(source, None, Default::default())
                .with_ready_to_lifecycle_v1(true);
            let mut checked = 0;
            crate::mir::MirCompiler::with_options(false).compile_normal_with_published(request, |view, verification| {
                assert!(verification.is_ok(), "{text}: {verification:?}");
                let handoff = view.retained_root_source().expect("retained root source");
                let symbol = view.retained_root().expect("root").signature.name.clone();
                handoff.proven_null_comparisons_v1(view.module()).expect("the unchanged module fits");
                let (other, root) = compared_root(&view.module().functions[&symbol]);
                let rows: Vec<_> = view.module().functions[&symbol].blocks.values()
                    .flat_map(|block| block.all_instructions()).cloned().collect();
                let MirInstruction::BinOp { lhs: child, .. } = rows.iter()
                    .find(|row| row.dst_value() == Some(root)).cloned().unwrap() else { unreachable!() };
                // The other initializer's Local Copy, defined before the If.
                let foreign_root = rows.iter().find_map(|row| match row {
                    MirInstruction::BinOp { dst, op, .. } if *op == other_operator && *dst != root => Some(*dst),
                    _ => None,
                }).expect("the other initializer root");
                let foreign = rows.iter().find_map(|row| match row {
                    MirInstruction::Copy { dst, src } if *src == foreign_root => Some(*dst),
                    _ => None,
                }).expect("the other initializer Local Copy");
                for mutation in 0..5 {
                    let mut changed = view.module().clone();
                    let function = changed.functions.get_mut(&symbol).unwrap();
                    match mutation {
                        // Another initializer's result stands in for the read.
                        // The comparison itself stays the same instruction; the
                        // Copy that feeds it now starts from the other value.
                        0 => mutate(function, |row| if let MirInstruction::Copy { dst, src } = row {
                            if *dst == other { *src = foreign }
                        }),
                        // A child of the same expression stands in for it.
                        1 => mutate(function, |row| if let MirInstruction::Copy { dst, src } = row {
                            if *dst == other { *src = child }
                        }),
                        // The root's operands are swapped.
                        2 => mutate(function, |row| if let MirInstruction::BinOp { dst, lhs, rhs, .. } = row {
                            if *dst == root { std::mem::swap(lhs, rhs) }
                        }),
                        // The root is missing from the finished module.
                        3 => for block in function.blocks.values_mut() {
                            block.instructions.retain(|row| row.dst_value() != Some(root));
                        },
                        // A constant replaces the computed root.
                        _ => mutate(function, |row| if row.dst_value() == Some(root) {
                            *row = MirInstruction::Const { dst: root, value: crate::mir::ConstValue::Integer(4) };
                        }),
                    }
                    let error = handoff.proven_null_comparisons_v1(&changed).expect_err(&format!("{text}: mutation {mutation}"));
                    // A foreign value or a child (here the Copy of the
                    // constant 3, which the constant branch alone would have
                    // admitted) reaches the operand rule; a swapped, missing
                    // or constant root is refused by the finished projection.
                    let expected = match mutation {
                        0 | 1 => "null-comparison/non-null-operand",
                        _ => "relation",
                    };
                    assert!(error.contains(expected), "{text}: mutation {mutation}: {error}");
                    checked += 1;
                }
                Ok(())
            }).expect(text);
            assert_eq!(checked, 5, "{text}");
        });
    }
}
