//! Broken MIR against the expression walk. Each change is made to the emitted
//! function and to the packet's own record alike, as a wrong emitter would.
use super::*;
use crate::mir::instruction::StringInvokeOperation as Text;
use crate::mir::normal_callable_semantic_package::CallValidationContextV1;
use crate::mir::BasicBlockId as Block;

type Row = (Block, MirInstruction);

/// The one Print expression of Main, checked against a changed copy.
fn check(source: &str, change: impl FnOnce(&mut MirFunction, &mut Vec<Row>)) -> Result<(), String> {
    let (completed, ledger) =
        crate::mir::builder::lexical_call_projection_document_completion_fixture(source);
    let (key, module, _, keys, cohort) =
        completed.document_preflight_parts_for_test(false).unwrap();
    let main = key.clone();
    let handoff = ledger
        .seal_finalized_root_birth_handoff(Some(key), &module, &keys, cohort, Vec::new())
        .unwrap();
    let root = handoff.root_source().unwrap();
    let context = CallValidationContextV1::Finalized(root);
    let owner = root.owner().unwrap();
    let packet = root
        .local_calls
        .get(&owner)
        .into_iter()
        .flatten()
        .find_map(|group| group.print_expression())
        .expect("original Print packet");
    let original = module.get_function(&main).unwrap();
    let validate = |function: &MirFunction, rows: &[Row]| {
        let _scope = ledger.physical_validation_scope.open(function, None, false);
        ExpressionPhysicalProjectionRefV1::new(
            packet.contract.evaluation(),
            &packet.values,
            &packet.calls,
            &packet.path_reads,
            &packet.reference_reads,
            rows,
        )
        .validate_continuation_v1(
            context,
            function,
            None,
            &packet.terminal,
            &packet.continuation,
            Default::default(),
        )
        .map(|_| ())
    };
    validate(original, &packet.original).expect("the emitted expression is healthy");
    let mut function = original.clone();
    let mut rows = packet.original.clone();
    change(&mut function, &mut rows);
    validate(&function, &rows)
}

fn put(function: &mut MirFunction, rows: &mut [Row], at: Block, new: MirInstruction) {
    let block = function.blocks.get_mut(&at).unwrap();
    let old = block.terminator.clone().unwrap();
    for row in rows.iter_mut().filter(|row| row.0 == at && row.1 == old) {
        row.1 = new.clone();
    }
    block.set_terminator(new);
}

fn invokes(
    rows: &[Row],
    of: impl Fn(&InvokeOperation) -> bool,
) -> Vec<(Block, InvokeOperation, Block, Block)> {
    rows.iter()
        .filter_map(|(at, row)| match row {
            MirInstruction::Invoke {
                operation,
                normal_landing,
                fault_landing,
                ..
            } if of(operation) => Some((*at, operation.clone(), *normal_landing, *fault_landing)),
            _ => None,
        })
        .collect()
}

const INDEXED: &str = "static box Main { main() { local a = [1, 2, 0] local t = %{\"i\" => 1}
    local i = t.get(\"i\") print(a[a[i]]) return 0 } }";
const TEXTS: &str =
    "static box Main { main() { print((\"a\" + \"b\") + (\"c\" + \"d\")) return 0 } }";

fn is_get(operation: &InvokeOperation) -> bool {
    matches!(operation, InvokeOperation::DynamicArrayGet { .. })
}
fn is_conversion(operation: &InvokeOperation) -> bool {
    matches!(operation, InvokeOperation::DynamicCarrierInteger { .. })
}
fn is_add(operation: &InvokeOperation) -> bool {
    matches!(operation, InvokeOperation::String(Text::Add { .. }))
}

/// Every Invoke of the function that ends `value`, on any road.
fn ends_of(function: &MirFunction, value: ValueId) -> Vec<Block> {
    function
        .blocks
        .iter()
        .filter(|(_, block)| matches!(&block.terminator, Some(MirInstruction::Invoke {
            operation: InvokeOperation::String(Text::End { value: ended }), .. }) if *ended == value))
        .map(|(id, _)| *id)
        .collect()
}

/// The String a recorded Invoke acquires.
fn result_of(rows: &[Row], at: Block) -> ValueId {
    rows.iter()
        .find_map(|(_, row)| match row {
            MirInstruction::InvokeNormalResult { invoke_block, dst } if *invoke_block == at => {
                Some(*dst)
            }
            _ => None,
        })
        .unwrap()
}

/// Two spellings of one read are two nodes; each owns its own result.
#[test]
fn walk_accepts_a_repeated_index_read() {
    check(
        "static box Main { main() { local a = [1, 2] local i = 0 print(a[i] + a[i]) return 0 } }",
        |_, _| {},
    )
    .unwrap();
}

#[test]
fn walk_accepts_a_repeated_string_read() {
    check(
        "static box Main { main() { local a = [\"x\", \"y\"] local i = 1
            print(\"v=\" + a[i] + a[i]) return 0 } }",
        |_, _| {},
    )
    .unwrap();
}

/// The loop body's packet is checked as the document completes.
#[test]
fn walk_accepts_a_repeated_read_in_a_loop() {
    let source = "static box Main { main() { local a = [\"x\", \"y\"] local i = 0
        loop(i < 2) { print(a[i] + a[i]) i = i + 1 } return 0 } }";
    let (completed, ledger) =
        crate::mir::builder::lexical_call_projection_document_completion_fixture(source);
    let (key, module, _, keys, cohort) =
        completed.document_preflight_parts_for_test(false).unwrap();
    ledger
        .seal_finalized_root_birth_handoff(Some(key), &module, &keys, cohort, Vec::new())
        .unwrap();
}

#[test]
fn walk_accepts_the_shared_fault_tails_it_emitted() {
    check(TEXTS, |function, rows| {
        let targets: Vec<_> = invokes(rows, |_| true).iter().map(|row| row.3).collect();
        let mut seen = std::collections::BTreeSet::new();
        let shared = targets.iter().any(|start| {
            let mut at = *start;
            loop {
                if !seen.insert(at) {
                    return true;
                }
                match function.blocks[&at].terminator.as_ref().unwrap() {
                    MirInstruction::Invoke { normal_landing, .. } => at = *normal_landing,
                    MirInstruction::Jump { target, .. } => at = *target,
                    _ => return false,
                }
            }
        });
        assert!(shared, "two Fault roads meet in one tail");
    })
    .unwrap();
}

#[test]
fn walk_refuses_a_missing_index_conversion() {
    let error = check(INDEXED, |function, rows| {
        let (at, _, normal, _) = invokes(rows, is_conversion).pop().unwrap();
        rows.retain(|row| row.0 != at || !matches!(row.1, MirInstruction::Invoke { .. }));
        function
            .blocks
            .get_mut(&at)
            .unwrap()
            .set_terminator(MirInstruction::Jump {
                target: normal,
                edge_args: None,
            });
    })
    .unwrap_err();
    assert!(
        error.contains("print-expression/producer-missing"),
        "{error}"
    );
}

#[test]
fn walk_refuses_an_index_that_is_not_the_conversion_result() {
    let error = check(INDEXED, |function, rows| {
        let carrier = match invokes(rows, is_conversion).pop().unwrap().1 {
            InvokeOperation::DynamicCarrierInteger { carrier } => carrier,
            _ => unreachable!(),
        };
        let (at, operation, ..) = invokes(rows, is_get).pop().unwrap();
        let InvokeOperation::DynamicArrayGet { array, .. } = operation else {
            unreachable!()
        };
        let mut new = function.blocks[&at].terminator.clone().unwrap();
        let MirInstruction::Invoke { operation, .. } = &mut new else {
            unreachable!()
        };
        *operation = InvokeOperation::DynamicArrayGet {
            array,
            index: carrier,
        };
        put(function, rows, at, new);
    })
    .unwrap_err();
    assert!(
        error.contains("print-expression/producer-missing"),
        "{error}"
    );
}

#[test]
fn walk_refuses_a_dropped_string_result_cleanup() {
    let error = check(TEXTS, |function, rows| {
        let value = result_of(rows, invokes(rows, is_add)[0].0);
        for at in ends_of(function, value) {
            let Some(MirInstruction::Invoke { normal_landing, .. }) =
                function.blocks[&at].terminator
            else {
                unreachable!()
            };
            function
                .blocks
                .get_mut(&at)
                .unwrap()
                .set_terminator(MirInstruction::Jump {
                    target: normal_landing,
                    edge_args: None,
                });
        }
    })
    .unwrap_err();
    assert!(
        error.contains("root-cleanup-graph/ordered-path/operation"),
        "{error}"
    );
}

#[test]
fn walk_refuses_a_string_node_that_stops_owning_its_result() {
    let error = check(TEXTS, |function, rows| {
        let (at, operation, ..) = invokes(rows, is_add)[0].clone();
        let InvokeOperation::String(Text::Add { left, .. }) = operation else {
            unreachable!()
        };
        for end in ends_of(function, result_of(rows, at)) {
            let Some(MirInstruction::Invoke { normal_landing, .. }) =
                function.blocks[&end].terminator
            else {
                unreachable!()
            };
            function
                .blocks
                .get_mut(&end)
                .unwrap()
                .set_terminator(MirInstruction::Jump {
                    target: normal_landing,
                    edge_args: None,
                });
        }
        let mut new = function.blocks[&at].terminator.clone().unwrap();
        let MirInstruction::Invoke { operation, .. } = &mut new else {
            unreachable!()
        };
        *operation = InvokeOperation::String(Text::Print { value: left });
        put(function, rows, at, new);
    })
    .unwrap_err();
    assert!(error.contains("print-expression/add-producer"), "{error}");
}

#[test]
fn walk_refuses_an_end_before_the_use() {
    let error = check(TEXTS, |function, rows| {
        let adds = invokes(rows, is_add);
        let value = result_of(rows, adds[0].0);
        // The last Add reads the first result: end it just ahead of that read,
        // and no longer after it.
        for end in ends_of(function, value) {
            let Some(MirInstruction::Invoke { normal_landing, .. }) =
                function.blocks[&end].terminator
            else {
                unreachable!()
            };
            function
                .blocks
                .get_mut(&end)
                .unwrap()
                .set_terminator(MirInstruction::Jump {
                    target: normal_landing,
                    edge_args: None,
                });
        }
        let (at, _, normal, fault_landing) = adds[2].clone();
        let use_row = function.blocks[&at].terminator.clone().unwrap();
        let MirInstruction::Invoke { fault_frame, .. } = use_row else {
            unreachable!()
        };
        let moved = Block(1 + function.blocks.keys().map(|id| id.0).max().unwrap());
        let mut body = crate::mir::BasicBlock::new(moved);
        body.set_terminator(use_row.clone());
        function.add_block(body);
        for row in function
            .blocks
            .get_mut(&normal)
            .unwrap()
            .instructions
            .iter_mut()
            .chain(rows.iter_mut().map(|row| &mut row.1))
        {
            if let MirInstruction::InvokeNormalResult { invoke_block, .. } = row {
                if *invoke_block == at {
                    *invoke_block = moved;
                }
            }
        }
        for row in rows
            .iter_mut()
            .filter(|row| row.0 == at && row.1 == use_row)
        {
            row.0 = moved;
        }
        let end = MirInstruction::Invoke {
            operation: InvokeOperation::String(Text::End { value }),
            fault_frame,
            fault_landing,
            normal_landing: moved,
        };
        function
            .blocks
            .get_mut(&at)
            .unwrap()
            .set_terminator(end.clone());
        rows.push((at, end));
    })
    .unwrap_err();
    assert!(
        error.contains("root-cleanup-graph/ordered-path/operation"),
        "{error}"
    );
}

#[test]
fn walk_refuses_the_cleanup_of_another_node() {
    let error = check(TEXTS, |function, rows| {
        let adds = invokes(rows, is_add);
        let (first, second) = (adds[1].clone(), adds[2].clone());
        assert_ne!(first.3, second.3, "the two nodes owe different cleanups");
        for (at, landing) in [(first.0, second.3), (second.0, first.3)] {
            let mut new = function.blocks[&at].terminator.clone().unwrap();
            let MirInstruction::Invoke { fault_landing, .. } = &mut new else {
                unreachable!()
            };
            *fault_landing = landing;
            put(function, rows, at, new);
        }
    })
    .unwrap_err();
    assert!(
        error.contains("root-cleanup-graph/ordered-path/operation"),
        "{error}"
    );
}
