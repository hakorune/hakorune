//! Same-frame provenance and consumer handoff failure boundaries.
use super::*;
use crate::mir::builder::function_state_transaction::{
    FunctionOwnedStateTransactionV1, FunctionStateCaptureModeV1,
};
use crate::mir::builder::MirBuilder;

fn fixture() -> (MirBuilder, ValueId) {
    let mut builder = MirBuilder::new();
    builder.enter_function_for_test("correspondence/0".into());
    let value = crate::mir::builder::emission::constant::emit_integer(&mut builder, 7).unwrap();
    (builder, value)
}

#[test]
fn derived_coverage_rejects_missing_observation_without_losing_source_loan() {
    let (mut builder, left) = fixture();
    let original = OriginalScalarAppendV1::fixture_for_correspondence_test(&mut builder, left);
    let value = original.original().1.dst_value().unwrap();
    let function = builder.function_state.current_function.as_ref().unwrap();
    builder
        .function_state
        .local_ssa_correspondence
        .install_scalar_original(function, original)
        .unwrap();
    // Force the existing writer into another block, rather than exercising
    // an identity/cache loan that correctly creates no new observation.
    let block = builder.core_ctx.next_block();
    let source_block = builder.function_state.current_block.unwrap();
    builder
        .function_state
        .current_function
        .as_mut()
        .unwrap()
        .blocks
        .get_mut(&source_block)
        .unwrap()
        .set_terminator(MirInstruction::Jump {
            target: block,
            edge_args: None,
        });
    builder.start_new_block(block).unwrap();
    let (derived, _) = super::super::checked_scalar_arg(&mut builder, value).unwrap();
    assert!(builder
        .function_state
        .current_function
        .as_ref()
        .unwrap()
        .blocks[&block]
        .instructions
        .iter()
        .any(|row| matches!(row, MirInstruction::Copy { dst, src }
            if *dst == derived && *src == value)));
    let index = &mut builder.function_state.local_ssa_correspondence;
    let targets = BTreeSet::from([derived]);
    index.validate_scalar_consumer_coverage(&targets).unwrap();
    assert!(index
        .validate_scalar_consumer_coverage(&BTreeSet::new())
        .is_err());
    index.scalar_appends.remove(&derived).unwrap();
    assert!(index.scalar_source_for(derived).is_some());
    assert!(index
        .validate_scalar_consumer_coverage(&targets)
        .unwrap_err()
        .contains("scalar-consumer-coverage"));
}

#[test]
fn ordinary_arithmetic_propagates_selected_reentry_failure_before_consumer_append() {
    let (mut builder, left) = fixture();
    let original = OriginalScalarAppendV1::fixture_for_correspondence_test(&mut builder, left);
    // Both flags expose the competing generic undefined-value diagnostic.
    // Share the existing process-state lock with the sibling mutation test.
    let _config = hakorune_runtime::test_support::ScopedTestConfig::apply(&[
        ("HAKO_JOINIR_STRICT", Some("1")),
        ("HAKO_JOINIR_PLANNER_REQUIRED", Some("1")),
    ]);
    let value = original.original().1.dst_value().unwrap();
    let function = builder.function_state.current_function.as_ref().unwrap();
    builder
        .function_state
        .local_ssa_correspondence
        .install_scalar_original(function, original)
        .unwrap();
    for block in builder
        .function_state
        .current_function
        .as_mut()
        .unwrap()
        .blocks
        .values_mut()
    {
        block
            .instructions
            .retain(|row| row.dst_value() != Some(value));
    }
    let block = builder.core_ctx.next_block();
    builder.start_new_block(block).unwrap();
    let error = builder
        .build_binary_op_from_values_recorded(crate::ast::BinaryOperator::Add, value, left)
        .unwrap_err();
    assert!(
        error.contains("local-ssa-correspondence") || error.contains("scalar-original"),
        "unexpected refusal before the selected reentry check: {error}"
    );
    assert!(!builder
        .instructions_for_test()
        .iter()
        .any(|row| matches!(
            row,
            MirInstruction::BinOp {
                op: crate::mir::BinaryOp::Add,
                ..
            }
        )));
    assert!(builder
        .function_state
        .local_ssa_correspondence
        .scalar_observations()
        .next()
        .is_none());
}

#[test]
fn cache_and_identity_keep_exact_index_membership_and_detect_mutation() {
    let (mut builder, raw) = fixture();
    let (returned, relation) = super::super::checked_scalar_arg(&mut builder, raw).unwrap();
    let (cached, cached_relation) = super::super::checked_scalar_arg(&mut builder, raw).unwrap();
    assert_eq!(returned, cached);
    assert!(Rc::ptr_eq(&relation, &cached_relation));
    let (_, identity) = super::super::checked_scalar_arg(&mut builder, returned).unwrap();
    let (_, same_identity) = super::super::checked_scalar_arg(&mut builder, returned).unwrap();
    assert!(Rc::ptr_eq(&identity, &same_identity));
    builder
        .function_state
        .local_ssa_correspondence
        .require_member(&identity)
        .unwrap();
    let (mut foreign, foreign_raw) = fixture();
    let (_, foreign_relation) =
        super::super::checked_scalar_arg(&mut foreign, foreign_raw).unwrap();
    assert_eq!(relation.values(), foreign_relation.values());
    assert!(builder
        .function_state
        .local_ssa_correspondence
        .require_member(&foreign_relation)
        .unwrap_err()
        .contains("foreign-index"));
    let mut changed = builder
        .function_state
        .current_function
        .as_ref()
        .unwrap()
        .clone();
    for block in changed.blocks.values_mut() {
        for row in &mut block.instructions {
            if let MirInstruction::Const { dst, value } = row {
                if *dst == returned {
                    *value = crate::mir::ConstValue::Integer(8);
                }
            }
        }
    }
    let producer = if returned == raw { "original-producer" } else { "materialized-producer" };
    assert!(relation.verify(&changed).unwrap_err().contains(producer));

    // The same LocalSSA writer must retain ordered Compare children through
    // the pin Copy used by short-circuit conditions, and reject later edits.
    for op in [crate::mir::CompareOp::Eq, crate::mir::CompareOp::Lt] {
        let (mut builder, lhs) = fixture();
        let rhs = crate::mir::builder::emission::constant::emit_integer(&mut builder, 9).unwrap();
        let original = builder.next_value_id();
        builder.emit_instruction(MirInstruction::Compare { dst: original, op, lhs, rhs }).unwrap();
        let pinned = builder.pin_to_slot(original, "condition").unwrap();
        let returned = super::super::try_cond(&mut builder, pinned).unwrap();
        let function = builder.function_state.current_function.as_ref().unwrap();
        let relation = builder.function_state.local_ssa_correspondence.loan(function, pinned, returned)
            .expect("same writer retains Compare under pin Copy");
        relation.verify(function).unwrap();
        let Step::Append(children) = &relation.step else { panic!("Copy append required") };
        let Definition::Instruction(compare) = &children[0].source else { panic!("original Compare required") };
        for change_op in [false, true] {
            let mut changed = function.clone();
            let block = changed.blocks.get_mut(&compare.0).unwrap();
            let row = block.instructions.iter_mut().find(|row| **row == compare.1).unwrap();
            let MirInstruction::Compare { op, lhs, rhs, .. } = row else { panic!("Compare required") };
            if change_op { *op = crate::mir::CompareOp::Ne; } else { std::mem::swap(lhs, rhs); }
            assert!(relation.verify(&changed).is_err(), "changed Compare must reject");
        }
        // A cross-block condition reads the original Compare through a Copy.
        let (mut builder, lhs) = fixture();
        let rhs = crate::mir::builder::emission::constant::emit_integer(&mut builder, 9).unwrap();
        let original = builder.next_value_id();
        builder.emit_instruction(MirInstruction::Compare { dst: original, op, lhs, rhs }).unwrap();
        let next = builder.core_ctx.next_block();
        crate::mir::builder::emission::branch::emit_jump(&mut builder, next).unwrap();
        builder.start_new_block(next).unwrap();
        let copied = super::super::try_cond(&mut builder, original).unwrap();
        let function = builder.function_state.current_function.as_ref().unwrap();
        assert!(matches!(function.blocks[&next].instructions.as_slice(),
            [MirInstruction::Copy { dst, src }] if *dst == copied && *src == original));
        let copy = builder.function_state.local_ssa_correspondence.loan(function, original, copied).unwrap();
        copy.verify(function).unwrap();
        let identity = builder.function_state.local_ssa_correspondence.loan(function, original, original).unwrap();
        let mut finished = function.clone();
        for body in finished.blocks.values_mut() { body.instructions.retain(|row| row.dst_value() != Some(original)); }
        let project = |row: &PhysicalBinding| Ok(if row.1.dst_value() == Some(original) { None } else { Some(row.clone()) });
        for relation in [copy, identity] {
            let error = relation.verify_projected(&finished, &mut project.clone()).unwrap_err();
            assert!(error.contains("local-ssa-correspondence/mandatory-producer-removed"), "{error}");
        }
    }
}

/// One evaluated `7 < 9` in the entry block.
fn comparison_fixture() -> (MirBuilder, ValueId, MirInstruction) {
    let (mut builder, lhs) = fixture();
    let rhs = crate::mir::builder::emission::constant::emit_integer(&mut builder, 9).unwrap();
    let dst = builder.next_value_id();
    let row = MirInstruction::Compare { dst, op: crate::mir::CompareOp::Lt, lhs, rhs };
    builder.emit_instruction(row.clone()).unwrap();
    (builder, dst, row)
}

#[test]
fn condition_refuses_a_comparison_from_a_non_dominating_block() {
    let (mut builder, _, row) = comparison_fixture();
    let entry = builder.function_state.current_block.unwrap();
    let side = builder.core_ctx.next_block();
    let join = builder.core_ctx.next_block();
    let condition = crate::mir::builder::emission::constant::emit_bool(&mut builder, true).unwrap();
    crate::mir::builder::emission::branch::emit_conditional(&mut builder, entry, condition, (side, join), (None, None))
        .unwrap();
    builder.start_new_block(side).unwrap();
    let late = builder.next_value_id();
    let MirInstruction::Compare { op, lhs, rhs, .. } = row else { unreachable!() };
    builder.emit_instruction(MirInstruction::Compare { dst: late, op, lhs, rhs }).unwrap();
    crate::mir::builder::emission::branch::emit_jump(&mut builder, join).unwrap();
    builder.start_new_block(join).unwrap();
    let error = super::super::try_cond(&mut builder, late).unwrap_err();
    assert!(error.contains("local_ssa/scalar-non-dominating-producer"), "{error}");
    let function = builder.function_state.current_function.as_ref().unwrap();
    assert_ne!(entry, join);
    assert!(function.blocks[&join].instructions.is_empty(), "nothing is rebuilt");
}

#[test]
fn condition_refuses_a_comparison_with_two_definitions() {
    let (mut builder, original, row) = comparison_fixture();
    let next = builder.core_ctx.next_block();
    crate::mir::builder::emission::branch::emit_jump(&mut builder, next).unwrap();
    builder.start_new_block(next).unwrap();
    builder.emit_instruction(row).unwrap();
    let error = super::super::try_cond(&mut builder, original).unwrap_err();
    assert!(error.contains("local_ssa/scalar-original-producer"), "{error}");
}

#[test]
fn condition_copy_of_another_comparison_is_refused() {
    let (mut builder, original, row) = comparison_fixture();
    let MirInstruction::Compare { lhs, rhs, .. } = row else { unreachable!() };
    let other = builder.next_value_id();
    builder
        .emit_instruction(MirInstruction::Compare { dst: other, op: crate::mir::CompareOp::Gt, lhs, rhs })
        .unwrap();
    let next = builder.core_ctx.next_block();
    crate::mir::builder::emission::branch::emit_jump(&mut builder, next).unwrap();
    builder.start_new_block(next).unwrap();
    let copied = super::super::try_cond(&mut builder, original).unwrap();
    let function = builder.function_state.current_function.as_ref().unwrap();
    let relation = builder.function_state.local_ssa_correspondence.loan(function, original, copied).unwrap();
    relation.verify(function).unwrap();
    let mut changed = function.clone();
    let MirInstruction::Copy { src, .. } = &mut changed.blocks.get_mut(&next).unwrap().instructions[0]
    else { panic!("condition Copy required") };
    *src = other;
    let error = relation.verify(&changed).unwrap_err();
    assert!(error.contains("local-ssa-correspondence/materialized-producer"), "{error}");
}

#[test]
fn direct_read_of_a_non_dominating_constant_is_refused_by_the_completion_check() {
    let (mut builder, _) = fixture();
    let entry = builder.function_state.current_block.unwrap();
    let side = builder.core_ctx.next_block();
    let join = builder.core_ctx.next_block();
    let condition = crate::mir::builder::emission::constant::emit_bool(&mut builder, true).unwrap();
    crate::mir::builder::emission::branch::emit_conditional(&mut builder, entry, condition, (side, join), (None, None))
        .unwrap();
    builder.start_new_block(side).unwrap();
    let late = crate::mir::builder::emission::constant::emit_integer(&mut builder, 9).unwrap();
    crate::mir::builder::emission::branch::emit_jump(&mut builder, join).unwrap();
    builder.start_new_block(join).unwrap();
    let read = super::super::try_ensure(&mut builder, late, super::super::LocalKind::Arg).unwrap();
    assert_eq!(read, late, "a constant is never emitted again");
    assert!(builder.function_state.current_function.as_ref().unwrap().blocks[&join].instructions.is_empty());
    builder.emit_instruction(MirInstruction::Return { value: Some(read) }).unwrap();
    let function = builder.function_state.current_function.as_ref().unwrap();
    let errors = crate::mir::verification::MirVerifier::new_strict().verify_function(function).unwrap_err();
    assert!(errors.iter().any(|error| matches!(error,
        crate::mir::VerificationError::DominatorViolation { value, use_block, def_block }
            if *value == late && *use_block == join && *def_block == side)), "{errors:?}");
}

/// One evaluated `7 + 9` in the entry block.
fn sum_fixture() -> (MirBuilder, ValueId, MirInstruction) {
    let (mut builder, lhs) = fixture();
    let rhs = crate::mir::builder::emission::constant::emit_integer(&mut builder, 9).unwrap();
    let dst = builder.next_value_id();
    let row = MirInstruction::BinOp { dst, op: crate::mir::BinaryOp::Add, lhs, rhs };
    builder.emit_instruction(row.clone()).unwrap();
    (builder, dst, row)
}

fn read_as_argument(builder: &mut MirBuilder, value: ValueId) -> Result<ValueId, String> {
    super::super::try_ensure(builder, value, super::super::LocalKind::Arg)
}

#[test]
fn read_of_a_non_dominating_sum_is_refused_without_computing_it_again() {
    let (mut builder, _, row) = sum_fixture();
    let entry = builder.function_state.current_block.unwrap();
    let side = builder.core_ctx.next_block();
    let join = builder.core_ctx.next_block();
    let condition = crate::mir::builder::emission::constant::emit_bool(&mut builder, true).unwrap();
    crate::mir::builder::emission::branch::emit_conditional(&mut builder, entry, condition, (side, join), (None, None))
        .unwrap();
    builder.start_new_block(side).unwrap();
    let late = builder.next_value_id();
    let MirInstruction::BinOp { op, lhs, rhs, .. } = row else { unreachable!() };
    builder.emit_instruction(MirInstruction::BinOp { dst: late, op, lhs, rhs }).unwrap();
    crate::mir::builder::emission::branch::emit_jump(&mut builder, join).unwrap();
    builder.start_new_block(join).unwrap();
    let error = read_as_argument(&mut builder, late).unwrap_err();
    assert!(error.contains("local_ssa/scalar-non-dominating-producer"), "{error}");
    let function = builder.function_state.current_function.as_ref().unwrap();
    assert!(function.blocks[&join].instructions.is_empty(), "nothing is computed again");
}

#[test]
fn read_of_a_sum_with_two_definitions_is_refused() {
    let (mut builder, original, row) = sum_fixture();
    let next = builder.core_ctx.next_block();
    crate::mir::builder::emission::branch::emit_jump(&mut builder, next).unwrap();
    builder.start_new_block(next).unwrap();
    builder.emit_instruction(row).unwrap();
    let after = builder.core_ctx.next_block();
    crate::mir::builder::emission::branch::emit_jump(&mut builder, after).unwrap();
    builder.start_new_block(after).unwrap();
    let error = read_as_argument(&mut builder, original).unwrap_err();
    assert!(error.contains("local_ssa/scalar-original-producer"), "{error}");
}

#[test]
fn argument_copy_of_another_sum_is_refused() {
    let (mut builder, original, row) = sum_fixture();
    let MirInstruction::BinOp { lhs, rhs, .. } = row else { unreachable!() };
    let other = builder.next_value_id();
    builder
        .emit_instruction(MirInstruction::BinOp { dst: other, op: crate::mir::BinaryOp::Sub, lhs, rhs })
        .unwrap();
    let next = builder.core_ctx.next_block();
    crate::mir::builder::emission::branch::emit_jump(&mut builder, next).unwrap();
    builder.start_new_block(next).unwrap();
    let copied = read_as_argument(&mut builder, original).unwrap();
    let function = builder.function_state.current_function.as_ref().unwrap();
    assert!(matches!(function.blocks[&next].instructions.as_slice(),
        [MirInstruction::Copy { dst, src }] if *dst == copied && *src == original), "read, not computed again");
    let relation = builder.function_state.local_ssa_correspondence.loan(function, original, copied).unwrap();
    relation.verify(function).unwrap();
    let mut changed = function.clone();
    let MirInstruction::Copy { src, .. } = &mut changed.blocks.get_mut(&next).unwrap().instructions[0]
    else { panic!("argument Copy required") };
    *src = other;
    let error = relation.verify(&changed).unwrap_err();
    assert!(error.contains("local-ssa-correspondence/materialized-producer"), "{error}");
}

#[test]
fn nested_function_restores_caller_index_and_refuses_child_loans() {
    let (mut builder, raw) = fixture();
    let (_, outer) = super::super::checked_scalar_arg(&mut builder, raw).unwrap();
    let transaction = FunctionOwnedStateTransactionV1::begin(
        &mut builder.function_state,
        FunctionStateCaptureModeV1::LegacyRestore,
    );
    assert!(builder.function_state.local_ssa_correspondence.is_empty());
    builder.enter_function_for_test("child/0".into());
    let child_raw = crate::mir::builder::emission::constant::emit_integer(&mut builder, 7).unwrap();
    let (_, child) = super::super::checked_scalar_arg(&mut builder, child_raw).unwrap();
    transaction.restore(&mut builder.function_state);
    builder
        .function_state
        .local_ssa_correspondence
        .require_member(&outer)
        .unwrap();
    assert!(builder
        .function_state
        .local_ssa_correspondence
        .require_member(&child)
        .is_err());
    outer
        .verify(builder.function_state.current_function.as_ref().unwrap())
        .unwrap();

    // An original loop-body loan keeps its identity while the sole Phi writer
    // completes the definition. Final capture requires that completion.
    let header = builder.core_ctx.next_block();
    builder.ensure_block_exists(header).unwrap();
    let backedge = builder.core_ctx.next_block();
    builder.ensure_block_exists(backedge).unwrap();
    let initial = builder.function_state.current_block.unwrap();
    let phi = builder.next_value_id();
    let lifecycle = crate::mir::builder::emission::phi_lifecycle::define_provisional_phi;
    lifecycle(&mut builder, header, phi, "correspondence-test").unwrap();
    let function = builder.function_state.current_function.as_ref().unwrap();
    let loan = builder.function_state.local_ssa_correspondence.loan(function, phi, phi).unwrap();
    loan.verify(function).unwrap();
    assert!(loan.require_completed_v1().unwrap_err().contains("phi-incomplete"));
    let mut provisional = Vec::new();
    loan.append_observed_bindings_v1(&mut provisional);
    let inputs = vec![(initial, raw), (backedge, raw)];
    crate::mir::builder::emission::phi_lifecycle::patch_phi_inputs(
        &mut builder, header, phi, inputs.clone(), "correspondence-test").unwrap();
    let function = builder.function_state.current_function.as_ref().unwrap();
    let again = builder.function_state.local_ssa_correspondence.loan(function, phi, phi).unwrap();
    assert!(Rc::ptr_eq(&loan, &again));
    loan.require_completed_v1().unwrap();
    loan.verify(function).unwrap();
    loan.verify_projected(function, &mut |binding| Ok(Some(binding.clone()))).unwrap();
    let completed = loan.resolve_observed_binding_v1(&provisional[0], true).unwrap().unwrap();
    assert!(matches!(&completed.1, MirInstruction::Phi { inputs: actual, .. } if actual == &inputs));
    let mut changed = function.clone();
    let row = changed.blocks.get_mut(&header).unwrap().instructions.iter_mut()
        .find(|row| row.dst_value() == Some(phi)).unwrap();
    let MirInstruction::Phi { inputs, .. } = row else { panic!("Phi required") };
    inputs.pop();
    assert!(loan.verify(&changed).is_err());
    assert!(loan.verify_projected(&changed, &mut |binding| Ok(Some(binding.clone()))).is_err());
    let before = function.blocks[&header].instructions.clone();
    assert!(crate::mir::builder::emission::phi_lifecycle::patch_phi_inputs(
        &mut builder, header, phi, vec![(initial, raw)], "duplicate-completion").is_err());
    assert_eq!(builder.function_state.current_function.as_ref().unwrap().blocks[&header].instructions, before);
    let before_spans = builder.function_state.current_function.as_ref().unwrap().blocks[&header].instruction_spans.clone();
    assert!(lifecycle(&mut builder, header, phi, "duplicate-definition").is_err());
    assert_eq!(builder.function_state.current_function.as_ref().unwrap().blocks[&header].instructions, before);
    assert_eq!(builder.function_state.current_function.as_ref().unwrap().blocks[&header].instruction_spans, before_spans);
    let (foreign, _) = fixture();
    assert!(foreign.function_state.local_ssa_correspondence.require_member(&loan).is_err());

    let rolled = builder.next_value_id();
    lifecycle(&mut builder, header, rolled, "rollback-test").unwrap();
    let function = builder.function_state.current_function.as_ref().unwrap();
    let pending = builder.function_state.local_ssa_correspondence.loan(function, rolled, rolled).unwrap();
    assert!(crate::mir::builder::emission::phi_lifecycle::rollback_provisional_phi(
        &mut builder, header, rolled, "rollback-test").unwrap());
    assert!(pending.require_completed_v1().is_err());
    assert!(pending.verify(builder.function_state.current_function.as_ref().unwrap()).is_err());

    // Final Phi patching remains legal before observation; a borrowed original
    // then rejects mutation before either the instruction or its index changes.
    let final_phi = builder.next_value_id();
    crate::mir::builder::emission::phi_lifecycle::define_phi_final(
        &mut builder, header, final_phi, vec![(initial, raw)], "final-correspondence").unwrap();
    crate::mir::builder::emission::phi_lifecycle::patch_phi_inputs(
        &mut builder, header, final_phi, vec![(initial, raw), (backedge, raw)], "unborrowed-final").unwrap();
    let function = builder.function_state.current_function.as_ref().unwrap();
    let final_loan = builder.function_state.local_ssa_correspondence.loan(function, final_phi, final_phi).unwrap();
    final_loan.require_completed_v1().unwrap();
    final_loan.identity_phi_binding_v1().unwrap();
    final_loan.verify(function).unwrap();
    let before = function.blocks[&header].instructions.clone();
    assert!(crate::mir::builder::emission::phi_lifecycle::patch_phi_inputs(
        &mut builder, header, final_phi, vec![(initial, raw)], "observed-final").is_err());
    let function = builder.function_state.current_function.as_ref().unwrap();
    assert_eq!(function.blocks[&header].instructions, before);
    final_loan.verify(function).unwrap();
}

#[test]
fn copy_of_binary_retains_actual_append_and_ordered_children() {
    let (mut builder, lhs) = fixture();
    let rhs = crate::mir::builder::emission::constant::emit_integer(&mut builder, 4).unwrap();
    let binary = builder.next_value_id();
    builder
        .emit_instruction(MirInstruction::BinOp {
            dst: binary,
            op: crate::mir::BinaryOp::Sub,
            lhs,
            rhs,
        })
        .unwrap();
    builder
        .function_state
        .type_ctx
        .value_types
        .insert(binary, crate::mir::MirType::Integer);
    let copy = builder.next_value_id();
    builder
        .emit_instruction(MirInstruction::Copy {
            dst: copy,
            src: binary,
        })
        .unwrap();
    builder
        .function_state
        .type_ctx
        .value_types
        .insert(copy, crate::mir::MirType::Integer);
    // Exercise the cross-block writer: same-block BinOp children now lend
    // their original producer through Identity instead of replaying it.
    let target = builder.core_ctx.next_block();
    crate::mir::builder::emission::branch::emit_jump(&mut builder, target).unwrap();
    builder.start_new_block(target).unwrap();
    let (returned, relation) = super::super::checked_scalar_arg(&mut builder, copy).unwrap();
    assert_ne!(copy, returned);
    relation
        .verify(builder.function_state.current_function.as_ref().unwrap())
        .unwrap();
    let Step::Append(children) = &relation.step else {
        panic!("actual Copy append required")
    };
    assert_eq!(children.len(), 1);
    assert_eq!(children[0].values().0, binary);
    assert!(matches!(children[0].step, Step::Append(_)));
}
#[test]
fn selected_child_emission_failure_publishes_no_parent_cache_or_relation() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_vars(
        &[
            ("HAKO_JOINIR_STRICT", Some("1")),
            ("HAKO_JOINIR_PLANNER_REQUIRED", Some("1")),
            ("HAKO_JOINIR_DEBUG", Some("1")),
        ],
        || {
            let (mut builder, lhs) = fixture();
            // A defined, non-rematerialized child in an orphan block reaches
            // the actual Copy writer, whose dominance guard rejects it.
            let non_dominating = builder.next_value_id();
            let orphan = builder.core_ctx.next_block();
            let mut child_block = crate::mir::BasicBlock::new(orphan);
            child_block.add_instruction(MirInstruction::UnaryOp {
                dst: non_dominating,
                op: crate::mir::UnaryOp::Neg,
                operand: lhs,
            });
            builder
                .function_state
                .current_function
                .as_mut()
                .unwrap()
                .add_block(child_block);
            builder
                .function_state
                .type_ctx
                .value_types
                .insert(non_dominating, crate::mir::MirType::Integer);
            let parent = builder.next_value_id();
            // A Copy is the one definition whose read still reads its operand.
            builder
                .emit_instruction(MirInstruction::Copy { dst: parent, src: non_dominating })
                .unwrap();
            builder
                .function_state
                .type_ctx
                .value_types
                .insert(parent, crate::mir::MirType::Integer);
            builder.comp_ctx.emit_debug_policy = crate::mir::builder::emit_debug_policy::BuilderEmitDebugPolicySnapshotV1::from_environment();
            let target = builder.core_ctx.next_block();
            crate::mir::builder::emission::branch::emit_jump(&mut builder, target).unwrap();
            builder.start_new_block(target).unwrap();
            let before = builder.instructions_for_test();
            let error = super::super::checked_scalar_arg(&mut builder, parent).unwrap_err();
            assert!(
                error.contains("builder/non_dominating_copy"),
                "actual child Copy emission must fail: {error}"
            );
            assert_eq!(builder.instructions_for_test(), before);
            assert!(builder.function_state.local_ssa_map.is_empty());
            assert!(builder.function_state.local_ssa_correspondence.is_empty());
        },
    );
}

#[test]
fn consumer_handoff_is_atomic_and_rejects_resend_without_replacing_loans() {
    let (ledger, sources) = OriginalScalarAppendV1::source_inventory_for_correspondence_test();
    assert!(!sources.is_empty(), "complete original source inventory");
    let owner = sources[0].owner();
    assert!(sources.iter().all(|source| source.owner() == owner));
    let (mut builder, left) = fixture();
    let mut values = Vec::new();
    for source in sources {
        let right = crate::mir::builder::emission::constant::emit_integer(&mut builder, 4).unwrap();
        let operator = match source.integer_operator_v1().expect("source integer law") {
            crate::mir::BinaryOp::Sub => crate::ast::BinaryOperator::Subtract,
            crate::mir::BinaryOp::Div => crate::ast::BinaryOperator::Divide,
            crate::mir::BinaryOp::Mod => crate::ast::BinaryOperator::Modulo,
            _ => unreachable!("source integer law"),
        };
        let (completed, relations) = builder
            .build_source_scalar_with_divisor_from_values_recorded(operator, left, right, None)
            .unwrap();
        let function = builder.function_state.current_function.as_ref().unwrap();
        let original = ledger
            .record_scalar_operation_append_v1(
                source,
                (left, right),
                relations,
                &completed,
                &builder.function_state.local_ssa_correspondence,
                function,
            )
            .unwrap();
        builder
            .function_state
            .local_ssa_correspondence
            .install_scalar_original(function, original)
            .unwrap();
        values.push(completed.value());
    }
    let missing = builder
        .function_state
        .local_ssa_correspondence
        .scalar_loans
        .remove(&values[0])
        .unwrap();
    let error = ledger
        .record_scalar_operation_consumers_v1(
            owner,
            builder.function_state.current_function.as_ref().unwrap(),
            &builder.function_state.local_ssa_correspondence,
        )
        .unwrap_err();
    assert!(error.contains("original-coverage"), "{error}");
    builder
        .function_state
        .local_ssa_correspondence
        .scalar_loans
        .insert(values[0], missing);
    let block = builder.core_ctx.next_block();
    let source_block = builder.function_state.current_block.unwrap();
    builder
        .function_state
        .current_function
        .as_mut()
        .unwrap()
        .blocks
        .get_mut(&source_block)
        .unwrap()
        .set_terminator(MirInstruction::Jump {
            target: block,
            edge_args: None,
        });
    builder.start_new_block(block).unwrap();
    for value in values {
        super::super::checked_scalar_arg(&mut builder, value).unwrap();
    }
    let index = &builder.function_state.local_ssa_correspondence;
    let function = builder.function_state.current_function.as_ref().unwrap();
    let observations: Vec<_> = index.scalar_observations().collect();
    assert!(
        observations.len() >= 2,
        "failure follows a valid derived row"
    );
    let late_target = observations.last().unwrap().1.values().1;
    let mut changed = function.clone();
    let mut edits = 0;
    for block in changed.blocks.values_mut() {
        for row in &mut block.instructions {
            if let MirInstruction::Copy { dst, src } = row {
                if *dst == late_target {
                    *src = *dst;
                    edits += 1;
                }
            }
        }
    }
    assert_eq!(edits, 1, "mutate the last actual derived producer only");
    assert!(ledger
        .record_scalar_operation_consumers_v1(owner, &changed, index)
        .is_err());
    let error = ledger
        .visit_scalar_operation_consumers_v1(owner, |_, _| Ok(()))
        .unwrap_err();
    assert!(
        error.contains("consumer-handoff-missing"),
        "failed handoff published no rows: {error}"
    );
    ledger
        .record_scalar_operation_consumers_v1(owner, function, index)
        .unwrap();
    let mut accepted = Vec::new();
    ledger
        .visit_scalar_operation_consumers_v1(owner, |original, relation| {
            accepted.push((Rc::clone(original), Rc::clone(relation)));
            Ok(())
        })
        .unwrap();
    assert_eq!(accepted.len(), observations.len());
    for (accepted, original) in accepted.iter().zip(&observations) {
        assert!(Rc::ptr_eq(&accepted.0, &original.0));
        assert!(Rc::ptr_eq(&accepted.1, &original.1));
    }
    let error = ledger
        .record_scalar_operation_consumers_v1(owner, function, index)
        .unwrap_err();
    assert!(error.contains("duplicate-consumer-handoff"), "{error}");
    let mut preserved = Vec::new();
    ledger
        .visit_scalar_operation_consumers_v1(owner, |original, relation| {
            preserved.push((Rc::clone(original), Rc::clone(relation)));
            Ok(())
        })
        .unwrap();
    assert_eq!(preserved.len(), accepted.len());
    for (before, after) in accepted.iter().zip(&preserved) {
        assert!(Rc::ptr_eq(&before.0, &after.0));
        assert!(Rc::ptr_eq(&before.1, &after.1));
    }
}

#[test]
fn same_block_selected_scalar_reuses_original_producer_and_facts() {
    let (mut builder, left) = fixture();
    let original = OriginalScalarAppendV1::fixture_for_correspondence_test(&mut builder, left);
    let value = original.original().1.dst_value().unwrap();
    let function = builder.function_state.current_function.as_ref().unwrap();
    builder
        .function_state
        .local_ssa_correspondence
        .install_scalar_original(function, Rc::clone(&original))
        .unwrap();
    let instructions = builder.instructions_for_test();
    let types = builder.function_state.type_ctx.value_types.clone();
    let literals = builder.function_state.type_ctx.string_literals.clone();
    let (actual, relation) = super::super::checked_scalar_arg(&mut builder, value).unwrap();
    assert_eq!(actual, value);
    assert_eq!(relation.values(), (value, value));
    assert!(relation.target_binding().is_none());
    relation
        .verify(builder.function_state.current_function.as_ref().unwrap())
        .unwrap();
    assert_eq!(builder.instructions_for_test(), instructions);
    assert_eq!(builder.function_state.type_ctx.value_types, types);
    assert_eq!(builder.function_state.type_ctx.string_literals, literals);
    let index = &builder.function_state.local_ssa_correspondence;
    assert!(Rc::ptr_eq(
        index.scalar_source_for(value).unwrap(),
        &original
    ));
    assert!(index.scalar_observations().next().is_none());
}

#[test]
fn selected_scalar_rejects_unreachable_cross_block_reuse() {
    let (mut builder, left) = fixture();
    let original = OriginalScalarAppendV1::fixture_for_correspondence_test(&mut builder, left);
    let value = original.original().1.dst_value().unwrap();
    let function = builder.function_state.current_function.as_ref().unwrap();
    builder
        .function_state
        .local_ssa_correspondence
        .install_scalar_original(function, original)
        .unwrap();
    let target = builder.core_ctx.next_block();
    builder.start_new_block(target).unwrap();
    let error = super::super::checked_scalar_arg(&mut builder, value).unwrap_err();
    assert!(error.contains("scalar-non-dominating-producer"), "{error}");
    assert!(builder
        .function_state
        .current_function
        .as_ref()
        .unwrap()
        .blocks[&target]
        .instructions
        .is_empty());
}

#[test]
fn selected_scalar_rejects_reachable_nondominating_and_duplicate_producers_before_copy() {
    for duplicate in [false, true] {
        let (mut builder, left) = fixture();
        let original = OriginalScalarAppendV1::fixture_for_correspondence_test(&mut builder, left);
        let value = original.original().1.dst_value().unwrap();
        let function = builder.function_state.current_function.as_ref().unwrap();
        builder
            .function_state
            .local_ssa_correspondence
            .install_scalar_original(function, original)
            .unwrap();
        let source = builder.function_state.current_block.unwrap();
        let entry = builder.core_ctx.next_block();
        let bypass = builder.core_ctx.next_block();
        let target = builder.core_ctx.next_block();
        let condition = builder.alloc_value_for_test();
        {
            let function = builder.function_state.current_function.as_mut().unwrap();
            function.entry_block = entry;
            let mut entry_block = crate::mir::BasicBlock::new(entry);
            entry_block.instructions.push(MirInstruction::Const {
                dst: condition,
                value: crate::mir::ConstValue::Bool(true),
            });
            entry_block.set_terminator(MirInstruction::Branch {
                condition,
                then_bb: source,
                else_bb: bypass,
                then_edge_args: None,
                else_edge_args: None,
            });
            function.blocks.insert(entry, entry_block);
            let mut bypass_block = crate::mir::BasicBlock::new(bypass);
            if duplicate {
                bypass_block.instructions.push(MirInstruction::Const {
                    dst: value,
                    value: crate::mir::ConstValue::Integer(9),
                });
            }
            bypass_block.set_terminator(MirInstruction::Jump {
                target,
                edge_args: None,
            });
            function.blocks.insert(bypass, bypass_block);
            function
                .blocks
                .get_mut(&source)
                .unwrap()
                .set_terminator(MirInstruction::Jump {
                    target,
                    edge_args: None,
                });
        }
        builder.start_new_block(target).unwrap();
        let function = builder.function_state.current_function.as_ref().unwrap();
        let dominators = crate::mir::function::cfg::compute_dominators(function);
        assert!(dominators.is_reachable(source) && dominators.is_reachable(target));
        assert!(!dominators.dominates(source, target));
        let error = super::super::checked_scalar_arg(&mut builder, value).unwrap_err();
        let expected = if duplicate {
            "scalar-original-producer"
        } else {
            "scalar-non-dominating-producer"
        };
        assert!(error.contains(expected), "{error}");
        assert!(builder
            .function_state
            .current_function
            .as_ref()
            .unwrap()
            .blocks[&target]
            .instructions
            .is_empty());
        assert!(builder
            .function_state
            .local_ssa_correspondence
            .scalar_observations()
            .next()
            .is_none());
    }
}

#[test]
fn positive_divisor_preserves_copy_origin_and_rejects_reordered_source() {
    let (mut builder, source) = fixture();
    let copied = builder.alloc_value_for_test();
    builder
        .emit_instruction(MirInstruction::Copy {
            dst: copied,
            src: source,
        })
        .unwrap();
    let (_, relation) =
        super::super::checked_positive_divisor_arg(&mut builder, copied, 7).unwrap();
    let function = builder.function_state.current_function.as_ref().unwrap();
    relation.verify(function).unwrap();
    let canonical = function.clone();
    let mut reordered = function.clone();
    let block = reordered.blocks.get_mut(&reordered.entry_block).unwrap();
    let original = block
        .instructions
        .iter()
        .position(|row| row.dst_value() == Some(source))
        .unwrap();
    let copy = block
        .instructions
        .iter()
        .position(|row| row.dst_value() == Some(copied))
        .unwrap();
    block.instructions.swap(original, copy);
    assert!(relation.verify(&reordered).is_err());
    builder.function_state.current_function = Some(reordered);
    let before = builder.instructions_for_test().len();
    assert!(super::super::checked_positive_divisor_arg(&mut builder, copied, 7).is_err());
    assert_eq!(builder.instructions_for_test().len(), before);
    // Invalid origins must fail before any materialization, even when a
    // previously completed correspondence remains cached in the builder.
    for case in 0..5 {
        let mut invalid = canonical.clone();
        if case == 0 {
            invalid.params.push(source);
        } else {
            let body = invalid.blocks.get_mut(&invalid.entry_block).unwrap();
            match case {
                1 => body.instructions.push(MirInstruction::Const {
                    dst: source,
                    value: crate::mir::ConstValue::Integer(7),
                }),
                2 => {
                    body.terminator = Some(MirInstruction::Const {
                        dst: source,
                        value: crate::mir::ConstValue::Integer(7),
                    })
                }
                3 => {
                    let row = body
                        .instructions
                        .iter_mut()
                        .find(|row| row.dst_value() == Some(copied))
                        .unwrap();
                    let MirInstruction::Copy { src, .. } = row else {
                        panic!("original Copy")
                    };
                    *src = copied;
                }
                4 => {
                    let row = body
                        .instructions
                        .iter_mut()
                        .find(|row| row.dst_value() == Some(source))
                        .unwrap();
                    let MirInstruction::Const { value, .. } = row else {
                        panic!("original Const")
                    };
                    *value = crate::mir::ConstValue::Integer(0);
                }
                _ => unreachable!(),
            }
        }
        builder.function_state.current_function = Some(invalid);
        let before = builder.instructions_for_test().len();
        assert!(
            super::super::checked_positive_divisor_arg(&mut builder, copied, 7).is_err(),
            "invalid origin {case}"
        );
        assert_eq!(builder.instructions_for_test().len(), before);
    }
    let (mut chained, root) = fixture();
    let mut tail = root;
    for _ in 0..8 {
        let next = chained.alloc_value_for_test();
        chained
            .emit_instruction(MirInstruction::Copy {
                dst: next,
                src: tail,
            })
            .unwrap();
        tail = next;
    }
    let (returned, relation) =
        super::super::checked_positive_divisor_arg(&mut chained, tail, 7).unwrap();
    assert_eq!(relation.values(), (tail, returned));
    relation
        .verify(chained.function_state.current_function.as_ref().unwrap())
        .unwrap();
}

/// One published Local initializer in the current block: `root = left + left`
/// and its exact Local Copy, retained together as a computed result.
fn computed_fixture() -> (MirBuilder, ValueId, ValueId) {
    let (mut builder, left) = fixture();
    let root = builder.next_value_id();
    builder
        .emit_instruction(MirInstruction::BinOp { dst: root, op: crate::mir::BinaryOp::Add, lhs: left, rhs: left })
        .unwrap();
    let local = builder.next_value_id();
    builder.emit_instruction(MirInstruction::Copy { dst: local, src: root }).unwrap();
    for value in [root, local] {
        builder.function_state.type_ctx.value_types.insert(value, crate::mir::MirType::Integer);
    }
    let state = &mut builder.function_state;
    state
        .local_ssa_correspondence
        .retain_computed_initializer_v1(state.current_function.as_ref().unwrap(), crate::mir::BinaryOp::Add, root, local)
        .unwrap();
    (builder, root, local)
}

fn emit_copy(builder: &mut MirBuilder, src: ValueId) -> ValueId {
    let dst = builder.next_value_id();
    builder.emit_instruction(MirInstruction::Copy { dst, src }).unwrap();
    builder.function_state.type_ctx.value_types.insert(dst, crate::mir::MirType::Integer);
    dst
}

#[test]
fn computed_result_is_retained_only_with_its_exact_root_and_local_copy() {
    let (mut builder, left) = fixture();
    let root = builder.next_value_id();
    builder
        .emit_instruction(MirInstruction::BinOp { dst: root, op: crate::mir::BinaryOp::Add, lhs: left, rhs: left })
        .unwrap();
    let local = emit_copy(&mut builder, root);
    let foreign = emit_copy(&mut builder, left);
    let state = &mut builder.function_state;
    let function = state.current_function.as_ref().unwrap();
    let index = &mut state.local_ssa_correspondence;
    for (operator, root_value, local_value, reason) in [
        (crate::mir::BinaryOp::Sub, root, local, "computed-root"),
        (crate::mir::BinaryOp::Add, local, local, "computed-root"),
        (crate::mir::BinaryOp::Add, root, foreign, "computed-local"),
        (crate::mir::BinaryOp::Add, root, root, "computed-local"),
    ] {
        let error = index.retain_computed_initializer_v1(function, operator, root_value, local_value).unwrap_err();
        assert!(error.contains(reason), "{error}");
        assert!(!index.reuses_producer_v1(root) && !index.reuses_producer_v1(local) && index.is_empty());
    }
    index.retain_computed_initializer_v1(function, crate::mir::BinaryOp::Add, root, local).unwrap();
    assert!(index.reuses_producer_v1(root) && index.reuses_producer_v1(local));
    let error = index.retain_computed_initializer_v1(function, crate::mir::BinaryOp::Add, root, local).unwrap_err();
    assert!(error.contains("duplicate-computed"), "{error}");
}

#[test]
fn computed_result_read_through_an_outer_copy_returns_every_refusal() {
    // 0 non-dominating, 1 duplicate Local definition, 2 terminated use block,
    // 3 ambiguous outer Copy on the walk.
    for case in 0..4 {
        let (mut builder, _, local) = computed_fixture();
        let outer = emit_copy(&mut builder, local);
        let read = if case == 3 { emit_copy(&mut builder, outer) } else { outer };
        let source = builder.function_state.current_block.unwrap();
        let target = builder.core_ctx.next_block();
        if case == 2 {
            crate::mir::builder::emission::branch::emit_jump(&mut builder, target).unwrap();
            builder.start_new_block(target).unwrap();
            let function = builder.function_state.current_function.as_mut().unwrap();
            function.blocks.get_mut(&target).unwrap().set_terminator(MirInstruction::Return { value: None });
        } else {
            let entry = builder.core_ctx.next_block();
            let bypass = builder.core_ctx.next_block();
            let condition = builder.alloc_value_for_test();
            let function = builder.function_state.current_function.as_mut().unwrap();
            function.entry_block = entry;
            let mut entry_block = crate::mir::BasicBlock::new(entry);
            entry_block.instructions.push(MirInstruction::Const { dst: condition, value: crate::mir::ConstValue::Bool(true) });
            entry_block.set_terminator(MirInstruction::Branch {
                condition, then_bb: source, else_bb: bypass, then_edge_args: None, else_edge_args: None,
            });
            function.blocks.insert(entry, entry_block);
            let mut bypass_block = crate::mir::BasicBlock::new(bypass);
            if case == 1 {
                bypass_block.instructions.push(MirInstruction::Const { dst: local, value: crate::mir::ConstValue::Integer(9) });
            }
            if case == 3 {
                bypass_block.instructions.push(MirInstruction::Const { dst: outer, value: crate::mir::ConstValue::Integer(9) });
            }
            bypass_block.set_terminator(MirInstruction::Jump { target, edge_args: None });
            function.blocks.insert(bypass, bypass_block);
            function.blocks.get_mut(&source).unwrap().set_terminator(MirInstruction::Jump { target, edge_args: None });
            builder.start_new_block(target).unwrap();
        }
        let error = super::super::try_arg(&mut builder, read).unwrap_err();
        let expected = match case {
            1 => "scalar-original-producer",
            3 => "reuse-ambiguous-definition",
            _ => "scalar-non-dominating-producer",
        };
        assert!(error.contains(expected), "case {case}: {error}");
        let function = builder.function_state.current_function.as_ref().unwrap();
        assert!(function.blocks[&target].instructions.is_empty(), "case {case}");
        assert!(builder.function_state.local_ssa_map.keys().all(|(block, _, _)| *block != target), "case {case}");
        // The legacy facade would hide the same refusal behind the raw value.
        assert_eq!(super::super::ensure(&mut builder, read, super::super::LocalKind::Arg), read, "case {case}");
    }
}

#[test]
fn computed_result_outer_copy_emission_failure_returns_err_without_cache() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    hakorune_runtime::test_support::with_env_vars(
        &[
            ("HAKO_JOINIR_STRICT", Some("1")),
            ("HAKO_JOINIR_PLANNER_REQUIRED", Some("1")),
            ("HAKO_JOINIR_DEBUG", Some("1")),
        ],
        || {
            let (mut builder, root, local) = computed_fixture();
            let outer = emit_copy(&mut builder, local);
            // A defined value in an orphan block stands for the inner read's
            // cached result, so only the outer Copy's own emission fails.
            let orphan_value = builder.next_value_id();
            let orphan = builder.core_ctx.next_block();
            let mut orphan_block = crate::mir::BasicBlock::new(orphan);
            orphan_block.add_instruction(MirInstruction::Copy { dst: orphan_value, src: root });
            builder.function_state.current_function.as_mut().unwrap().add_block(orphan_block);
            builder.comp_ctx.emit_debug_policy =
                crate::mir::builder::emit_debug_policy::BuilderEmitDebugPolicySnapshotV1::from_environment();
            let target = builder.core_ctx.next_block();
            crate::mir::builder::emission::branch::emit_jump(&mut builder, target).unwrap();
            builder.start_new_block(target).unwrap();
            builder
                .function_state
                .local_ssa_map
                .insert((target, local, super::super::LocalKind::Arg.tag()), orphan_value);
            let before = builder.instructions_for_test();
            let error = super::super::try_arg(&mut builder, outer).unwrap_err();
            assert!(error.contains("builder/non_dominating_copy"), "{error}");
            assert_eq!(builder.instructions_for_test(), before);
            assert!(!builder.function_state.local_ssa_map.contains_key(&(target, outer, super::super::LocalKind::Arg.tag())));
            assert!(!builder.function_state.local_ssa_map.values().any(|value| *value == outer));
        },
    );
}

#[test]
fn failed_recursive_loop_body_closes_every_ancestor_phi_loan() {
    let (mut builder, _) = fixture();
    let block = builder.function_state.current_block.unwrap();
    let indexes = &mut builder.function_state.local_ssa_correspondence;
    let values = [ValueId(391), ValueId(392)];
    for value in values {
        indexes.phis.insert(value, Rc::new(PhysicalPhiDefinitionV1::new(block, value)));
    }
    let obligations = indexes.open_ancestor_phi_obligations_v1(&values).unwrap();
    let result = obligations.lower_body_v1(|| -> Result<(), String> {
        assert!(values.iter().all(|value| indexes.phis[value].require_completed().is_ok()));
        Err("body failed".into())
    });
    assert_eq!(result, Err("body failed".into()));
    for value in values {
        assert!(indexes.phis[&value].require_completed().unwrap_err().contains("phi-incomplete"));
    }
}
