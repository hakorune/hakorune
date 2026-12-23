use super::*;
use crate::mir::{BasicBlockId, BinaryOp, ConstValue, EffectMask, MirInstruction, ValueId};

fn module_with(divisor: ConstValue, divisor_type: MirType) -> MirModule {
    let entry = BasicBlockId::new(0);
    let mut function = crate::mir::test_support::function(
        "main".into(),
        vec![],
        MirType::Integer,
        EffectMask::PURE,
        entry,
    );
    let (a, b, q) = (ValueId::new(1), ValueId::new(2), ValueId::new(3));
    let block = function.blocks.get_mut(&entry).unwrap();
    block.instructions.push(MirInstruction::Const { dst: a, value: ConstValue::Integer(6) });
    block.instructions.push(MirInstruction::Const { dst: b, value: divisor });
    block.instructions.push(MirInstruction::BinOp { dst: q, op: BinaryOp::Div, lhs: a, rhs: b });
    block.set_terminator(MirInstruction::Return { value: Some(q) });
    function.metadata.value_types.insert(a, MirType::Integer);
    function.metadata.value_types.insert(b, divisor_type);
    // The mixed Div is typed Integer: its Float operand still decides.
    function.metadata.value_types.insert(q, MirType::Integer);
    let mut module = MirModule::new("fl1".into());
    module.functions.insert("main".into(), function);
    module
}

#[test]
fn a_float_operand_is_refused_at_its_first_instruction() {
    let error = enforce_float_execution_supported_v1(&module_with(ConstValue::Float(2.0), MirType::Float))
        .unwrap_err();
    assert!(error.starts_with(FLOAT_EXECUTION_UNSUPPORTED_TAG), "{error}");
    assert!(error.contains("instruction_index=2 operator=Div operands=[Integer,Float]"), "{error}");
}

#[test]
fn a_carried_float_is_not_refused() {
    let entry = BasicBlockId::new(0);
    let mut function = crate::mir::test_support::function(
        "main".into(),
        vec![],
        MirType::Integer,
        EffectMask::PURE,
        entry,
    );
    let (value, copied) = (ValueId::new(1), ValueId::new(2));
    let block = function.blocks.get_mut(&entry).unwrap();
    block.instructions.push(MirInstruction::Const { dst: value, value: ConstValue::Float(1.25) });
    block.instructions.push(MirInstruction::Copy { dst: copied, src: value });
    block.set_terminator(MirInstruction::Return { value: None });
    function.metadata.value_types.insert(value, MirType::Float);
    function.metadata.value_types.insert(copied, MirType::Float);
    let mut module = MirModule::new("fl1".into());
    module.functions.insert("main".into(), function);
    enforce_float_execution_supported_v1(&module).unwrap();
}

#[test]
fn an_integer_module_is_unchanged() {
    enforce_float_execution_supported_v1(&module_with(ConstValue::Integer(2), MirType::Integer)).unwrap();
}

fn tested(ty: MirType, negated: bool) -> MirModule {
    let entry = BasicBlockId::new(0);
    let mut function = crate::mir::test_support::function(
        "main".into(), vec![], MirType::Integer, EffectMask::PURE, entry);
    let (value, result) = (ValueId::new(1), ValueId::new(2));
    let block = function.blocks.get_mut(&entry).unwrap();
    if negated {
        block.instructions.push(MirInstruction::UnaryOp { dst: result, op: crate::mir::UnaryOp::Not, operand: value });
        block.set_terminator(MirInstruction::Return { value: None });
    } else {
        block.set_terminator(MirInstruction::Branch { condition: value, then_bb: entry, else_bb: entry,
            then_edge_args: None, else_edge_args: None });
    }
    function.metadata.value_types.insert(value, ty);
    let mut module = MirModule::new("fc".into());
    module.functions.insert("main".into(), function);
    module
}

#[test]
fn a_truth_test_of_an_unreadable_static_type_is_refused() {
    for negated in [false, true] {
        for ty in [MirType::String, MirType::Void, MirType::Array(Box::new(MirType::Integer)),
            MirType::Box("MapBox".into())]
        {
            let error = enforce_float_execution_supported_v1(&tested(ty, negated)).unwrap_err();
            assert!(error.starts_with(CONDITION_TRUTH_UNSUPPORTED_TAG), "{error}");
        }
    }
    let error = enforce_float_execution_supported_v1(&tested(MirType::Float, false)).unwrap_err();
    assert!(error.starts_with(FLOAT_EXECUTION_UNSUPPORTED_TAG), "{error}");
}

#[test]
fn a_truth_test_of_bool_integer_or_unknown_is_unchanged() {
    for negated in [false, true] {
        for ty in [MirType::Bool, MirType::Integer, MirType::Unknown] {
            enforce_float_execution_supported_v1(&tested(ty, negated)).unwrap();
        }
    }
}
