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
