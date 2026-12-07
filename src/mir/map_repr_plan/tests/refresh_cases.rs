use super::fixtures::{make_function, method_call};
use crate::mir::map_repr_plan::refresh_function_map_repr_plans;
use crate::mir::{BasicBlock, BasicBlockId, BinaryOp, ConstValue, MirInstruction, ValueId};
use crate::object_storage_plan::{ObjectBasicBlockId, ObjectInstructionIndex, ObjectValueId};

#[test]
fn local_fastpath_fact_aggregator_emits_map_scalar_no_publication_get_fact() {
    let mut function = make_function();
    let entry_id = BasicBlockId::new(0);
    let body_id = BasicBlockId::new(1);
    let entry = function.blocks.get_mut(&entry_id).expect("entry");
    entry.successors.insert(body_id);
    entry.add_instruction(MirInstruction::NewBox {
        dst: ValueId::new(1),
        target: crate::mir::ConstructionTarget::Named("MapBox".to_string()),
        args: vec![],
    });
    entry.add_instruction(MirInstruction::Const {
        dst: ValueId::new(2),
        value: ConstValue::Integer(0),
    });
    entry.add_instruction(MirInstruction::Const {
        dst: ValueId::new(3),
        value: ConstValue::Integer(1),
    });
    entry.add_instruction(method_call(Some(4), "MapBox", "set", 1, vec![2, 3]));

    let mut body = BasicBlock::new(body_id);
    body.predecessors.insert(entry_id);
    body.successors.insert(body_id);
    body.add_instruction(method_call(Some(20), "RuntimeDataBox", "get", 1, vec![2]));
    function.add_block(body);

    crate::mir::generic_method_route_plan::refresh_function_generic_method_routes(&mut function);
    function.metadata.generic_method_routes.push(
        crate::mir::generic_method_route_plan::test_support::runtime_data_map_get_scalar_i64_same_key(1, 0, 1, 2, 20),
    );
    refresh_function_map_repr_plans(&mut function);
    crate::mir::local_fastpath_fact::refresh_function_local_fastpath_facts(&mut function);

    let facts = &function.metadata.local_fastpath_facts;
    assert_eq!(facts.len(), 1);
    let source_plan = function
        .metadata
        .map_repr_plans
        .iter()
        .find(|plan| {
            plan.source_route_kind() == "map_load_scalar_i64"
                && plan.publication_policy_tag() == Some("no_publication")
                && plan.return_shape_tag() == Some("scalar_i64_or_missing_zero")
        })
        .expect("scalar no-publication map repr plan");
    assert_eq!(source_plan.route_id(), "map_repr.generic_hash_runtime");
    let fact = &facts[0];
    assert_eq!(fact.object_id, ObjectValueId(1));
    assert_eq!(fact.block_id(), ObjectBasicBlockId(1));
    assert_eq!(fact.instruction_index(), ObjectInstructionIndex(0));
    assert!(fact.valid_until_publication);
}
