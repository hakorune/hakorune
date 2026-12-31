//! Natural-source correspondence and the selected scalar-edge Stop.
use super::brand_catalog_tests::issue_with_brand_catalog as issue;
use crate::mir::builder::SelectedNormalCallableKeyV1;
use crate::mir::instruction::{InvokeCallResultKind, InvokeOperation};
use crate::mir::{MirBuilder, MirInstruction, MirModule, ValueId};

#[path = "direct_call_handle_result_tests.rs"]
mod handle_result;
#[path = "direct_object_return_physical_tests.rs"]
mod object_return;

#[test]
fn repeated_map_target_fourth_call_installs_under_the_undertaking() {
    // A repeated call to an already-covered callee is one more edge, not
    // a new obligation — the fixed call-count shape bound is gone.
    let package = issue(
        r#"static box Main {
            main() {
                local first = me.helper(10)
                local second = me.middle(20)
                local repeated = me.helper(11)
                local root_map = %{"root" => 1}
                return me.other(30)
            }
            helper(value: i64): i64 { local m = %{"first" => value} return 30 }
            middle(value: i64): i64 { local m = %{"middle" => value} return 30 }
            other(value: i64): i64 { local m = %{"second" => value} return 30 }
        }"#,
    )
    .expect("source facts remain issuable for the bounded rejection");
    let mut context = crate::mir::builder::CompilationContext::new();
    assert!(package.prepare_install(&mut context).is_ok());
}

#[test]
fn sixth_repeated_or_distinct_map_call_installs_under_the_undertaking() {
    for source in [
        r#"static box Main {
            main() {
                local first = me.helper(10)
                local second = me.middle(20)
                local third = me.later(1)
                local fourth = me.extra(2)
                local repeated = me.helper(11)
                local root_map = %{"root" => 1}
                return me.other(30)
            }
            helper(value: i64): i64 { local m = %{"first" => value} return 30 }
            middle(value: i64): i64 { local m = %{"middle" => value} return 30 }
            later(value: i64): i64 { local m = %{"later" => value} return 30 }
            extra(value: i64): i64 { local m = %{"extra" => value} return 30 }
            other(value: i64): i64 { local m = %{"other" => value} return 30 }
        }"#,
        r#"static box Main {
            main() {
                local first = me.helper(10)
                local second = me.middle(20)
                local third = me.later(1)
                local fourth = me.extra(2)
                local fifth = me.fifth_owner(3)
                local root_map = %{"root" => 1}
                return me.other(30)
            }
            helper(value: i64): i64 { local m = %{"first" => value} return 30 }
            middle(value: i64): i64 { local m = %{"middle" => value} return 30 }
            later(value: i64): i64 { local m = %{"later" => value} return 30 }
            extra(value: i64): i64 { local m = %{"extra" => value} return 30 }
            fifth_owner(value: i64): i64 { local m = %{"fifth" => value} return 30 }
            other(value: i64): i64 { local m = %{"other" => value} return 30 }
        }"#,
    ] {
        let package = issue(source).expect("source facts remain issuable for bounded rejection");
        let mut context = crate::mir::builder::CompilationContext::new();
        assert!(package.prepare_install(&mut context).is_ok());
    }
}

#[test]
fn i64_parameter_callee_accepts_scalar_call_arguments() {
    assert!(issue(
        "static box Main { main() { return me.read_k(10) } read_k(k: i64): i64 { return 7 } }"
    )
    .is_ok());
    assert!(issue(
        "static box Main { main() { local x = me.read_k(10) return 0 } read_k(k: i64): i64 { return 7 } }"
    )
    .is_ok());
}

#[test]
fn non_map_local_call_with_prior_home_is_issued_as_lifecycle_call() {
    // A live object Home no longer forces a rejection: the call is sealed as a
    // lifecycle call and its fault path ends the Home (see the end-to-end EXE probes).
    let package = issue(
        "box Page {} static box Main {
         main() { local page = new Page() local first = me.helper(10) return me.helper(20) }
         helper(value: i64): i64 { return value } }",
    )
    .expect("a live object Home does not block the lifecycle seal");
    assert!(package.direct_call_loans.is_some());
}

#[test]
fn non_map_local_call_with_plain_return_issues_one_row() {
    let mut package = issue(
        "static box Main { main() { local first = me.helper(10) return 0 }
         helper(value: i64): i64 { return value } }",
    )
    .unwrap();
    let ledger = &package.ordinary_new_claim_ledger;
    assert!(ledger.call_source_completion().is_none());
    let completion = ledger.root_completion_for_test();
    let locals = completion.cleanup().root_flow().unwrap().local_calls();
    assert_eq!(locals.len(), 1, "the source observation remains present");
    let row = package
        .direct_call_loans
        .as_mut()
        .unwrap()
        .get_mut(completion.owner())
        .unwrap()
        .take_once(completion.owner(), locals[0].site().site().clone())
        .unwrap();
    assert_eq!(row.result(), crate::mir::instruction::InvokeCallResultKind::I64);
}

#[test]
fn map_formal_never_takes_a_scalar_or_local_map_argument() {
    // A `: MapBox` formal needs borrowed map storage. Neither an integer nor
    // a caller-owned Map local may be passed to it through a call.
    for source in [
        "static box Main { main() { local x = me.read_k(10) return 0 } read_k(m: MapBox): i64 { return 7 } }",
        "static box Main { main() { local x = me.read_k(10) return 0 } read_k(m: MapBox): i64 { return m.get(\"k\") } }",
        "static box Main { main() { local m = %{\"k\" => 7} local x = me.read_k(m) return 0 } read_k(m: MapBox): i64 { return m.get(\"k\") } }",
    ] {
        let result = issue(source).map(|package| {
            let mut context = crate::mir::builder::CompilationContext::new();
            package.prepare_install(&mut context).map(|_| ()).map_err(|(_, issue)| issue)
        });
        assert!(
            format!("{result:?}").contains("[freeze:contract][ordinary-new/borrowed-static/"),
            "{source}: {result:?}"
        );
    }
}

fn follow_jumps(
    function: &crate::mir::MirFunction,
    mut id: crate::mir::BasicBlockId,
) -> crate::mir::BasicBlockId {
    for _ in 0..=function.blocks.len() {
        match function.blocks[&id].terminator.as_ref() {
            Some(MirInstruction::Jump { target, .. }) => id = *target,
            _ => return id,
        }
    }
    panic!("cyclic source cleanup");
}

/// Walk one cleanup path from `head` following Jumps and Invoke normal
/// landings until a `Return`/`ReturnFault` exit, collecting every
/// `HomeRelease` operand in path order.
fn cleanup_path_releases(
    function: &crate::mir::MirFunction,
    mut head: crate::mir::BasicBlockId,
) -> Vec<ValueId> {
    let mut released = Vec::new();
    for _ in 0..=function.blocks.len() {
        let block = &function.blocks[&head];
        let mut next = None;
        for instruction in block.all_instructions() {
            match instruction {
                MirInstruction::Jump { target, .. } => next = Some(*target),
                MirInstruction::Invoke {
                    operation,
                    normal_landing,
                    ..
                } => {
                    if let InvokeOperation::HomeRelease { value, .. } = operation {
                        released.push(*value);
                    }
                    next = Some(*normal_landing);
                }
                MirInstruction::Return { .. } | MirInstruction::ReturnFault { .. } => {
                    next = None;
                    break;
                }
                _ => {}
            }
        }
        match next {
            Some(target) => head = target,
            None => return released,
        }
    }
    panic!("cyclic source cleanup");
}
