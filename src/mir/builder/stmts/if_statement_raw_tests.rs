use crate::mir::builder::recursive_child_lowering::{RawLegacyChildLoweringPortV1, RecursiveChildLoweringPortV1};
use std::collections::BTreeSet;

use crate::ast::{ASTNode, LiteralValue, Span};
use crate::mir::builder::vars::lexical_scope::LexicalScopeGuard;
use crate::mir::function::{
    FastMemBranchConditionProofKind, FastMemRegionMetadata, FastMemRegionOrigin,
};
use crate::mir::instruction::FastMemRegionId;
use crate::mir::{BasicBlockId, ConstValue, MirBuilder, MirInstruction, ValueId};

fn bool_lit(value: bool) -> ASTNode {
    ASTNode::Literal {
        value: LiteralValue::Bool(value),
        span: Span::unknown(),
    }
}

fn int_lit(value: i64) -> ASTNode {
    int_lit_at(value, Span::unknown())
}

fn int_lit_at(value: i64, span: Span) -> ASTNode {
    ASTNode::Literal {
        value: LiteralValue::Integer(value),
        span,
    }
}

fn variable(name: &str) -> ASTNode {
    ASTNode::Variable {
        name: name.to_string(),
        span: Span::unknown(),
    }
}

fn local(name: &str, value: i64) -> ASTNode {
    ASTNode::Local {
        variables: vec![name.to_string()],
        initial_values: vec![Some(Box::new(int_lit(value)))],
        declared_type_names: vec![None],
        span: Span::unknown(),
    }
}

fn assignment(name: &str, value: i64) -> ASTNode {
    ASTNode::Assignment {
        target: Box::new(variable(name)),
        value: Box::new(int_lit(value)),
        span: Span::unknown(),
    }
}

fn statement_if(
    condition: ASTNode,
    then_body: Vec<ASTNode>,
    else_body: Option<Vec<ASTNode>>,
) -> ASTNode {
    statement_if_at(condition, then_body, else_body, Span::unknown())
}

fn statement_if_at(
    condition: ASTNode,
    then_body: Vec<ASTNode>,
    else_body: Option<Vec<ASTNode>>,
    span: Span,
) -> ASTNode {
    ASTNode::If {
        condition: Box::new(condition),
        then_body,
        else_body,
        span,
    }
}

fn owner_eq_condition() -> ASTNode {
    ASTNode::FunctionCall {
        name: "mem.ownerEq".to_string(),
        arguments: vec![int_lit(1), int_lit(1)],
        span: Span::unknown(),
    }
}

fn builder(name: &str) -> MirBuilder {
    crate::runtime::ring0::ensure_global_ring0_initialized();
    let mut builder = MirBuilder::new();
    builder.enter_function_for_test(name.to_string());
    builder
}

fn branch_count(builder: &MirBuilder) -> usize {
    builder
        .function_state
        .current_function
        .as_ref()
        .unwrap()
        .blocks
        .values()
        .filter(|block| matches!(block.terminator, Some(MirInstruction::Branch { .. })))
        .count()
}

fn assert_simple_statement_if_shape(
    builder: &MirBuilder,
    then_returns: bool,
    else_returns: bool,
) -> (BasicBlockId, BasicBlockId, BasicBlockId) {
    let function = builder.function_state.current_function.as_ref().unwrap();
    let (then_bb, else_bb) = function
        .blocks
        .values()
        .find_map(|block| match block.terminator.as_ref() {
            Some(MirInstruction::Branch {
                then_bb, else_bb, ..
            }) => Some((*then_bb, *else_bb)),
            _ => None,
        })
        .expect("production statement If header");
    let merge_bb = builder
        .function_state
        .current_block
        .expect("production statement If merge");

    for (label, block_id, returns) in [
        ("then", then_bb, then_returns),
        ("else", else_bb, else_returns),
    ] {
        let block = &function.blocks[&block_id];
        if returns {
            assert!(
                matches!(block.terminator, Some(MirInstruction::Return { .. })),
                "{label}: {:?}",
                block.terminator
            );
        } else {
            assert!(
                matches!(block.terminator, Some(MirInstruction::Jump { target, .. }) if target == merge_bb),
                "{label}: {:?}",
                block.terminator
            );
        }
    }

    let expected_predecessors: BTreeSet<_> = [(then_bb, then_returns), (else_bb, else_returns)]
        .into_iter().filter_map(|(block, returns)| (!returns).then_some(block)).collect();
    assert_eq!(
        function.blocks[&merge_bb].predecessors,
        expected_predecessors
    );
    (then_bb, else_bb, merge_bb)
}

#[test]
fn production_statement_if_explicit_else_publishes_binding_phi_and_facade_void() {
    let mut builder = builder("production_statement_if_explicit_else/0");
    let _scope = LexicalScopeGuard::new(&mut builder);
    RawLegacyChildLoweringPortV1.lower_statement(&mut builder, local("x", 0)).unwrap();
    RawLegacyChildLoweringPortV1.lower_statement(&mut builder, local("stable", 7)).unwrap();
    let stable = builder.function_state.variable_ctx.variable_map["stable"];
    let pinned = builder.pin_to_slot(stable, "unchanged-if-argument").unwrap();
    let pin_name = builder.function_state.pin_slot_names[&pinned].clone();

    let output = RawLegacyChildLoweringPortV1.lower_statement(
        &mut builder,
        statement_if(
            bool_lit(true),
            vec![assignment("x", 1)],
            Some(vec![assignment("x", 2)]),
        ),
    )
    .unwrap();

    let (then_bb, else_bb, merge_bb) = assert_simple_statement_if_shape(&builder, false, false);
    let function = builder.function_state.current_function.as_ref().unwrap();
    let merge = &function.blocks[&merge_bb];
    assert!(matches!(
        merge.instructions.last(),
        Some(MirInstruction::Const {
            dst,
            value: ConstValue::Void,
        }) if *dst == output
    ));
    let x_value = builder.function_state.variable_ctx.variable_map["x"];
    let x_inputs = merge
        .instructions
        .iter()
        .find_map(|instruction| match instruction {
            MirInstruction::Phi { dst, inputs, .. } if *dst == x_value => Some(inputs),
            _ => None,
        });
    let x_inputs = x_inputs.expect("merge-block variable x Phi");
    let differing_inputs = x_inputs.clone();
    assert_eq!(
        x_inputs
            .iter()
            .map(|(predecessor, _)| *predecessor)
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([then_bb, else_bb])
    );
    assert!(!merge.instructions.iter().any(|instruction| {
        matches!(instruction, MirInstruction::Phi { dst, .. } if *dst != x_value)
    }));
    assert_eq!(builder.function_state.variable_ctx.variable_map["stable"], stable);
    assert_eq!(builder.function_state.variable_ctx.variable_map[&pin_name], pinned);
    assert!(!merge.instructions.iter().any(|row| matches!(row,
        MirInstruction::Phi { inputs, .. } if inputs.iter().all(|(_, value)| *value == stable)
            || inputs.iter().all(|(_, value)| *value == pinned))));

    // The common owner still joins a pin when its two source values differ.
    let before = builder.function_state.variable_ctx.variable_map.clone();
    let mut then_values = before.clone();
    let mut else_values = before.clone();
    then_values.insert(pin_name.clone(), differing_inputs.iter().find(|(bb, _)| *bb == then_bb).unwrap().1);
    else_values.insert(pin_name.clone(), differing_inputs.iter().find(|(bb, _)| *bb == else_bb).unwrap().1);
    crate::mir::builder::phi_merge::PhiMergeHelper::new(&mut builder, Some(then_bb), Some(else_bb))
        .merge_all_vars(&before, &then_values, &Some(else_values), Some("x")).unwrap();
    let joined = builder.function_state.variable_ctx.variable_map[&pin_name];
    assert_ne!(joined, pinned);
    assert!(builder.function_state.current_function.as_ref().unwrap().blocks[&merge_bb]
        .instructions.iter().any(|row| matches!(row, MirInstruction::Phi { dst, inputs, .. }
            if *dst == joined && inputs == &differing_inputs)));
}

#[test]
fn production_statement_if_preserves_branch_program_span_shell() {
    let outer_span = Span::new(1, 1, 1, 20);
    let condition_span = Span::new(1, 4, 1, 8);
    let then_span = Span::new(2, 3, 2, 4);
    let else_span = Span::new(4, 3, 4, 4);

    let mut non_empty = builder("production_statement_if_span_non_empty/0");
    RawLegacyChildLoweringPortV1.lower_statement(
        &mut non_empty,
        statement_if_at(
            ASTNode::Literal {
                value: LiteralValue::Bool(true),
                span: condition_span,
            },
            vec![int_lit_at(1, then_span)],
            Some(vec![int_lit_at(2, else_span)]),
            outer_span,
        ),
    )
    .unwrap();
    assert_eq!(non_empty.metadata_ctx.current_span(), else_span);

    let mut empty_else = builder("production_statement_if_span_empty_else/0");
    RawLegacyChildLoweringPortV1.lower_statement(
        &mut empty_else,
        statement_if_at(
            ASTNode::Literal {
                value: LiteralValue::Bool(true),
                span: condition_span,
            },
            vec![int_lit_at(1, then_span)],
            Some(Vec::new()),
            outer_span,
        ),
    )
    .unwrap();
    assert_eq!(empty_else.metadata_ctx.current_span(), Span::unknown());
}

#[test]
fn production_statement_if_fastmem_preserves_positive_and_negative_admission() {
    fn fastmem_builder(name: &str) -> (MirBuilder, FastMemRegionId) {
        let mut builder = builder(name);
        let region = FastMemRegionId(0);
        builder
            .function_state
            .current_function
            .as_mut()
            .unwrap()
            .metadata
            .fastmem_regions
            .push(FastMemRegionMetadata {
                id: region,
                contract: "ProductionStatementIfV1".to_string(),
                source_span: Span::unknown(),
                origin: FastMemRegionOrigin::SourceFastMemBlock,
                body_statement_count: 1,
                emitted_memop_count: 0,
            });
        builder.push_fastmem_region(region);
        (builder, region)
    }

    let (mut negative, _) = fastmem_builder("production_statement_if_fastmem_negative/0");
    let negative_error = RawLegacyChildLoweringPortV1.lower_statement(
        &mut negative,
        statement_if(bool_lit(true), vec![int_lit(1)], Some(vec![int_lit(2)])),
    )
    .unwrap_err();
    assert!(negative_error.contains("fastmem/branch_cfg_requires_owner_eq_condition"));
    assert_eq!(branch_count(&negative), 0);
    assert!(negative
        .function_state
        .current_function
        .as_ref()
        .unwrap()
        .metadata
        .fastmem_branch_condition_facts
        .is_empty());

    let (mut positive, region) = fastmem_builder("production_statement_if_fastmem_positive/0");
    RawLegacyChildLoweringPortV1.lower_statement(
        &mut positive,
        statement_if(
            owner_eq_condition(),
            vec![int_lit(1)],
            Some(vec![int_lit(2)]),
        ),
    )
    .unwrap();
    assert_eq!(branch_count(&positive), 1);
    let facts = &positive
        .function_state
        .current_function
        .as_ref()
        .unwrap()
        .metadata
        .fastmem_branch_condition_facts;
    assert_eq!(facts.len(), 1);
    assert_eq!(facts[0].region, region);
    assert_eq!(
        facts[0].proof_kind,
        FastMemBranchConditionProofKind::SourceAssumeOwnerEq
    );
    assert!(facts[0].owner_eq_required);
}

// Independent safety boundary: the pre-allocation alias must not erase an
// incomplete CFG, duplicate definition, non-dominating value or self-Phi.
#[test]
fn if_merge_reuses_only_complete_reachable_unique_dominating_values() {
    use crate::mir::{BasicBlock, MirType};
    use std::collections::BTreeMap;
    let bb = BasicBlockId::new;
    let value = ValueId::new(8);
    let other = ValueId::new(10);
    for multi in [false, true] {
    for case in ["complete", "different", "duplicate_exit", "extra_pred",
        "unreachable", "unreachable_local", "duplicate_definition", "non_dominating", "sanitized", "self_phi"] {
        if multi && case == "duplicate_exit" { continue; } // BTreeMap keys cannot duplicate.
        let mut builder = builder(&format!("if_merge_alias_{case}/1"));
        {
            let function = builder.function_state.current_function.as_mut().unwrap();
            assert_eq!(function.entry_block, bb(0));
            function.params = vec![value];
            function.signature.params = vec![MirType::Integer];
            for _ in 0..32 { function.next_value_id(); }
            for id in 1..=4 { function.add_block(BasicBlock::new(bb(id))); }
            function.blocks.get_mut(&bb(0)).unwrap().add_instruction(MirInstruction::Const {
                dst: ValueId::new(9), value: ConstValue::Bool(true),
            });
            function.blocks.get_mut(&bb(0)).unwrap().set_terminator(if matches!(case, "unreachable" | "unreachable_local") {
                MirInstruction::Return { value: None }
            } else {
                MirInstruction::Branch { condition: ValueId::new(9), then_bb: bb(1), else_bb: bb(2),
                    then_edge_args: None, else_edge_args: None }
            });
            if case == "unreachable_local" {
                function.params.clear(); function.signature.params.clear();
                function.blocks.get_mut(&bb(1)).unwrap().add_instruction(MirInstruction::Const {
                    dst: value, value: ConstValue::Integer(7),
                });
            }
            for id in 1..=2 {
                function.blocks.get_mut(&bb(id)).unwrap().set_terminator(MirInstruction::Jump {
                    target: bb(3), edge_args: None,
                });
            }
            if case == "extra_pred" {
                function.blocks.get_mut(&bb(4)).unwrap().set_terminator(MirInstruction::Jump {
                    target: bb(3), edge_args: None,
                });
            }
            if matches!(case, "duplicate_definition" | "non_dominating") {
                if case == "non_dominating" { function.params.clear(); function.signature.params.clear(); }
                function.blocks.get_mut(&bb(1)).unwrap().add_instruction(MirInstruction::Const {
                    dst: value, value: ConstValue::Integer(7),
                });
            }
            if matches!(case, "different" | "sanitized") {
                let definition = if case == "sanitized" { bb(3) } else { bb(0) };
                function.blocks.get_mut(&definition).unwrap().add_instruction(MirInstruction::Const {
                    dst: other, value: ConstValue::Integer(9),
                });
            }
            if case == "self_phi" {
                function.params.clear(); function.signature.params.clear();
                function.blocks.get_mut(&bb(3)).unwrap().add_instruction(MirInstruction::Phi {
                    dst: value, inputs: vec![(bb(1), value), (bb(2), value)], type_hint: None,
                });
            }
        }
        builder.function_state.current_block = Some(bb(3));
        builder.function_state.type_ctx.value_types.insert(value, MirType::Integer);
        builder.function_state.type_ctx.value_types.insert(other, MirType::Integer);
        let before = BTreeMap::from([("kept".to_string(), value)]);
        let mut otherwise = before.clone();
        if matches!(case, "different" | "sanitized") { otherwise.insert("kept".into(), other); }
        let else_exit = if case == "duplicate_exit" { bb(1) } else { bb(2) };
        let result = if multi {
            builder.merge_modified_vars_multi(BTreeMap::from([
                (bb(1), before.clone()), (else_exit, otherwise),
            ]), &before, None)
        } else {
            crate::mir::builder::phi_merge::PhiMergeHelper::new(
                &mut builder, Some(bb(1)), Some(else_exit),
            ).merge_all_vars(&before, &before, &Some(otherwise), None)
        };
        if matches!(case, "complete" | "unreachable") {
            result.unwrap();
            assert_eq!(builder.function_state.variable_ctx.variable_map.get("kept"), Some(&value));
            assert!(builder.function_state.current_function.as_ref().unwrap().blocks[&bb(3)]
                .instructions.is_empty());
        } else if result.is_ok() {
            assert_ne!(builder.function_state.variable_ctx.variable_map.get("kept"), Some(&value),
                "{case}: an unproven original value must not bypass the existing Phi path");
        }
    }
    }
}
