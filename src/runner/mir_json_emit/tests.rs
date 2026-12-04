use crate::mir::{
    BasicBlock, BasicBlockId, BinaryOp, CompareOp, ConstValue, EffectMask, FunctionSignature,
    MirFunction, MirInstruction, MirType, ValueId,
};

mod array_routes;
mod array_write;
mod checked_callout_transport;
mod control_edge_args;
mod debug;
mod decl_values;
mod direct_array_access_plans;
mod exact_numeric_routes;
mod exact_seed_backend_route;
mod extern_call_routes;
mod fastmem_metadata;
mod fault_frame;
mod function_attrs;
mod generic_method_routes;
mod global_call_routes;
mod hmi_t0_fixtures;
mod local_contracts;
mod map_lookup_fusion_routes;
mod map_repr_plans;
mod ordering;
mod ownership_transport;
mod parameter_contracts;
mod placement;
mod proof_envelopes;
mod record_contracts;
mod return_contracts;
mod static_table_contracts;
mod string_corridor;
mod string_direct_set_routes;
mod thin_entry;
mod typed_object_exact_slot_routes;
mod weak_field_contracts;

fn make_function(name: &str, is_entry_point: bool) -> MirFunction {
    let signature = FunctionSignature {
        name: name.to_string(),
        params: vec![],
        return_type: MirType::Integer,
        effects: EffectMask::PURE,
    };
    let mut function = MirFunction::new(signature, BasicBlockId::new(0));
    function.metadata.is_entry_point = is_entry_point;
    function
}

/// Project a single physical instruction through the JSON block writer.
/// Function-level admission and required site evidence have separate tests.
pub(crate) fn emitted_fixture_op(instruction: MirInstruction) -> String {
    let mut function = make_function("opcode_fixture", false);
    let block_id = function.entry_block;
    let block = function.get_block_mut(block_id).unwrap();
    block.add_instruction(instruction);
    let block = &function.blocks[&block_id];

    let row = if block.terminator.is_some() {
        super::emitters::emit_terminator(&block.terminator, false)
            .expect("emit fixture terminator")
            .expect("fixture terminator row")
    } else {
        let mut rows = Vec::new();
        super::emitters::emit_non_phi_instructions(
            &function,
            block,
            None,
            super::JsonEgressProfile::CompatibilityV0 { methodize: false },
            false,
            &[],
            &Default::default(),
            &mut rows,
        )
        .expect("emit fixture instruction");
        let [row]: [_; 1] = rows.try_into().expect("one fixture row");
        row
    };
    row["op"].as_str().expect("emitted opcode").to_owned()
}


fn make_string_loop_function() -> MirFunction {
    let mut function = make_function("main", true);
    let entry = BasicBlockId::new(0);
    let header = BasicBlockId::new(18);
    let body = BasicBlockId::new(19);
    let exit = BasicBlockId::new(21);

    function
        .blocks
        .get_mut(&entry)
        .unwrap()
        .instructions
        .extend([
            MirInstruction::Const {
                dst: ValueId::new(3),
                value: ConstValue::String("line-seed-abcdef".to_string()),
            },
            MirInstruction::Copy {
                dst: ValueId::new(4),
                src: ValueId::new(3),
            },
            MirInstruction::Const {
                dst: ValueId::new(5),
                value: ConstValue::Integer(16),
            },
        ]);

    let mut header_block = BasicBlock::new(header);
    header_block.instructions.extend([
        MirInstruction::Phi {
            dst: ValueId::new(15),
            inputs: vec![(entry, ValueId::new(12)), (body, ValueId::new(16))],
            type_hint: Some(MirType::Integer),
        },
        MirInstruction::Phi {
            dst: ValueId::new(21),
            inputs: vec![(entry, ValueId::new(4)), (body, ValueId::new(36))],
            type_hint: Some(MirType::String),
        },
        MirInstruction::Const {
            dst: ValueId::new(41),
            value: ConstValue::Integer(300000),
        },
        MirInstruction::Compare {
            dst: ValueId::new(37),
            op: CompareOp::Lt,
            lhs: ValueId::new(15),
            rhs: ValueId::new(41),
        },
        MirInstruction::Branch {
            condition: ValueId::new(37),
            then_bb: body,
            else_bb: exit,
            then_edge_args: None,
            else_edge_args: None,
        },
    ]);
    function.blocks.insert(header, header_block);

    let mut body_block = BasicBlock::new(body);
    body_block.instructions.extend([
        MirInstruction::Const {
            dst: ValueId::new(50),
            value: ConstValue::Integer(2),
        },
        MirInstruction::BinOp {
            dst: ValueId::new(47),
            op: BinaryOp::Div,
            lhs: ValueId::new(5),
            rhs: ValueId::new(50),
        },
        MirInstruction::Const {
            dst: ValueId::new(66),
            value: ConstValue::String("xx".to_string()),
        },
        MirInstruction::Copy {
            dst: ValueId::new(36),
            src: ValueId::new(21),
        },
    ]);
    function.blocks.insert(body, body_block);
    function.blocks.insert(exit, BasicBlock::new(exit));
    function
}

#[test]
fn build_mir_json_root_rejects_pinned_text_op_without_plan() {
    use super::root::build_mir_json_root;
    use crate::mir::pinned_text_access_plan::{
        PinnedTextAccessKindV1, PinnedTextAccessPlanTableV1, PinnedTextRootIdV1,
    };
    use crate::mir::MirModule;

    let mut function = make_function("pinned_text_transport", false);
    let root = PinnedTextRootIdV1::from_frame_row(0);
    let kind = PinnedTextAccessKindV1::ByteLen { root };
    let mut plans = PinnedTextAccessPlanTableV1::new(19);
    let plan = plans.issue(kind);
    function
        .blocks
        .get_mut(&BasicBlockId::new(0))
        .expect("entry block")
        .instructions
        .extend([
            MirInstruction::PinnedTextOp {
                dst: ValueId::new(1),
                plan,
                kind,
            },
            MirInstruction::Return {
                value: Some(ValueId::new(1)),
            },
        ]);
    let mut module = MirModule::new("pinned_text_transport".to_owned());
    module.add_function(function);
    let error = build_mir_json_root(&module).expect_err("unpublished plan must be rejected");
    assert!(error.contains("MissingPlan"));
}

#[test]
fn null_observation_preserves_compat_wire_without_source_transport_admission() {
    let mut function = make_function("null_compat", false);
    function.signature.return_type = MirType::Bool;
    let null = MirInstruction::NullCompare {
        dst: ValueId(2),
        op: CompareOp::Eq,
        lhs: ValueId(0),
        rhs: ValueId(1),
    };
    let block = function.blocks.get_mut(&BasicBlockId(0)).unwrap();
    block.add_instruction(MirInstruction::Const {
        dst: ValueId(0),
        value: ConstValue::Integer(0),
    });
    block.add_instruction(MirInstruction::Const {
        dst: ValueId(1),
        value: ConstValue::Null,
    });
    block.add_instruction(null.clone());
    block.set_terminator(MirInstruction::Return {
        value: Some(ValueId(2)),
    });
    assert!(super::canonical_transport::validate_source(&function).is_err());
    assert!(!crate::mir::contracts::backend_core_ops::is_supported_vm_instruction(&null));
    let mut module = crate::mir::MirModule::new("null_compat".into());
    module.add_function(function);
    let root = super::root::build_mir_json_root_with_profile(
        &module,
        super::root::JsonEgressProfile::CompatibilityV0 { methodize: false },
    )
    .unwrap();
    assert_eq!(
        root["functions"][0]["blocks"][0]["instructions"][2],
        serde_json::json!({"op":"compare","operation":"==","lhs":0,"rhs":1,"dst":2})
    );
}
