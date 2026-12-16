//! Original source membership and physical append refusals through the ledger.
use super::*;
use crate::ast::BinaryOperator;
use crate::mir::builder::MirBuilder;

#[test]
fn original_scalar_append_requires_same_source_and_exact_ordered_producer() {
    // The ledger's own source inventory: the three original Sub/Div sources.
    let (ledger, sources) = OriginalScalarAppendV1::source_inventory_for_correspondence_test();
    let ledger = &*ledger;
    assert_eq!(sources.len(), 3, "the three original Sub/Div sources");
    assert!(sources.iter().all(|source| source_operator(source).unwrap() != BinaryOp::Add));
    for source in sources {
        let op = source_operator(&source).unwrap();
        let site = OwnedExprSiteV1::new(source.owner(), source.binary().site().clone());
        assert!(ledger
            .prepare_scalar_operation_source_v1(source.owner(), &site, Some(BinaryOp::Mul))
            .is_err());
        let loan = ledger
            .prepare_scalar_operation_source_v1(source.owner(), &site, Some(op))
            .unwrap()
            .unwrap();
        assert!(Rc::ptr_eq(&source, &loan));
        let mut builder = MirBuilder::new();
        builder.enter_function_for_test("scalar_original_test/0".into());
        let left = crate::mir::builder::emission::constant::emit_integer(&mut builder, 7).unwrap();
        let right = crate::mir::builder::emission::constant::emit_integer(&mut builder, 4).unwrap();
        let operator = match op {
            BinaryOp::Add => BinaryOperator::Add,
            BinaryOp::Sub => BinaryOperator::Subtract,
            BinaryOp::Div => BinaryOperator::Divide,
            BinaryOp::Mod => BinaryOperator::Modulo,
            _ => panic!("unexpected retained scalar law: {op:?}"),
        };
        let (completed, relations) = builder
            .build_source_scalar_with_divisor_from_values_recorded(operator.clone(), left, right, None)
            .unwrap();
        let entry = builder.current_block_for_test().unwrap();
        let mut physical = crate::mir::test_support::function(
            "scalar_original_test/0".into(),
            vec![],
            crate::mir::MirType::Integer,
            crate::mir::EffectMask::PURE,
            entry,
        );
        physical.blocks.get_mut(&entry).unwrap().instructions =
            builder.instructions_for_test();
        let function = &physical;
        let error = ledger
            .record_scalar_operation_append_v1(
                Rc::new((*loan).clone()),
                (left, right),
                relations.clone(),
                &completed,
                builder.local_ssa_physical_correspondence_v1(),
                function,
            )
            .unwrap_err();
        assert!(error.contains("source-membership"));
        let error = ledger
            .record_scalar_operation_append_v1(
                Rc::clone(&loan),
                (right, left),
                relations.clone(),
                &completed,
                builder.local_ssa_physical_correspondence_v1(),
                function,
            )
            .unwrap_err();
        assert!(error.contains("operand-correspondence"));
        let mut missing = (*function).clone();
        for block in missing.blocks.values_mut() {
            block
                .instructions
                .retain(|row| row.dst_value() != Some(completed.value()));
        }
        assert!(ledger
            .record_scalar_operation_append_v1(
                Rc::clone(&loan),
                (left, right),
                relations.clone(),
                &completed,
                builder.local_ssa_physical_correspondence_v1(),
                &missing
            )
            .is_err());
        if op == BinaryOp::Div {
            let mut changed = (*function).clone();
            for block in changed.blocks.values_mut() {
                for row in &mut block.instructions {
                    if let MirInstruction::Const { dst, value } = row {
                        if *dst == right {
                            *value = ConstValue::Integer(0);
                        }
                    }
                }
            }
            assert!(ledger
                .record_scalar_operation_append_v1(
                    Rc::clone(&loan),
                    (left, right),
                    relations.clone(),
                    &completed,
                    builder.local_ssa_physical_correspondence_v1(),
                    &changed
                )
                .unwrap_err()
                .contains("original-producer"));
        }
        let mut foreign_builder = MirBuilder::new();
        foreign_builder.enter_function_for_test("scalar_original_test/0".into());
        let foreign_left =
            crate::mir::builder::emission::constant::emit_integer(&mut foreign_builder, 7).unwrap();
        let foreign_right =
            crate::mir::builder::emission::constant::emit_integer(&mut foreign_builder, 4).unwrap();
        let (_, foreign_relations) = foreign_builder
            .build_source_scalar_with_divisor_from_values_recorded(operator, foreign_left, foreign_right, None)
            .unwrap();
        assert_eq!(foreign_relations[0].values(), relations[0].values());
        assert!(ledger
            .record_scalar_operation_append_v1(
                Rc::clone(&loan),
                (left, right),
                foreign_relations,
                &completed,
                builder.local_ssa_physical_correspondence_v1(),
                function,
            )
            .unwrap_err()
            .contains("foreign-index"));
        let row = ledger
            .record_scalar_operation_append_v1(
                Rc::clone(&loan),
                (left, right),
                relations.clone(),
                &completed,
                builder.local_ssa_physical_correspondence_v1(),
                function,
            )
            .unwrap();
        assert!(Rc::ptr_eq(row.source(), &source));
        assert_eq!(row.children(), (left, right));
        assert!(ledger
            .record_scalar_operation_append_v1(
                loan,
                (left, right),
                relations,
                &completed,
                builder.local_ssa_physical_correspondence_v1(),
                function
            )
            .unwrap_err()
            .contains("duplicate-original"));
    }
}
