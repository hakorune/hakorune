use super::*;
use crate::mir::instruction::StringInvokeOperation as Text;
use crate::mir::{BasicBlock, BasicBlockId as Block, EffectMask, MirType};
use std::collections::BTreeSet;

const ENTRY: Block = Block(0);
const CONTINUE: Block = Block(200);
const FRAME: ValueId = ValueId(100);

fn block(function: &mut MirFunction, id: Block, terminator: MirInstruction) {
    let mut block = BasicBlock::new(id);
    block.set_terminator(terminator);
    function.add_block(block);
}

fn invoke(
    operation: &InvokeOperation,
    normal_landing: Block,
    fault_landing: Block,
) -> MirInstruction {
    MirInstruction::Invoke {
        operation: operation.clone(),
        fault_frame: FRAME,
        normal_landing,
        fault_landing,
    }
}

fn replacement_mir(rows: &[Vec<InvokeOperation>]) -> MirFunction {
    let mut function = crate::mir::test_support::function(
        "replacement_cleanup".into(),
        vec![],
        MirType::Void,
        EffectMask::CONTROL,
        ENTRY,
    );
    block(
        &mut function,
        CONTINUE,
        MirInstruction::Return { value: None },
    );
    for (step, residual) in rows[1..].iter().enumerate() {
        let mut at = Block(20 * (step as u32 + 1));
        for action in residual {
            let fault = Block(at.0 + 1);
            let next = Block(at.0 + 2);
            block(&mut function, at, invoke(action, next, fault));
            block(
                &mut function,
                fault,
                MirInstruction::Jump {
                    target: next,
                    edge_args: None,
                },
            );
            at = next;
        }
        block(
            &mut function,
            at,
            MirInstruction::ReturnFault { fault_frame: FRAME },
        );
    }
    for (step, action) in rows[0].iter().enumerate() {
        let fault = Block(20 * (step.min(rows.len() - 2) as u32 + 1));
        let normal = if step + 1 == rows[0].len() {
            CONTINUE
        } else {
            Block(step as u32 + 1)
        };
        block(
            &mut function,
            Block(step as u32),
            invoke(action, normal, fault),
        );
    }
    function
}

#[test]
fn replacement_cleanup_checks_independent_normal_and_fault_sequences() {
    use super::super::super::super::root_cleanup_graph::ordered_paths;

    let old = InvokeOperation::String(Text::End { value: ValueId(1) });
    let new = InvokeOperation::String(Text::End { value: ValueId(2) });
    let first = InvokeOperation::DynamicCarrierEnd {
        carrier: ValueId(3),
    };
    let second = InvokeOperation::String(Text::End { value: ValueId(4) });
    let third = InvokeOperation::DynamicCarrierEnd {
        carrier: ValueId(5),
    };
    let younger_carrier = InvokeOperation::DynamicCarrierEnd {
        carrier: ValueId(6),
    };
    let younger_text = InvokeOperation::String(Text::End { value: ValueId(7) });
    let action = |operation: &InvokeOperation| HomeCleanupActionV1::from(operation.clone());
    let temp = [&first, &second, &third];
    let (legacy_normal, legacy_faults) = expected_terminal_cleanup(
        temp.into_iter()
            .chain([&new, &younger_carrier, &younger_text, &old])
            .map(action)
            .collect(),
        vec![0, 1, 2],
        Some(&action(&old)),
        true,
    )
    .unwrap();
    assert_eq!(legacy_normal, [&old, &first, &second, &third].map(action));
    assert_eq!(
        legacy_faults[0],
        [
            &first,
            &second,
            &third,
            &new,
            &younger_carrier,
            &younger_text
        ]
        .map(action)
    );
    assert_eq!(
        legacy_faults[1],
        [&second, &third, &younger_carrier, &younger_text, &new].map(action)
    );

    // The target order is spelled out independently of the compiler and the
    // verifier. A Fault before the old End still owes that old Home.
    let rows = [
        vec![&first, &second, &third, &old],
        vec![&second, &third, &new, &younger_carrier, &younger_text, &old],
        vec![&third, &new, &younger_carrier, &younger_text, &old],
        vec![&new, &younger_carrier, &younger_text, &old],
        vec![&new, &younger_carrier, &younger_text],
    ]
    .map(|row| row.into_iter().cloned().collect::<Vec<_>>());
    let normal: Vec<_> = rows[0].iter().map(action).collect();
    let residuals: Vec<Vec<_>> = rows[1..]
        .iter()
        .map(|row| row.iter().map(action).collect())
        .collect();
    let verify = |function: &MirFunction| {
        ordered_paths::validate_to_continuation_v2(
            function,
            ENTRY,
            CONTINUE,
            &normal,
            &residuals,
            Some(FRAME),
            &mut |_, operation| Ok(operation.clone()),
            &BTreeSet::new(),
            &mut |_, _, _| Ok(true),
            None,
        )
    };
    verify(&replacement_mir(&rows)).expect("original replacement rows");
    for (row, offsets) in [(0, [0, 1, 3]), (1, [0, 2, 5])] {
        for offset in offsets {
            for duplicate in [false, true] {
                let mut changed = rows.clone();
                if duplicate {
                    let original = changed[row][offset].clone();
                    changed[row].insert(offset, original);
                } else {
                    changed[row].remove(offset);
                }
                assert!(
                    verify(&replacement_mir(&changed)).is_err(),
                    "row {row}, offset {offset}, duplicated={duplicate}"
                );
            }
        }
        for (a, b) in [(0, 1), (offsets[1], offsets[2])] {
            let mut changed = rows.clone();
            changed[row].swap(a, b);
            assert!(
                verify(&replacement_mir(&changed)).is_err(),
                "reordered Ends in row {row}"
            );
        }
        let mut changed = rows.clone();
        changed[row][0] = younger_carrier.clone();
        assert!(
            verify(&replacement_mir(&changed)).is_err(),
            "a different Home in row {row}"
        );
    }
    let mut early_new = rows.clone();
    early_new[0].insert(1, new.clone());
    assert!(
        verify(&replacement_mir(&early_new)).is_err(),
        "Normal cannot End the new Home"
    );
    for at in [ENTRY, Block(20)] {
        let mut changed = replacement_mir(&rows);
        let Some(MirInstruction::Invoke { fault_frame, .. }) =
            changed.blocks.get_mut(&at).unwrap().terminator.as_mut()
        else {
            panic!("End block")
        };
        *fault_frame = ValueId(101);
        assert!(verify(&changed).is_err(), "replaced fault_frame in {at:?}");
    }
}
