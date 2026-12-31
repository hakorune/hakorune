//! Source authority for partial Birth cleanup, independent of MIR order.
use super::super::OwnedFieldChildKindV1;
use super::issue_with_brand_catalog;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;

#[test]
fn construction_store_fault_inventory_is_prior_committed_source_order() {
    for class in ["Inner", "ArrayBox", "literal-text"] {
        let source = if class == "literal-text" {
            "box Holder { init { left, right, marker }
                birth() { me.left = \"\" me.right = \"雪🐱\" me.marker = 0 } }
                static box Main { main() { local holder = new Holder() return 0 } }"
                .to_owned()
        } else {
            format!(
                "box Inner {{ value: i64 = 0 birth() {{ }} }}
             box Holder {{
                 left: {class} = new {class}()
                 right: {class} = new {class}()
                 marker: i64 = 0
                 birth() {{ }}
             }}
             static box Main {{ main() {{ local holder = new Holder() return 0 }} }}"
            )
        };
        let package = issue_with_brand_catalog(&source).unwrap();
        let rows = package.ordinary_new_claim_ledger.pending_claims_for_test();
        let claims: Vec<_> = rows.values().collect();
        let [claim] = claims.as_slice() else {
            panic!("one Holder claim: {claims:?}")
        };
        let plan = claim.core().construction().as_ref().unwrap();
        let stores = plan.stores();
        assert_eq!(stores.len(), 3);
        for (store, expected) in stores.iter().zip([vec![], vec![0], vec![1, 0]]) {
            let actual: Vec<_> = store
                .fault_discharge()
                .iter()
                .map(|child| child.field.declaration_ordinal())
                .collect();
            assert_eq!(actual, expected);
            for child in store.fault_discharge() {
                assert_eq!(
                    matches!(
                        child.kind,
                        OwnedFieldChildKindV1::Residence(
                            crate::mir::instruction::FieldResidenceEndModeV1::ArrayResidence
                        )
                    ),
                    class == "ArrayBox"
                );
            }
        }
    }
}

#[test]
fn caller_provided_object_store_seals_prior_owned_cleanup() {
    let package = issue_with_brand_catalog(
        "box Inner { value: i64 = 0 birth() { } }
         box Holder { left: Inner = new Inner() right: ArrayBox = new ArrayBox()
             inner: Inner marker: i64
             birth(inner) { me.inner = inner me.marker = 1 } }
         static box Main { main() {
             local inner = new Inner() local holder = new Holder(inner) return 0
         } }",
    )
    .expect("valid source retains caller-provided object construction");
    let rows = package.ordinary_new_claim_ledger.pending_claims_for_test();
    let claim = rows
        .values()
        .find(|claim| claim.core().class() == "Holder")
        .expect("Holder source claim");
    // The provided child moves only on Birth Normal; Fault still owes it.
    assert_eq!(claim.home_prefix().unwrap().prior_homes().len(), 1);
    assert!(claim.home_prefix().unwrap().normal_homes().is_empty());
    let plan = claim.core().construction().as_ref().unwrap();
    assert_eq!(plan.stores().len(), 4);
    for (store, expected) in plan
        .stores()
        .iter()
        .zip([vec![], vec![0], vec![1, 0], vec![1, 0]])
    {
        assert_eq!(
            store
                .fault_discharge()
                .iter()
                .map(|child| child.field.declaration_ordinal())
                .collect::<Vec<_>>(),
            expected
        );
    }
    assert!(matches!(
        plan.stores()[2].rhs(),
        super::super::ConstructionStoreRhsV1::Parameter {
            provided: Some(_),
            ..
        }
    ));
    let children = claim
        .core().children()
        .expect("Normal parent End keeps all residences");
    assert_eq!(
        children
            .iter()
            .map(|child| child.field.declaration_ordinal())
            .collect::<Vec<_>>(),
        vec![0, 1, 2]
    );
    let duplicated = issue_with_brand_catalog(
        "box Inner { value: i64 = 0 birth() { } }
         box Holder { left: Inner right: Inner
             birth(inner) { me.left = inner me.right = inner } }
         static box Main { main() { local inner = new Inner()
             local holder = new Holder(inner) return 0 } }",
    )
    .unwrap();
    assert!(
        duplicated
            .ordinary_new_claim_ledger
            .pending_claims_for_test()
            .values()
            .find(|claim| claim.core().class() == "Holder")
            .unwrap()
            .core().construction()
            .is_err(),
        "one provided Home cannot become two owning fields"
    );
}

#[test]
fn allocation_only_local_new_releases_home_without_initializing_fields() {
    use crate::mir::{instruction::InvokeOperation, MirInstruction};
    let _ring0 = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    // A later allocation belongs to read-time cleanup, even though the
    // earlier writer that proves field readiness did not yet observe it.
    for (expression, expected) in [
        ("p.left", None),
        ("p.left + 1", Some(crate::mir::BinaryOp::Add)),
        ("p.left - 1", Some(crate::mir::BinaryOp::Sub)),
        ("p.left / 2", Some(crate::mir::BinaryOp::Div)),
    ] {
        let text = format!(
            "box Pair {{ left: i64 right: i64 }} static box Main {{ main() {{
            local p = new Pair() p.left = 7 local q = new Pair()
            local x = {expression} return x }} }}"
        );
        let package = issue_with_brand_catalog(&text).unwrap();
        let ledger = &package.ordinary_new_claim_ledger;
        let completion = ledger.root_completion_for_test();
        let flow = completion.cleanup().root_flow().unwrap();
        let required: Vec<_> = flow.source_expression_fields().collect();
        let [required] = required.as_slice() else {
            panic!("one original read: {expression}")
        };
        let writer = required.request().owned_ready.as_ref().unwrap().frame();
        assert_eq!(
            writer.prior_homes(),
            &[LiveHomeV1::Stable(required.request().home)]
        );
        let claims = ledger.pending_claims_for_test();
        let homes: Vec<_> = claims
            .values()
            .map(|claim| LiveHomeV1::Stable(claim.home_prefix().as_ref().unwrap().destination()))
            .collect();
        assert_eq!(
            required.prior_homes(),
            homes.as_slice(),
            "current allocation order: {expression}"
        );
        assert_eq!(
            required.prior_homes().len(),
            2,
            "q must join read Fault cleanup"
        );
        let original = flow
            .expression_plans()
            .iter()
            .find(|plan| std::rc::Rc::ptr_eq(plan.source(), required.plan()))
            .unwrap();
        // The operation itself is the read's own evaluation; a Sub or Div
        // root also keeps its same-node scalar source.
        // The read's plan is retained; a plain field read has no evaluation
        // and so no binary operation.
        assert!(std::rc::Rc::ptr_eq(original.source(), required.plan()));
        let evaluation = flow
            .expression_plans()
            .iter()
            .filter(|plan| std::rc::Rc::ptr_eq(plan.source(), required.plan()))
            .find_map(|plan| plan.evaluation());
        let binaries: Vec<_> = evaluation
            .map(|evaluation| evaluation.operations().iter()
                .filter(|operation| operation.source().nodes()[operation.node()].binary().is_some())
                .collect())
            .unwrap_or_default();
        match expected {
            None => assert!(binaries.is_empty(), "{expression}"),
            Some(op) => {
                let [root] = binaries.as_slice() else {
                    panic!("one root operation: {expression}")
                };
                assert_eq!(root.node(), 0);
                assert_eq!(root.integer_operator_v1(), Some(op));
                match root.scalar_source_v1() {
                    None => assert_eq!(op, crate::mir::BinaryOp::Add, "{expression}"),
                    Some(scalar) => {
                        assert_ne!(op, crate::mir::BinaryOp::Add, "{expression}");
                        assert_eq!(scalar.integer_operator_v1(), Some(op));
                        assert_eq!(
                            scalar.initializer().unwrap().initializer_site(),
                            Some(scalar.binary().site())
                        );
                        assert_eq!(scalar.plan().nodes()[0].binary(), Some(scalar.binary()));
                    }
                }
            }
        }
        assert!(binaries
            .iter()
            .all(|operation| std::rc::Rc::ptr_eq(operation.source(), required.plan())));
    }
    hakorune_runtime::test_support::with_env_var("NYASH_MACRO_DERIVE", "", || {
        let request = |text: &str| {
            let source = crate::mir::test_support::callable_source(
                text,
                crate::parser::ParserBuildConfig::default(),
            );
            crate::mir::NormalCompileRequestV1::for_mir_mode_callable_source(
                source,
                None,
                Default::default(),
            )
        };
        let compile =
            |text: &str| crate::mir::MirCompiler::with_options(false).compile_normal(request(text));
        let result = compile("box Pair { left: i64 right: i64 } static box Main { main() { local p = new Pair() return 0 } }").unwrap();
        assert!(
            result.verification_result.is_ok(),
            "{:?}",
            result.verification_result
        );
        let main = result.module.get_function("main").unwrap();
        let operations: Vec<_> = main
            .blocks
            .values()
            .flat_map(|block| block.all_instructions())
            .filter_map(|row| match row {
                MirInstruction::Invoke { operation, .. } => Some(operation),
                _ => None,
            })
            .collect();
        assert_eq!(
            operations
                .iter()
                .filter(|op| matches!(op, InvokeOperation::NewBox { .. }))
                .count(),
            1
        );
        assert_eq!(
            operations
                .iter()
                .filter(|op| matches!(op, InvokeOperation::HomeRelease { .. }))
                .count(),
            1
        );
        assert!(!operations.iter().any(|op| matches!(
            op,
            InvokeOperation::ReclaimUnpublished { .. }
                | InvokeOperation::FieldSet { .. }
                | InvokeOperation::FieldGet { .. }
        )));
        for suffix in [
            "return p.left",
            "local x = p.left return 0",
            "return p.left + 1",
            "local q = p return q.left",
            "local q = p local r = q return r.left",
            "local q = null q = p return q.left",
            "return p.left.missing",
            "print(p.left) return 0",
            "if p.left > 0 { return 1 } return 0",
            "if p.left { return 1 } return 0",
            "if (p.left * 2) > 0 { return 1 } return 0",
            "if (p.left & 1) > 0 { return 1 } return 0",
            "local q = p if q.left > 0 { return 1 } return 0",
        ] {
            let text = format!("box Pair {{ left: i64 right: i64 }} static box Main {{ main() {{ local p = new Pair() {suffix} }} }}");
            assert!(
                compile(&text).is_err(),
                "allocation never makes an unwritten field readable: {suffix}"
            );
        }
        let mut failures = Vec::new();
        for suffix in [
            "p.left = 7 return p.left",
            "p.left = 7 p.left = 9 return p.left",
            "p.left = 7 p.right = 11 return p.left + p.right",
            "p.left = 7 local x = p.left return x",
            "p.left = 7 local x = p.left + 1 return x",
            "p.left = 7 local q = new Pair() local x = p.left + 1 return x",
            "p.left = 7 p.right = p.left + 1 return p.right",
            "p.left = 7 local q = new Pair() p.right = p.left + 1 return p.right",
        ] {
            let text = format!("box Pair {{ left: i64 right: i64 }} static box Main {{ main() {{ local p = new Pair() {suffix} }} }}");
            let result = match compile(&text) {
                Ok(result) => result,
                Err(error) => {
                    failures.push(format!("MIR {suffix}: {error}"));
                    continue;
                }
            };
            assert!(
                result.verification_result.is_ok(),
                "{suffix}: {:?}",
                result.verification_result
            );
            let published = crate::mir::MirCompiler::with_options(false)
                .compile_normal_with_published(
                    request(&text),
                    |view, verification| -> Result<(), String> {
                        assert!(verification.is_ok(), "{suffix}: {verification:?}");
                        view.issue_lifecycle_physical_abi_input()?;
                        if suffix.contains("local x") || suffix.contains("p.right = p.left") {
                            let source = view.retained_root_source().expect("original read source");
                            let function = view.module().get_function("main").unwrap();
                            let (read_block, read) = function
                                .blocks
                                .iter()
                                .find_map(|(block, body)| {
                                    body.all_instructions()
                                        .find(|row| {
                                            matches!(
                                                row,
                                                MirInstruction::Invoke {
                                                    operation: InvokeOperation::FieldGet { .. },
                                                    ..
                                                }
                                            )
                                        })
                                        .map(|row| (*block, row.clone()))
                                })
                                .or_else(|| {
                                    function.blocks.iter().find_map(|(block, body)| {
                                        body.all_instructions()
                                            .find(|row| {
                                                matches!(
                                                    row,
                                                    MirInstruction::Invoke {
                                                        operation: InvokeOperation::FieldSet { .. },
                                                        ..
                                                    }
                                                )
                                            })
                                            .map(|row| (*block, row.clone()))
                                    })
                                })
                                .expect("a source checked operation owns this Fault edge");
                            let MirInstruction::Invoke {
                                normal_landing,
                                fault_landing,
                                fault_frame,
                                ..
                            } = read
                            else {
                                unreachable!()
                            };
                            for mutation in ["skip-cleanup", "extra-cleanup", "wrong-frame"] {
                                let mut changed = function.clone();
                                match mutation {
                                    "skip-cleanup" => {
                                        let body = changed.blocks.get_mut(&fault_landing).unwrap();
                                        body.set_terminator(MirInstruction::Jump {
                                            target: normal_landing,
                                            edge_args: None,
                                        });
                                        body.successors =
                                            body.successors_from_terminator().into_iter().collect();
                                    }
                                    "extra-cleanup" => {
                                        let body = changed.blocks.get_mut(&fault_landing).unwrap();
                                        body.instructions.push(body.terminator.clone().unwrap());
                                    }
                                    "wrong-frame" => {
                                        let MirInstruction::Invoke {
                                            fault_frame: actual,
                                            ..
                                        } = changed
                                            .blocks
                                            .get_mut(&read_block)
                                            .unwrap()
                                            .terminator
                                            .as_mut()
                                            .unwrap()
                                        else {
                                            panic!("read Invoke")
                                        };
                                        *actual = crate::mir::ValueId(fault_frame.0 + 1000);
                                    }
                                    _ => unreachable!(),
                                }
                                assert!(
                                    source
                                        .with_finished_owned_field_writes_v1(
                                            source.owner().unwrap(),
                                            &changed,
                                            |_| Ok(())
                                        )
                                        .is_err(),
                                    "{suffix}: source rejects {mutation}"
                                );
                            }
                        }
                        Ok(())
                    },
                );
            if let Err(error) = published {
                failures.push(format!("published {suffix}: {error}"));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    });
}
