use super::*;

#[test]
fn verified_loop_after_phi_requires_exact_block_and_predecessor() {
    let (mut function, bindings) = join_fixture(1, true, false);
    function
        .blocks
        .get_mut(&BasicBlockId(0))
        .unwrap()
        .add_instruction(MirInstruction::Const {
            dst: ValueId(2),
            value: ConstValue::Integer(2),
        });
    let MirInstruction::Phi { inputs, .. } = &mut function
        .blocks
        .get_mut(&BasicBlockId(3))
        .unwrap()
        .instructions[0]
    else {
        panic!("fixture PHI missing")
    };
    inputs[0].1 = ValueId(1);
    let sealed_phi = function.blocks[&BasicBlockId(3)].instructions[0].clone();
    let after = std::collections::BTreeMap::from([(
        BasicBlockId(3),
        (vec![sealed_phi].into_boxed_slice(), None),
    )]);
    let boundary = PhysicalBoundary::capture_with_source_loop_roles_v2(
        &function,
        &bindings,
        &[],
        &[],
        &after,
        &[],
        &[],
    )
    .expect("the verified after role admits its exact leading PHI");
    assert!(validate(&boundary, &function, &bindings));

    let wrong_block =
        std::collections::BTreeMap::from([(BasicBlockId(0), after[&BasicBlockId(3)].clone())]);
    let error = PhysicalBoundary::capture_with_source_loop_roles_v2(
        &function,
        &bindings,
        &[],
        &[],
        &wrong_block,
        &[],
        &[],
    )
    .unwrap_err();
    assert!(error.contains("phi-in-recorded-block"), "{error}");

    let mut wrong_input = function.clone();
    let MirInstruction::Phi { inputs, .. } = &mut wrong_input
        .blocks
        .get_mut(&BasicBlockId(3))
        .unwrap()
        .instructions[0]
    else {
        panic!("fixture PHI missing")
    };
    inputs[0].0 = BasicBlockId(1);
    let error = PhysicalBoundary::capture_with_source_loop_roles_v2(
        &wrong_input,
        &bindings,
        &[],
        &[],
        &after,
        &[],
        &[],
    )
    .unwrap_err();
    assert!(error.contains("phi-in-recorded-block"), "{error}");

    let mut wrong_value = function.clone();
    let MirInstruction::Phi { inputs, .. } = &mut wrong_value
        .blocks
        .get_mut(&BasicBlockId(3))
        .unwrap()
        .instructions[0]
    else {
        panic!("fixture PHI missing")
    };
    // Value 2 is already defined in the same predecessor, so CFG and generic
    // SSA checks alone cannot distinguish it from the sealed PHI input.
    inputs[0].1 = ValueId(2);
    let error = PhysicalBoundary::capture_with_source_loop_roles_v2(
        &wrong_value,
        &bindings,
        &[],
        &[],
        &after,
        &[],
        &[],
    )
    .unwrap_err();
    assert!(error.contains("loop-after-phi-prefix-drift"), "{error}");

    let mut wrong_destination = function.clone();
    let MirInstruction::Phi { dst, .. } = &mut wrong_destination
        .blocks
        .get_mut(&BasicBlockId(3))
        .unwrap()
        .instructions[0]
    else {
        panic!("fixture PHI missing")
    };
    *dst = ValueId(7);
    let error = PhysicalBoundary::capture_with_source_loop_roles_v2(
        &wrong_destination,
        &bindings,
        &[],
        &[],
        &after,
        &[],
        &[],
    )
    .unwrap_err();
    assert!(error.contains("loop-after-phi-prefix-drift"), "{error}");
}

#[test]
fn source_phi_role_rejects_extra_predecessor_and_finished_prefix_drift() {
    let (mut function, bindings) = join_fixture(1, true, false);
    let MirInstruction::Phi { inputs, .. } = &mut function
        .blocks
        .get_mut(&BasicBlockId(3))
        .unwrap()
        .instructions[0]
    else {
        unreachable!()
    };
    inputs[0].1 = ValueId(1);
    let prefix = vec![function.blocks[&BasicBlockId(3)].instructions[0].clone()].into_boxed_slice();
    let roles =
        std::collections::BTreeMap::from([(BasicBlockId(3), (prefix, Some(BasicBlockId(0))))]);
    let boundary = PhysicalBoundary::capture_with_source_loop_roles_v2(
        &function,
        &bindings,
        &[],
        &[],
        &roles,
        &[],
        &[],
    )
    .unwrap();
    assert!(validate(&boundary, &function, &bindings));
    let mut changed = function.clone();
    let MirInstruction::Phi { inputs, .. } = &mut changed
        .blocks
        .get_mut(&BasicBlockId(3))
        .unwrap()
        .instructions[0]
    else {
        unreachable!()
    };
    inputs[0].1 = ValueId(2);
    assert!(
        !validate(&boundary, &changed, &bindings),
        "finished PHI sequence must remain pinned"
    );
    let mut missing = function.clone();
    missing
        .blocks
        .get_mut(&BasicBlockId(3))
        .unwrap()
        .instructions
        .remove(0);
    assert!(
        PhysicalBoundary::capture_with_source_loop_roles_v2(
            &missing,
            &bindings,
            &[],
            &[],
            &roles,
            &[],
            &[],
        )
        .is_err(),
        "an empty observed prefix cannot erase a sealed nonempty prefix"
    );
    let mut extra = function.clone();
    let mut predecessor = BasicBlock::new(BasicBlockId(7));
    predecessor.set_terminator(MirInstruction::Jump {
        target: BasicBlockId(3),
        edge_args: None,
    });
    extra.add_block(predecessor);
    let error =
        PhysicalBoundary::capture_with_source_loop_roles_v2(&extra, &bindings, &[], &[], &roles, &[], &[])
            .unwrap_err();
    assert!(
        error.contains("phi-in-recorded-block"),
        "source role cannot degrade into a generic join: {error}"
    );
}

#[test]
fn source_normal_predecessor_role_is_checked_without_phis() {
    let (closed, phis) = crate::mir::builder::emission::closed_loop_without_carriers();
    let [(header, prefix)] = phis.as_slice() else { panic!("only the closed Header"); };
    assert!(prefix.is_empty());
    let roles = BTreeMap::from([(*header, (prefix.clone(), Some(closed.entry_block)))]);
    let bindings = [(*header, closed.blocks[header].terminator.clone().unwrap())];
    let boundary = PhysicalBoundary::capture_with_source_loop_roles_v2(
        &closed, &bindings, &[], &[], &roles, &[], &[],
    ).unwrap();
    let guard = boundary.projected(&closed).unwrap();
    let symbol = closed.signature.name.clone();
    let roots = BTreeMap::from([(symbol.clone(), guard.control_producer_bindings_v1().unwrap()
        .iter().filter_map(|(_, instruction)| instruction.dst_value()).collect())]);
    let mut module = crate::mir::MirModule::new("closed-zero-carriers".into());
    module.functions.insert(symbol.clone(), closed);
    crate::mir::optimizer::MirOptimizer::new().optimize_module_with_required_roots(&mut module, &roots);
    assert!(validate(&boundary, &module.functions[&symbol], &bindings));
    crate::mir::verification::MirVerifier::new_strict().verify_module(&module).unwrap();

    let (function, bindings) = join_fixture(1, false, false);
    let roles = std::collections::BTreeMap::from([(
        BasicBlockId(3),
        (
            Vec::<MirInstruction>::new().into_boxed_slice(),
            Some(BasicBlockId(0)),
        ),
    )]);
    let boundary = PhysicalBoundary::capture_with_source_loop_roles_v2(
        &function,
        &bindings,
        &[],
        &[],
        &roles,
        &[],
        &[],
    )
    .unwrap();
    assert!(validate(&boundary, &function, &bindings));
    let mut changed = function.clone();
    let mut extra = BasicBlock::new(BasicBlockId(7));
    extra.set_terminator(MirInstruction::Jump {
        target: BasicBlockId(3),
        edge_args: None,
    });
    changed.add_block(extra);
    let error = PhysicalBoundary::capture_with_source_loop_roles_v2(
        &changed,
        &bindings,
        &[],
        &[],
        &roles,
        &[],
        &[],
    )
    .unwrap_err();
    assert!(error.contains("phi-in-recorded-block"), "{error}");
}

#[test]
fn two_edges_from_one_block_are_two_predecessors() {
    let (mut function, bindings) = join_fixture(1, false, false);
    function
        .blocks
        .get_mut(&BasicBlockId(0))
        .unwrap()
        .set_terminator(MirInstruction::Branch {
            condition: ValueId(1),
            then_bb: BasicBlockId(3),
            else_bb: BasicBlockId(3),
            then_edge_args: None,
            else_edge_args: None,
        });
    let roles = std::collections::BTreeMap::from([(
        BasicBlockId(3),
        (
            Vec::<MirInstruction>::new().into_boxed_slice(),
            Some(BasicBlockId(0)),
        ),
    )]);
    let error = PhysicalBoundary::capture_with_source_loop_roles_v2(
        &function,
        &bindings,
        &[],
        &[],
        &roles,
        &[],
        &[],
    )
    .unwrap_err();
    assert!(error.contains("phi-in-recorded-block"), "{error}");
}
