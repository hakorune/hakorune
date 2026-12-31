//! Real child Forwarded source and synthetic physical finishing; ABI remains closed.
use super::super::super::super::physical_boundary::PhysicalBoundary;
use super::super::super::super::RootLifecyclePrefixBindingGroupV1;
use super::super::super::{RootHomeExitEntry, RootHomeExitProgress};
use super::terminal_tests::function;
use super::*;
use super::super::super::RootSourceIdentityV1;
use crate::mir::normal_callable_semantic_package::OrdinaryNewClaimLedgerV1;
use crate::mir::resolved_semantics::SourceStmtSiteV1;
use std::rc::Rc;

type Fixture = (
    Rc<OrdinaryNewClaimLedgerV1>,
    SourceStmtSiteV1,
    Rc<EmittedLexicalCallProjectionV1>,
    crate::mir::MirFunction,
    Vec<Binding>,
);

fn fixture() -> Fixture {
    fixture_at(BasicBlockId(0))
}

fn fixture_at(copy_block: BasicBlockId) -> Fixture {
    let text = "box Transport { birth() {} probe(p): i64 { return 0 } forward(q): i64 { local alias = q local recv = new Transport() local out = recv.probe(alias) return 0 } } static box Main { main() { local recv = new Transport() local out = recv.forward(true) return 0 } }";
    let package = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog(text).unwrap();
    let (prepared, row, source, ledger, exit, copies) =
        crate::mir::builder::lexical_call_projection_forwarded_fixture(package, copy_block);
    let call = prepared
        .materialize_with_ledger(row.call_site().owner(), &row, &source, &ledger)
        .unwrap();
    assert_eq!(call.args, vec![ValueId(73)]);
    let packet = Rc::new(EmittedLexicalCallProjectionV1::new(
        row,
        prepared,
        (
            BasicBlockId(10),
            MirInstruction::Invoke {
                operation: InvokeOperation::Call {
                    call,
                    result: InvokeCallResultKind::I64,
                },
                fault_frame: ValueId(900),
                normal_landing: BasicBlockId(11),
                fault_landing: BasicBlockId(12),
            },
        ),
        (
            BasicBlockId(11),
            MirInstruction::InvokeNormalResult {
                invoke_block: BasicBlockId(10),
                dst: ValueId(901),
            },
        ),
    ));
    let (mut physical, _, cleanup) = function(&packet, &[]);
    for (block, copy) in &copies {
        physical
            .blocks
            .get_mut(block)
            .unwrap()
            .add_instruction(copy.clone());
    }
    let group = RootLifecyclePrefixBindingGroupV1::new(
        packet.call_site().clone(),
        vec![
            packet.invoke.clone(),
            packet.projection.value().unwrap().clone(),
        ],
        Some(Rc::clone(&packet)),
    )
    .unwrap();
    ledger.root_local_call_bindings.borrow_mut()
        .entry(packet.call_site().owner()).or_default().push(group.clone());
    ledger.root_exits.borrow_mut().insert(
        (packet.call_site().owner(), exit.clone().into()),
        RootHomeExitProgress::Emitted {
            order: super::super::RootHomeCleanupOrderV1::ordinary(Vec::new()).unwrap(),
            origins: vec![],
            bindings: cleanup,
            entry: RootHomeExitEntry::Plain {
                local_bindings: vec![group],
            },
        },
    );
    (ledger, exit, packet, physical, copies)
}

#[test]
fn source_forwarded_child_copy_is_captured_once_and_validated_at_finish() {
    let (ledger, _, packet, physical, copies) = fixture();
    let owner = packet.call_site().owner();
    assert_ne!(ledger.root_owner().unwrap(), owner);
    let dependencies = packet.copy_dependencies(&ledger).unwrap();
    assert_eq!(
        dependencies,
        vec![(packet.call_site().clone(), copies[0].clone())]
    );
    let bindings = ledger.lifecycle_bindings(owner, CallValidationContextV1::Lowering(&ledger)).unwrap();
    assert_eq!(
        bindings
            .iter()
            .filter(|binding| *binding == &copies[0])
            .count(),
        1
    );
    let boundary = PhysicalBoundary::capture_with_source_loop_roles_v2(&physical, &bindings, &[], &[], &Default::default(), &[], &[]).unwrap();
    let mut projection = boundary.project(&physical).unwrap();
    boundary
        .validate_complete(&physical, &mut projection, &bindings)
        .unwrap();
    ledger
        .validate_forwarded_copies(owner, &physical, &projection)
        .unwrap();
}

#[test]
fn source_forwarded_child_finish_refuses_missing_changed_and_duplicate_copy() {
    for mutation in 0..3 {
        let (ledger, _, packet, mut physical, copies) = fixture();
        let owner = packet.call_site().owner();
        let bindings = ledger.lifecycle_bindings(owner, CallValidationContextV1::Lowering(&ledger)).unwrap();
        let boundary = PhysicalBoundary::capture_with_source_loop_roles_v2(&physical, &bindings, &[], &[], &Default::default(), &[], &[]).unwrap();
        let projection = boundary.project(&physical).unwrap();
        let block = physical.blocks.get_mut(&copies[0].0).unwrap();
        let index = block
            .instructions
            .iter()
            .position(|i| i == &copies[0].1)
            .unwrap();
        match mutation {
            0 => {
                block.instructions.remove(index);
            }
            1 => {
                block.instructions[index] = MirInstruction::Copy {
                    dst: ValueId(73),
                    src: ValueId(999),
                };
            }
            _ => block.instructions.push(copies[0].1.clone()),
        }
        assert!(ledger
            .validate_forwarded_copies(owner, &physical, &projection)
            .unwrap_err()
            .contains("forwarded-copy/finished-unique"));
    }
}

#[test]
fn source_forwarded_copy_survives_block_contraction_and_original_packet_rebind() {
    let (ledger, _, packet, mut finished, copies) = fixture_at(BasicBlockId(10));
    let owner = packet.call_site().owner();
    let bindings = ledger.lifecycle_bindings(owner, CallValidationContextV1::Lowering(&ledger)).unwrap();
    let boundary = PhysicalBoundary::capture_with_source_loop_roles_v2(&finished, &bindings, &[], &[], &Default::default(), &[], &[]).unwrap();
    let child = finished.blocks.remove(&BasicBlockId(10)).unwrap();
    let entry = finished.blocks.get_mut(&BasicBlockId(0)).unwrap();
    entry.instructions.extend(child.instructions);
    entry.terminator = child.terminator;
    let MirInstruction::InvokeNormalResult { invoke_block, .. } = &mut finished
        .blocks
        .get_mut(&BasicBlockId(11))
        .unwrap()
        .instructions[0]
    else {
        panic!("normal result");
    };
    *invoke_block = BasicBlockId(0);
    let mut projection = boundary.project(&finished).unwrap();
    boundary
        .validate_complete(&finished, &mut projection, &bindings)
        .unwrap();
    ledger
        .validate_forwarded_copies(owner, &finished, &projection)
        .unwrap();
    assert_eq!(
        projection
            .binding(copies[0].0, &copies[0].1)
            .unwrap()
            .unwrap()
            .0,
        BasicBlockId(0)
    );
    assert_eq!(
        packet.copy_dependencies(&ledger).unwrap()[0].1 .0,
        BasicBlockId(10)
    );
    ledger
        .validate_forwarded_copies(owner, &finished, &projection)
        .unwrap();
}

#[test]
fn finalized_call_visitor_lends_original_borrowed_discard_with_synthetic_physical_finish() {
    use crate::mir::normal_callable_semantic_package::FinalizedLexicalCallContextV1 as Context;
    use crate::mir::resolved_semantics::home_new_prefix::LocalCallArgumentV1;

    let (completed, ledger) = crate::mir::builder::lexical_call_projection_document_completion_fixture(
        "box Transport {
            birth() {}
            probe(p): i64 { return 0 }
            forward(q): i64 {
                local alias = q
                local recv = new Transport()
                recv.probe(alias)
                return 0
            }
        }
        static box Main {
            main() {
                local recv = new Transport()
                local out = recv.forward(true)
                return 0
            }
        }",
    );
    let (_, mut module, finish) = completed.into_artifact_parts();
    crate::mir::passes::simplify_cfg::simplify(&mut module);
    let (handoff, _) = finish(&module).unwrap();
    let handoff = handoff.unwrap();
    let source = handoff.root_source().unwrap();

    let mut visited = None;
    source.visit_finalized_lexical_call_nodes_v1(&module,
        |owner, context, original, arguments, function, coordinate, copies| {
            let Context::Discard { group_site } = context else { return Ok(()); };
            assert_eq!(group_site, original.call_site());
            assert_ne!(owner, ledger.root_owner().unwrap());
            let retained = source.local_calls[&owner].iter()
                .find(|group| group.site() == group_site).unwrap().lexical().unwrap();
            assert!(std::ptr::eq(original, retained));
            assert!(ledger.lexical_i64_call_source(group_site).unwrap().local_binding().is_none());
            assert!(matches!(arguments, [LocalCallArgumentV1::BorrowedActual { ordinal: 0, .. }]));
            let [(original_copy, finished_copy)] = copies else { panic!("one forwarded Copy"); };
            let MirInstruction::Copy { src, .. } = original_copy.1 else { panic!("forwarded Copy"); };
            assert_eq!(src, function.params[1]);
            assert_eq!(function.blocks[&finished_copy.0].instructions[finished_copy.1], original_copy.1);
            let MirInstruction::Invoke { fault_landing, .. } = function.blocks[&coordinate.0]
                .all_instructions().nth(coordinate.1).unwrap()
            else { panic!("discarded Call Invoke"); };
            assert!(visited.replace((owner, function.signature.name.clone(), *fault_landing,
                original_copy.clone(), *finished_copy)).is_none());
            Ok(())
        }).unwrap();
    let (owner, child_symbol, fault_landing, original, finished) = visited.expect("one borrowed Discard");
    let dst = original.1.dst_value().unwrap();

    // The lender must reject changes before entering the callback, even though
    // optional aliases have their own omission permissions.
    for mutation in 0..3 {
        let mut changed = module.clone();
        let function = changed.functions.get_mut(&child_symbol).unwrap();
        match mutation {
            0 => { function.blocks.get_mut(&finished.0).unwrap().instructions.remove(finished.1); }
            1 => function.blocks.get_mut(&fault_landing).unwrap().instructions.push(original.1.clone()),
            _ => function.params.push(dst),
        }
        let error = source
            .visit_finalized_lexical_call_nodes_v1(&changed, |_, _, _, _, _, _, _| {
                panic!("invalid mandatory Copy must not be lent")
            })
            .unwrap_err();
        let reason = if mutation == 2 {
            "physical-boundary/control-parameter-collision"
        } else {
            "physical-boundary/control-producer-unique"
        };
        assert!(error.contains(reason), "{error}");
    }
    let actual = module.functions.get(&child_symbol).unwrap();
    let mut aliases = 0;
    source
        .with_borrowed_ordinary_alias_copies_v1(owner, actual, |_, _, _, _, value, copies| {
            assert_eq!(value, dst);
            assert_eq!(copies.len(), 1);
            let (binding, coordinate) = source
                .borrowed_ordinary_alias_finished_copy_v1(owner, actual, &copies[0])
                .unwrap()
                .expect("mandatory forwarded alias Copy must survive");
            assert_eq!(coordinate, finished);
            assert_eq!(actual.blocks[&coordinate.0].instructions[coordinate.1], binding.1);
            assert_eq!(binding.1, original.1);
            aliases += 1;
            Ok(())
        })
        .unwrap();
    assert_eq!(aliases, 1);
    let mut foreign = actual.clone();
    foreign.signature.name.push_str("-foreign");
    assert!(source
        .with_borrowed_ordinary_alias_copies_v1(owner, &foreign, |_, _, _, _, _, _| panic!(
            "foreign function must not obtain alias proofs"
        ))
        .unwrap_err()
        .contains("finished-function"));
}

/// TASK4-ROOTSOURCE-S0: the retained handoff must stay sound when the
/// relation map is actually empty — checked births and local-call groups
/// are legitimate source evidence without a terminal. The explicit owner
/// field is the identity authority; `result_abi` honestly reports `None`
/// so the unchanged result boundary rejects.
#[test]
fn empty_terminal_root_source_keeps_verified_owner_without_abi() {
    use super::super::super::super::FinalizedRootSourceHandoffV1;
    let (ledger, _, packet, _, _) = fixture();
    let owner = ledger.root_owner().unwrap();
    assert_ne!(owner, packet.call_site().owner());
    let group = RootLifecyclePrefixBindingGroupV1::new(
        packet.call_site().clone(),
        vec![
            packet.invoke.clone(),
            packet.projection.value().unwrap().clone(),
        ],
        Some(Rc::clone(&packet)),
    )
    .unwrap();
    let source = FinalizedRootSourceHandoffV1 {
        ledger: Rc::clone(&ledger),
        identity: RootSourceIdentityV1::AppMain(
            ledger.app_main_identity.as_ref().unwrap().clone()),
        owner: Some(owner),
        terminals: Default::default(),
        call_entries: Default::default(),
        local_calls: [(owner, vec![group])].into(),
        construction: Vec::new(),
    };
    assert_eq!(source.owner(), Some(owner));
    assert!(source
        .result_abi(&crate::mir::MirModule::new("empty".into()))
        .unwrap()
        .is_none());
    assert_eq!(
        source.local_call_binding_groups().count(),
        1,
        "the lexical group survives an empty terminal map"
    );
}

/// Finish the original Borrowed callee for the two synthetic visitor fixtures.
pub(super) fn publish_borrowed_visitor_callee(
    module: &mut crate::mir::MirModule,
    source: &super::super::super::super::FinalizedRootSourceHandoffV1,
    packet: &EmittedLexicalCallProjectionV1,
) {
    use super::super::super::super::ChildPhysicalValidation;
    use crate::mir::{ConstValue, EffectMask, MirFunction, MirType};
    use hakorune_mir_ir::PhysicalCallableLaneCarrierV1::{BorrowedTaggedValue, ExistingCallableI64};

    let original = packet.original_source();
    let key = original.target().clone();
    let owner = original.callee_owner();
    let [actual] = source.borrowed_packet_actuals_v1(packet).unwrap().unwrap() else {
        panic!("each fixture has exactly one Borrowed argument");
    };
    assert_eq!(actual.ordinal, 0);
    let symbol = key.mir_symbol_projection();
    let entry = BasicBlockId(0);
    let mut callee = crate::mir::test_support::function(
        symbol.clone(),
        vec![MirType::Box(key.owner().into()), MirType::Unknown],
        MirType::Integer,
        EffectMask::PURE,
        entry,
    );
    let formal = ValueId(1);
    let result = ValueId(2);
    callee.params = vec![ValueId(0), formal];
    callee.metadata.physical_param_carriers =
        Some(vec![ExistingCallableI64, BorrowedTaggedValue].into_boxed_slice());
    let body = callee.blocks.get_mut(&entry).unwrap();
    body.add_instruction(MirInstruction::Const { dst: result, value: ConstValue::Integer(0) });
    body.set_terminator(MirInstruction::Return { value: Some(result) });

    let boundary = PhysicalBoundary::capture_with_source_loop_roles_v2(&callee, &[], &[], &[], &Default::default(), &[], &[]).unwrap();
    let mut projection = boundary.project(&callee).unwrap();
    boundary.validate_complete(&callee, &mut projection, &[]).unwrap();
    source.ledger.record_borrowed_ordinary_entry_values_v1(
        owner, Ok(vec![(actual.ordinal, actual.formal, formal)].into_boxed_slice()),
    ).unwrap();
    assert!(source.ledger.child_physical_validation.borrow_mut().insert(
        owner, ChildPhysicalValidation::FinishingChecked { symbol, projection },
    ).is_none());
    module.add_cataloged_box_method(key, callee).unwrap();
}
