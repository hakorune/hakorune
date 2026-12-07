use super::*;
use crate::ast::RuneAttr;
use crate::mir::{
    BasicBlock, BasicBlockId, BinaryOp, ConstValue, EffectMask, FunctionSignature, MirType,
};

fn make_add1_inline_function() -> MirFunction {
    let signature = FunctionSignature {
        name: "Main.add1/1".to_string(),
        params: vec![MirType::Integer],
        return_type: MirType::Integer,
        effects: EffectMask::PURE,
    };
    let mut function = MirFunction::new(signature, BasicBlockId(0));
    let one = function.next_value_id();
    let sum = function.next_value_id();
    let mut entry = BasicBlock::new(BasicBlockId(0));
    entry.add_instruction(MirInstruction::Const {
        dst: one,
        value: ConstValue::Integer(1),
    });
    entry.add_instruction(MirInstruction::BinOp {
        dst: sum,
        op: BinaryOp::Add,
        lhs: ValueId(0),
        rhs: one,
    });
    entry.add_instruction(MirInstruction::Return { value: Some(sum) });
    function.blocks.insert(BasicBlockId(0), entry);
    function.metadata.runes = vec![RuneAttr {
        name: "Hint".to_string(),
        args: vec!["inline".to_string()],
    }];
    crate::mir::rune_plan_refresh::refresh_function_rune_plans(&mut function);
    function
}

fn make_main_calling_add1() -> MirFunction {
    let signature = FunctionSignature {
        name: "Main.main/0".to_string(),
        params: vec![],
        return_type: MirType::Integer,
        effects: EffectMask::PURE,
    };
    let mut function = MirFunction::new(signature, BasicBlockId(0));
    let arg = function.next_value_id();
    let result = function.next_value_id();
    let mut entry = BasicBlock::new(BasicBlockId(0));
    entry.add_instruction(MirInstruction::Const {
        dst: arg,
        value: ConstValue::Integer(41),
    });
    entry.add_instruction(MirInstruction::call(
        Some(result),
        Callee::Global(crate::mir::test_global_target("Main.add1/1".to_string())),
        vec![arg],
        EffectMask::PURE,
    ));
    entry.add_instruction(MirInstruction::Return {
        value: Some(result),
    });
    function.blocks.insert(BasicBlockId(0), entry);
    function
}

fn make_reset_inline_function() -> MirFunction {
    let signature = FunctionSignature {
        name: "Main.reset/1".to_string(),
        params: vec![MirType::Unknown],
        return_type: MirType::Void,
        effects: EffectMask::WRITE,
    };
    let mut function = MirFunction::new(signature, BasicBlockId(0));
    let minus_one = function.next_value_id();
    let mut entry = BasicBlock::new(BasicBlockId(0));
    entry.add_instruction(MirInstruction::Const {
        dst: minus_one,
        value: ConstValue::Integer(-1),
    });
    entry.add_instruction(MirInstruction::FieldSet {
        base: ValueId(0),
        field: "last_selected_index".to_string(),
        value: minus_one,
        declared_type: Some(MirType::Integer),
    });
    entry.add_instruction(MirInstruction::Return { value: None });
    function.blocks.insert(BasicBlockId(0), entry);
    function.metadata.runes = vec![RuneAttr {
        name: "Inline".to_string(),
        args: vec!["required".to_string()],
    }];
    crate::mir::rune_plan_refresh::refresh_function_rune_plans(&mut function);
    function
}

fn make_implicit_reset_inline_function() -> MirFunction {
    let signature = FunctionSignature {
        name: "Main.resetImplicit/0".to_string(),
        params: vec![],
        return_type: MirType::Void,
        effects: EffectMask::WRITE,
    };
    let mut function = MirFunction::new(signature, BasicBlockId(0));
    let minus_one = function.next_value_id();
    let mut entry = BasicBlock::new(BasicBlockId(0));
    entry.add_instruction(MirInstruction::Const {
        dst: minus_one,
        value: ConstValue::Integer(-1),
    });
    entry.add_instruction(MirInstruction::FieldSet {
        base: ValueId::INVALID,
        field: "last_selected_index".to_string(),
        value: minus_one,
        declared_type: Some(MirType::Integer),
    });
    entry.add_instruction(MirInstruction::Return { value: None });
    function.blocks.insert(BasicBlockId(0), entry);
    function.metadata.runes = vec![RuneAttr {
        name: "Inline".to_string(),
        args: vec!["required".to_string()],
    }];
    crate::mir::rune_plan_refresh::refresh_function_rune_plans(&mut function);
    function
}

fn make_main_calling_implicit_reset() -> MirFunction {
    let signature = FunctionSignature {
        name: "Main.main/0".to_string(),
        params: vec![],
        return_type: MirType::Void,
        effects: EffectMask::WRITE,
    };
    let mut function = MirFunction::new(signature, BasicBlockId(0));
    let mut entry = BasicBlock::new(BasicBlockId(0));
    entry.add_instruction(MirInstruction::call(
        None,
        Callee::Global(crate::mir::test_global_target(
            "Main.resetImplicit/0".to_string(),
        )),
        vec![],
        EffectMask::WRITE,
    ));
    entry.add_instruction(MirInstruction::Return { value: None });
    function.blocks.insert(BasicBlockId(0), entry);
    function
}

fn make_main_calling_reset() -> MirFunction {
    let signature = FunctionSignature {
        name: "Main.main/0".to_string(),
        params: vec![],
        return_type: MirType::Void,
        effects: EffectMask::WRITE,
    };
    let mut function = MirFunction::new(signature, BasicBlockId(0));
    let receiver = function.next_value_id();
    let mut entry = BasicBlock::new(BasicBlockId(0));
    entry.add_instruction(MirInstruction::Const {
        dst: receiver,
        value: ConstValue::Null,
    });
    entry.add_instruction(MirInstruction::call(
        None,
        Callee::Global(crate::mir::test_global_target("Main.reset/1".to_string())),
        vec![receiver],
        EffectMask::WRITE,
    ));
    entry.add_instruction(MirInstruction::Return { value: None });
    function.blocks.insert(BasicBlockId(0), entry);
    function
}

fn make_main_calling_method_reset() -> MirFunction {
    let signature = FunctionSignature {
        name: "Main.main/0".to_string(),
        params: vec![],
        return_type: MirType::Void,
        effects: EffectMask::WRITE,
    };
    let mut function = MirFunction::new(signature, BasicBlockId(0));
    let receiver = function.next_value_id();
    let mut entry = BasicBlock::new(BasicBlockId(0));
    entry.add_instruction(MirInstruction::Const {
        dst: receiver,
        value: ConstValue::Null,
    });
    entry.add_instruction(MirInstruction::call(
        None,
        Callee::Method {
            box_name: "Main".to_string(),
            method: "reset".to_string(),
            receiver: Some(receiver),
            certainty: crate::mir::definitions::call_unified::TypeCertainty::Known,
            box_kind: crate::mir::definitions::call_unified::CalleeBoxKind::UserDefined,
        },
        vec![],
        EffectMask::WRITE,
    ));
    entry.add_instruction(MirInstruction::Return { value: None });
    function.blocks.insert(BasicBlockId(0), entry);
    function
}
