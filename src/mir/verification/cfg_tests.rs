use crate::mir::verification::MirVerifier;
use crate::mir::verification_types::VerificationError;
use crate::mir::{
    BasicBlock, BasicBlockId, ConstValue, EffectMask, FunctionSignature, MirFunction,
    MirInstruction, MirType, ValueId,
};

fn block(index: u32) -> BasicBlockId {
    BasicBlockId::new(index)
}

fn function() -> MirFunction {
    MirFunction::new(
        FunctionSignature {
            name: "phi-edge-verifier/0".to_owned(),
            params: vec![],
            return_type: MirType::Void,
            effects: EffectMask::PURE,
        },
        block(0),
    )
}

fn seed(function: &mut MirFunction) -> (ValueId, ValueId) {
    let condition = function.next_value_id();
    let seed = function.next_value_id();
    let entry = function.get_block_mut(block(0)).unwrap();
    entry.add_instruction(MirInstruction::Const {
        dst: condition,
        value: ConstValue::Bool(true),
    });
    entry.add_instruction(MirInstruction::Const {
        dst: seed,
        value: ConstValue::Integer(1),
    });
    (condition, seed)
}

fn jump(function: &mut MirFunction, from: u32, to: u32) {
    function
        .get_block_mut(block(from))
        .unwrap()
        .set_terminator(MirInstruction::Jump {
            target: block(to),
            edge_args: None,
        });
}

fn finish(function: &mut MirFunction, at: u32) {
    function
        .get_block_mut(block(at))
        .unwrap()
        .set_terminator(MirInstruction::Return { value: None });
}

fn branch_merge() -> (MirFunction, ValueId) {
    let mut function = function();
    for index in 1..=3 {
        function.add_block(BasicBlock::new(block(index)));
    }
    let (condition, seed) = seed(&mut function);
    function
        .get_block_mut(block(0))
        .unwrap()
        .set_terminator(MirInstruction::Branch {
            condition,
            then_bb: block(1),
            else_bb: block(2),
            then_edge_args: None,
            else_edge_args: None,
        });
    jump(&mut function, 1, 3);
    jump(&mut function, 2, 3);
    finish(&mut function, 3);
    (function, seed)
}

fn add_phi(function: &mut MirFunction, at: u32, inputs: Vec<(u32, ValueId)>) -> ValueId {
    let dst = function.next_value_id();
    insert_phi(function, at, dst, inputs);
    dst
}

fn insert_phi(function: &mut MirFunction, at: u32, dst: ValueId, inputs: Vec<(u32, ValueId)>) {
    function
        .get_block_mut(block(at))
        .unwrap()
        .add_instruction(MirInstruction::Phi {
            dst,
            inputs: inputs
                .into_iter()
                .map(|(pred, value)| (block(pred), value))
                .collect(),
            type_hint: None,
        });
}

fn errors(function: &MirFunction) -> Vec<VerificationError> {
    MirVerifier::new_strict()
        .verify_function(function)
        .expect_err("fixture must be rejected by product Verify")
}

fn phi_error(
    at: u32,
    phi_value: ValueId,
    reason: &str,
) -> impl Fn(&VerificationError) -> bool + '_ {
    move |error| {
        matches!(
            error,
            VerificationError::InvalidPhi { block: owner, phi_value: dst, reason: message }
                if *owner == block(at) && *dst == phi_value && message.contains(reason)
        )
    }
}

#[test]
fn rejects_missing_entry_and_missing_successor() {
    let mut missing_entry = function();
    missing_entry.blocks.remove(&block(0));
    assert!(
        errors(&missing_entry).contains(&VerificationError::ControlFlowError {
            block: block(0),
            reason: "Missing entry block".into(),
        })
    );

    let mut missing_successor = function();
    jump(&mut missing_successor, 0, 9);
    assert!(
        errors(&missing_successor).contains(&VerificationError::ControlFlowError {
            block: block(0),
            reason: format!("References non-existent block {}", block(9)),
        })
    );
}

#[test]
fn strict_verifier_rejects_missing_phantom_and_undefined_phi_rows() {
    let (mut missing, seed) = branch_merge();
    let phi = add_phi(&mut missing, 3, vec![(1, seed)]);
    assert!(errors(&missing).iter().any(phi_error(
        3,
        phi,
        "missing input from reachable predecessor bb2"
    )));

    let (mut phantom, seed) = branch_merge();
    let phi = add_phi(&mut phantom, 3, vec![(1, seed), (2, seed), (0, seed)]);
    assert!(errors(&phantom)
        .iter()
        .any(phi_error(3, phi, "input from non-predecessor bb0")));

    let (mut undefined, seed) = branch_merge();
    let value = ValueId::new(99);
    add_phi(&mut undefined, 3, vec![(1, seed), (2, value)]);
    assert!(
        errors(&undefined).contains(&VerificationError::UndefinedValue {
            block: block(3),
            instruction_index: 0,
            value,
        })
    );
}

#[test]
fn strict_verifier_rejects_nondominating_rows_and_cache_drift() {
    let (mut nondominating, seed) = branch_merge();
    let foreign = nondominating.next_value_id();
    nondominating
        .get_block_mut(block(1))
        .unwrap()
        .add_instruction(MirInstruction::Copy {
            dst: foreign,
            src: seed,
        });
    add_phi(&mut nondominating, 3, vec![(1, foreign), (2, foreign)]);
    assert!(
        errors(&nondominating).contains(&VerificationError::DominatorViolation {
            value: foreign,
            use_block: block(2),
            def_block: block(1),
        })
    );

    let (mut stale, seed) = branch_merge();
    add_phi(&mut stale, 3, vec![(1, seed), (2, seed)]);
    stale.get_block_mut(block(0)).unwrap().successors.clear();
    assert!(errors(&stale).iter().any(|error| matches!(
        error,
        VerificationError::ControlFlowError { block: owner, reason }
            if *owner == block(0) && reason.starts_with("Successors cache mismatch:")
    )));
}

#[test]
fn rejects_undefined_incoming_even_in_unreachable_blocks() {
    let mut unreachable = function();
    unreachable.add_block(BasicBlock::new(block(1)));
    let value = ValueId::new(100);
    add_phi(&mut unreachable, 1, vec![(99, value)]);
    finish(&mut unreachable, 0);
    finish(&mut unreachable, 1);
    assert!(
        errors(&unreachable).contains(&VerificationError::UndefinedValue {
            block: block(1),
            instruction_index: 0,
            value,
        })
    );
}

#[test]
fn reachable_phi_errors_keep_their_instruction_order() {
    let (mut ordered, seed) = branch_merge();
    for index in [3, 2, 1] {
        ordered
            .get_block_mut(block(index))
            .unwrap()
            .predecessors
            .clear();
    }
    let undefined = ValueId::new(700);
    let first = add_phi(&mut ordered, 3, vec![(2, undefined)]);
    let second = add_phi(&mut ordered, 3, vec![(1, seed)]);
    let observed = errors(&ordered);
    let phi_errors: Vec<_> = observed
        .iter()
        .filter(|error| matches!(error, VerificationError::InvalidPhi { .. }))
        .collect();
    assert_eq!(phi_errors.len(), 2);
    assert!(phi_error(
        3,
        first,
        "missing input from reachable predecessor bb1"
    )(phi_errors[0]));
    assert!(phi_error(
        3,
        second,
        "missing input from reachable predecessor bb2"
    )(phi_errors[1]));
    assert!(observed.contains(&VerificationError::UndefinedValue {
        value: undefined,
        block: block(3),
        instruction_index: 0,
    }));
}

#[test]
fn valid_self_carried_phi_verifies_without_cfg_mutation() {
    let mut function = function();
    function.add_block(BasicBlock::new(block(1)));
    let (_, seed) = seed(&mut function);
    let phi = function.next_value_id();
    jump(&mut function, 0, 1);
    jump(&mut function, 1, 1);
    insert_phi(&mut function, 1, phi, vec![(0, seed), (1, phi)]);
    let cached = function.get_block(block(1)).unwrap().predecessors.clone();
    assert_eq!(MirVerifier::new_strict().verify_function(&function), Ok(()));
    assert_eq!(function.get_block(block(1)).unwrap().predecessors, cached);
}

#[test]
fn duplicate_phi_predecessor_is_a_stable_error() {
    let mut function = function();
    function.add_block(BasicBlock::new(block(1)));
    let (_, seed) = seed(&mut function);
    let phi = add_phi(&mut function, 1, vec![(0, seed), (0, seed)]);
    jump(&mut function, 0, 1);
    finish(&mut function, 1);
    let observed = errors(&function);
    assert_eq!(observed.len(), 1, "{observed:?}");
    assert!(phi_error(1, phi, "duplicate input from predecessor bb0")(
        &observed[0]
    ));
}
