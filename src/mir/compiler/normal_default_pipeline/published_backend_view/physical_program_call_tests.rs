//! The physical input gate must not export ordinary I64 as a Birth body.
use super::*;
use crate::mir::instruction::InvokeCallResultKind;

#[test]
fn non_unit_call_stays_before_physical_export() {
    for ordinary in [false, true] {
        let callee = if ordinary {
            Callee::Global(
                hakorune_mir_defs::CanonicalGlobalTargetV1::new_static_box_method(
                    "Worker".into(),
                    "run".into(),
                    0,
                )
                .unwrap(),
            )
        } else {
            Callee::BirthConstructor {
                key: hakorune_mir_defs::CanonicalSameModuleCallableKeyV1::birth_constructor(
                    "Worker", 0,
                ),
                receiver: crate::mir::ValueId::new(1),
            }
        };
        let expected_call = MirCall::new(None, callee.clone(), vec![]);
        let instruction = MirInstruction::Invoke {
            operation: InvokeOperation::Call {
                call: expected_call.clone(),
                result: InvokeCallResultKind::I64,
            },
            fault_frame: crate::mir::ValueId::new(0),
            normal_landing: crate::mir::BasicBlockId::new(2),
            fault_landing: crate::mir::BasicBlockId::new(3),
        };
        let expected_site = OrdinaryCallSite {
            call: expected_call.clone(),
            result: InvokeCallResultKind::I64,
        };
        if ordinary {
            assert!(validate_instruction_with_context(None, &instruction, false, std::slice::from_ref(&expected_site), false).is_ok());
            assert!(validate_instruction_with_context(None, &instruction, false, &[], false)
                .unwrap_err()
                .contains("instruction-unsupported"));
        } else {
            assert!(validate_instruction_with_context(None, &instruction, false, &[], false)
                .unwrap_err()
                .contains("instruction-unsupported"));
        }
    }
}

/// XR-4f-1: a capability V4 lacks (`not`) is collected and the projection
/// goes on, so an ordinary call without its sealed row is a broken contract
/// whichever comes first.
#[test]
fn broken_call_evidence_wins_over_a_capability_gap_in_either_order() {
    use crate::mir::{BasicBlock, BasicBlockId, ConstValue, EffectMask, MirType, UnaryOp};
    let not = MirInstruction::UnaryOp { dst: ValueId::new(2), op: UnaryOp::Not, operand: ValueId::new(1) };
    let call = MirInstruction::Invoke {
        operation: InvokeOperation::Call {
            call: MirCall::new(
                None,
                Callee::Global(
                    hakorune_mir_defs::CanonicalGlobalTargetV1::new_static_box_method("Worker".into(), "run".into(), 0)
                        .unwrap(),
                ),
                vec![],
            ),
            result: InvokeCallResultKind::I64,
        },
        fault_frame: ValueId::new(0),
        normal_landing: BasicBlockId(1),
        fault_landing: BasicBlockId(2),
    };
    let issue = |call_first: bool, with_call: bool| {
        let mut function = crate::mir::test_support::function(
            "order".into(),
            vec![],
            MirType::Integer,
            EffectMask::CONTROL,
            BasicBlockId(0),
        );
        let mut entry = BasicBlock::new(BasicBlockId(0));
        entry.instructions.push(MirInstruction::Const { dst: ValueId::new(1), value: ConstValue::Bool(true) });
        if !call_first {
            entry.instructions.push(not.clone());
        }
        entry.set_terminator(if with_call {
            call.clone()
        } else {
            MirInstruction::Jump { target: BasicBlockId(1), edge_args: None }
        });
        function.blocks.insert(entry.id, entry);
        let mut normal = BasicBlock::new(BasicBlockId(1));
        if call_first {
            normal.instructions.push(not.clone());
        }
        normal.set_terminator(MirInstruction::Return { value: Some(ValueId::new(1)) });
        function.blocks.insert(normal.id, normal);
        let mut fault = BasicBlock::new(BasicBlockId(2));
        fault.set_terminator(MirInstruction::Return { value: Some(ValueId::new(1)) });
        function.blocks.insert(fault.id, fault);
        let mut gaps = Vec::new();
        let issued = issue_function_with_module(
            None,
            &function,
            PublishedLifecyclePhysicalFunctionRoleV1::Root { result: CompiledEntryRootResultV1::I64 },
            false,
            &[],
            None,
            Some(&mut gaps),
        )
        .map(|_| ());
        (issued, gaps)
    };
    // Alone, `not` is a collected gap and the function still issues.
    let (issued, gaps) = issue(false, false);
    assert!(issued.is_ok(), "{issued:?}");
    assert_eq!(gaps.len(), 1);
    assert_eq!(gaps[0].requirement, "instruction-unsupported");
    // With the evidence-less call, either order is the broken contract.
    for call_first in [false, true] {
        let (issued, _) = issue(call_first, true);
        let error = issued.unwrap_err();
        assert!(error.contains("instruction-unsupported") && error.contains("instruction=Invoke"), "call_first={call_first}: {error}");
    }
}
