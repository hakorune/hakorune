use super::{
    GlobalCallProof, GlobalCallReturnContract, GlobalCallTargetClassification,
    GlobalCallTargetFacts, GlobalCallTargetShapeReason,
};
use crate::mir::MirType;

pub(crate) enum Target<'a> {
    UnknownChild(&'a str),
    VoidLogging,
    StringOrVoid,
    String,
    Void,
}

pub(crate) fn target_facts(
    symbol: &str,
    arity: usize,
    return_type: MirType,
    target: Target<'_>,
) -> GlobalCallTargetFacts {
    let classification = match target {
        Target::UnknownChild(child) => GlobalCallTargetClassification::unknown_with_blocker(
            GlobalCallTargetShapeReason::GenericStringGlobalTargetShapeUnknown,
            child,
            Some(GlobalCallTargetShapeReason::GenericStringNoStringSurface),
        ),
        Target::VoidLogging => GlobalCallTargetClassification::direct_contract(
            GlobalCallProof::GenericStringVoidLogging,
            GlobalCallReturnContract::VoidSentinelI64Zero,
        ),
        Target::String => GlobalCallTargetClassification::direct_contract(
            GlobalCallProof::GenericPureString,
            GlobalCallReturnContract::StringHandle,
        ),
        Target::Void => GlobalCallTargetClassification::direct_contract(
            GlobalCallProof::SameModuleVoidSentinel,
            GlobalCallReturnContract::VoidSentinelI64Zero,
        ),
        Target::StringOrVoid => GlobalCallTargetClassification::direct_contract(
            GlobalCallProof::GenericStringOrVoidSentinel,
            GlobalCallReturnContract::StringHandleOrNull,
        ),
    };
    GlobalCallTargetFacts::present_with_symbol_and_return_type(symbol, arity, return_type)
        .with_classification(classification)
}

pub(crate) fn add_void_return_alternative(function: &mut crate::mir::MirFunction) {
    use crate::mir::{BasicBlock, BasicBlockId, ConstValue, MirInstruction, ValueId};

    let entry = function.blocks.get_mut(&BasicBlockId::new(0)).unwrap();
    let condition = ValueId::new(100);
    let mut value_exit = BasicBlock::new(BasicBlockId::new(1));
    let mut void_exit = BasicBlock::new(BasicBlockId::new(2));
    value_exit.set_terminator(entry.terminator.take().expect("value-return terminator"));
    void_exit.set_terminator(MirInstruction::Return { value: None });
    entry.add_instruction(MirInstruction::Const {
        dst: condition,
        value: ConstValue::Bool(true),
    });
    entry.set_terminator(MirInstruction::Branch {
        condition,
        then_bb: value_exit.id,
        else_bb: void_exit.id,
        then_edge_args: None,
        else_edge_args: None,
    });
    function.add_block(value_exit);
    function.add_block(void_exit);
}

pub(crate) fn has_string_or_void_return_profile(
    function: &crate::mir::MirFunction,
    targets: &std::collections::BTreeMap<String, GlobalCallTargetFacts>,
) -> bool {
    use super::string_return_profile::{
        build_generic_string_return_profile,
        generic_string_void_sentinel_return_candidate_from_profile,
    };

    let profile = build_generic_string_return_profile(function, targets);
    generic_string_void_sentinel_return_candidate_from_profile(function, &profile)
}
