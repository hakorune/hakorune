//! Original Header/body/targeted exits, with no After grant from assumptions.
use super::*;
use super::SourceLoopRefusalV1 as Refusal;
use crate::mir::resolved_semantics::home_new_prefix::{
    CheckedExpressionReferenceV1 as Reference, CurrentScalarProducerV1 as Producer,
    LocalFieldReadResultV1, NoScalarFieldSourceV1,
};
use crate::mir::resolved_semantics::{
    ResolvedLiteralSourceV1, SourcePathSegmentV1 as P, SourcePathV1,
};

pub(crate) fn assert_original_loop_source_walk_for_test<E: std::fmt::Debug>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    expected_control: bool,
    port: &mut impl FnMut(
        &OwnedExprSiteV1,
        super::super::super::super::BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<super::super::super::super::BorrowedCallArgumentsV1>, E>,
) {
    if expected_control {
        assert_text_join_home_is_decided_at_the_join_even_during_a_loop_read();
    }
    let mut locals = PrefixLocalFlow::new(input);
    for initializer in input.core().expression_source().initializers().take(3) {
        let site = initializer.initializer_site().unwrap();
        if matches!(
            input.core().expression_source().literal(site),
            Some(ResolvedLiteralSourceV1::String(_))
        ) {
            locals.install_static_text(initializer.binding(), site.clone());
        } else {
            locals.install_observed(initializer.binding(), locals.observe(site).unwrap());
        }
    }
    let policy = crate::mir::builder::LoopFactsPolicyFrameV1::from_values(
        false, false, false, false, false, true,
    );
    let loop_site = SourcePathV1::root_body(3).stmt();
    let plan = crate::mir::builder::issue_preissued_callable_loop_source_plan_v1(
        input, &loop_site, policy,
    )
    .unwrap();
    let source = Rc::clone(plan.original_source_v1());
    let body = input.source().root_body().unwrap();
    let statement = input.source().body_stmt(&body, 3).unwrap();
    let mut calls = Vec::new();
    let mut path_calls = BTreeSet::new();
    let mut homes = crate::mir::resolved_semantics::home_new_prefix::HomesV1::entry(Vec::new());
    let mut covered = (0..=3)
        .map(|index| SourcePathV1::root_body(index).stmt())
        .collect();
    let mut walk = crate::mir::resolved_semantics::home_new_prefix::PrefixWalkContext {
        input,
        exit_sites: &BTreeSet::new(),
        selected: &BTreeMap::new(),
        result_sites: &BTreeSet::new(),
        results: &mut BTreeMap::new(),
        exit_homes: &mut BTreeMap::new(),
        maps: &mut Vec::new(),
        local_calls: &mut calls,
        terminal_relations: &mut BTreeMap::new(),
        no_displaced_homes: &mut Vec::new(),
        argument_observations: &mut BTreeMap::new(),
        result_prefixes: &mut BTreeMap::new(),
        map_compatible: &mut |_, _| Ok(false),
        terminal_call: &mut |_| Ok(false),
        local_call_route: &mut |_| Ok(None),
        scalar_field: &mut |requests: &[crate::mir::resolved_semantics::home_new_prefix::LocalFieldReadRequestV1], _| {
            assert!(requests.is_empty());
            Ok(Some(Vec::<LocalFieldReadResultV1>::new()))
        },
        borrowed_actuals: port,
        view_use: &mut |_, _| Ok(false),
        loop_prestate: &mut |_| Ok(None),
        object_return: &mut |_| Ok(None),
    };
    let mut pending = crate::mir::resolved_semantics::home_new_prefix::source_loop::observe(
        &mut walk,
        &statement,
        &source,
        &mut path_calls,
        &mut locals,
        &mut homes,
        &mut covered,
        &mut Vec::new(),
        &mut None,
    )
    .unwrap()
    .0
    .expect("complete original source walk; Recipe/After still owed");
    let summary = &mut pending.summary;
    assert!(Rc::ptr_eq(&summary.source, &source));
    let conditions = summary
        .bool_expressions
        .as_ref()
        .expect("same checked conditions project to closed regions");
    assert_eq!(conditions.len(), 2);
    assert!(conditions[0].matches_frame(&summary.condition));
    assert!(
        !conditions[0].matches_frame(&Rc::new(summary.condition.as_ref().clone())),
        "equal reissued condition is not the retained source frame"
    );
    assert!(conditions[0]
        .operation(
            Vec::new(),
            crate::mir::loop_recipe_contract::LoopValueKeyV1::new(0)
        )
        .is_err());
    assert!(!conditions[0].region().may_fault());
    assert!(conditions[1].region().may_fault());
    assert!(conditions[1].matches_frame(
        summary
            .body_expressions
            .iter()
            .find_map(|plan| plan.condition_frame())
            .unwrap()
    ));
    assert!(
        matches!(
            conditions[1].region().nodes.last(),
            Some(crate::mir::loop_recipe_contract::LoopBoolNodeV1::Or { .. })
        ),
        "preserve original short-circuit operator; no eager Bool arithmetic"
    );
    assert_eq!(
        conditions[1].imports().len(),
        2,
        "each original ch read is a separate import"
    );
    if !expected_control {
        assert!(
            !summary.all_ports_available(),
            "an incomplete execution tree must refuse the whole input"
        );
        assert_eq!(
            summary.control.as_ref().unwrap_err(),
            &"source expression has no checked execution root"
        );
        return;
    }
    assert!(
        summary.all_ports_available(),
        "refused={:?} ports={:?}",
        summary.refused,
        summary
            .ports
            .iter()
            .map(|port| &port.unavailable)
            .collect::<Vec<_>>()
    );
    summary.validate_for_recipe_v1(input).unwrap();
    use super::super::control::CheckedSourceLoopStatementV1 as Control;
    let control = summary
        .control
        .as_ref()
        .expect("same recursive scan closes exact source control");
    assert_eq!(
        control.site,
        input
            .source()
            .child_body_from_stmt(
                &statement,
                crate::mir::resolved_semantics::BodyChildRoleV1::LoopBody
            )
            .unwrap()
            .site()
            .clone()
    );
    assert!(!control.terminated);
    assert_eq!(control.statements.len(), 3);
    assert!(
        matches!(&control.statements[0], Control::Expression { site, frame }
        if site == frame.source().root().statement() && frame.initializer_frame().is_some())
    );
    let Control::If {
        site,
        bundle,
        condition,
        then_body,
        else_body,
        ..
    } = &control.statements[1]
    else {
        panic!("original If")
    };
    assert_eq!(input.core().if_region_bundle(site).unwrap(), bundle);
    assert!(Rc::ptr_eq(condition, conditions[1].frame()));
    assert!(else_body.is_none());
    assert!(then_body.terminated);
    assert_eq!(then_body.statements.len(), 1);
    let Control::Exit { site, record, port } = &then_body.statements[0] else {
        panic!("one original Break")
    };
    assert!(
        matches!(&summary.ports[*port].kind, SourceLoopPortKindV1::Break(original) if original == site)
    );
    assert_eq!(
        input.core().resolved_exit(
            &crate::mir::resolved_semantics::ResolvedExitSiteV1::Statement(site.clone())
        ),
        Some(record)
    );
    assert!(
        matches!(&control.statements[2], Control::Expression { site, frame }
        if site == frame.source().root().statement() && frame.rebind_frame().is_some())
    );
    assert_eq!(summary.headers.len(), 1);
    let basis = summary.headers.values().next().unwrap();
    assert!(Rc::ptr_eq(basis.source(), &source));
    let incoming = summary
        .incoming
        .as_ref()
        .expect("whole original predecessor census");
    assert_eq!(incoming.len(), 1);
    let incoming = &incoming[0];
    assert!(Rc::ptr_eq(&incoming.basis, basis));
    assert_eq!(
        basis
            .flow
            .loop_join(source.site(), basis.binding(), Join::LoopAfter)
            .unwrap()
            .0,
        incoming.after
    );
    assert_eq!(incoming.header_incoming().len(), 2);
    assert_eq!(incoming.after_incoming().len(), 2);
    let backedge = incoming
        .header_incoming()
        .iter()
        .find(|row| row.edge == Edge::Backedge)
        .unwrap();
    assert!(
        matches!(backedge.producer.scalar(), Some(Producer::BindingRebind(frame)) if frame.target() == basis.binding())
    );
    for edge in incoming.after_incoming().iter() {
        assert_eq!(edge.value, basis.header());
        assert_eq!(edge.origin, basis.header());
        assert!(
            matches!(edge.producer.scalar(), Some(Producer::LoopHeader(actual)) if Rc::ptr_eq(actual, basis))
        );
    }
    assert_eq!(summary.ports.len(), 2);
    let mut breaks = 0;
    let mut backedges = 0;
    for port in &summary.ports {
        match &port.kind {
            SourceLoopPortKindV1::Break(site) => {
                breaks += 1;
                assert_eq!(
                    site,
                    &SourcePathV1::root_body(3)
                        .child(P::LoopBody(1))
                        .child(P::IfThen(0))
                        .stmt()
                );
                assert_eq!(port.crossed.len(), 2);
            }
            SourceLoopPortKindV1::Backedge => {
                backedges += 1;
                assert_eq!(port.crossed.len(), 1);
            }
            _ => panic!("unexpected source exit"),
        }
        assert_eq!(port.homes.len(), 1);
        assert_eq!(port.normal_ends.as_ref(), port.homes.as_ref());
        let StoredLocal::Text { acquisition, .. } = &port.locals[&port.normal_ends[0].binding()]
        else {
            panic!("owned substring")
        };
        assert_eq!(
            crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1::Text(acquisition.clone()),
            port.normal_ends[0]
        );
        assert_eq!(
            input
                .core()
                .scope(*port.crossed.last().unwrap())
                .unwrap()
                .kind(),
            ScopeKindV1::LoopBody
        );
    }
    assert_eq!((breaks, backedges), (1, 1));
    {
        let binding = basis.binding();
        let mut header = locals.clone();
        let header_homes = summary.condition.prior_homes();
        let backedge = summary.ports.iter().find(|port| port.kind == SourceLoopPortKindV1::Backedge).unwrap();
        assert_eq!(backedge.verify_next_iteration(&header, header_homes), Ok(()));
        for kind in [SourceLoopPortKindV1::Backedge, SourceLoopPortKindV1::Continue(loop_site.clone())] {
            let mut header = locals.clone();
            let checkpoint = header.stage_source_loop_headers_v1(Rc::clone(&source), &homes, &calls)
                .expect("original Header");
            let mut port = backedge.clone();
            port.kind = kind;
            port.locals.insert(binding, StoredLocal::MovedOut);
            checkpoint.active.ports.borrow_mut().push(port);
            let mut child = header.clone();
            let refused = child.finish_source_loop_headers_v1(
                checkpoint, &header, Rc::clone(&summary.condition), &calls,
            ).expect("retains the source refusal");
            assert!(matches!(
                refused.seal(),
                Err(Refusal::Check("source Loop Header binding unavailable"))
            ));
        }
        let nullable = StoredLocal::ReceivedNullable {
            acquisition: OwnedExprSiteV1::new(input.owner(), summary.condition.source().nodes()[0].site().clone()),
        };
        header.store(binding, nullable.clone());
        header.mark_nonnull(binding);
        let mut port = backedge.clone();
        port.kind = SourceLoopPortKindV1::Continue(loop_site.clone());
        port.locals.insert(binding, StoredLocal::Null);
        assert_eq!(port.verify_next_iteration(&header, header_homes),
            Err("source Loop Header narrowing not preserved"));
        port.locals.insert(binding, nullable);
        port.nonnull.insert(binding);
        assert_eq!(port.verify_next_iteration(&header, header_homes), Ok(()));
        port.locals.insert(binding, StoredLocal::MovedOut);
        port.nonnull.remove(&binding);
        port.kind = SourceLoopPortKindV1::Break(loop_site.clone());
        assert_eq!(port.verify_next_iteration(&header, header_homes), Ok(()));
    }
    // A summary is a complete census, never whichever paths happened to work.
    for removed in 0..summary.ports.len() {
        let mut ports = summary.ports.clone();
        ports.remove(removed);
        assert_eq!(
            verify_incoming(&locals, &source, &summary.headers, &ports, None, &calls).unwrap_err().label(),
            "source Loop predecessor census mismatch"
        );
    }
    let mut ports = summary.ports.clone();
    ports.push(ports[0].clone());
    assert_eq!(
        verify_incoming(&locals, &source, &summary.headers, &ports, None, &calls).unwrap_err().label(),
        "duplicate source Loop port"
    );
    ports.pop();
    for port in &mut ports {
        port.locals.insert(
            basis.binding(),
            StoredLocal::Trivial(Some(SourceScalarKind::Bool)),
        );
    }
    assert_eq!(
        verify_incoming(&locals, &source, &summary.headers, &ports, None, &calls).unwrap_err().label(),
        "source Loop incoming scalar class"
    );
    assert_eq!(
        verify_incoming(
            &locals,
            &source,
            &summary.headers,
            &summary.ports,
            Some(&Refusal::Path(HomePrefixUnavailableV1::PrefixNotCovered(
                loop_site.clone(), Some("first-path-failure"),
            ))),
            &calls
        )
        .unwrap_err(),
        Refusal::Path(HomePrefixUnavailableV1::PrefixNotCovered(
            loop_site.clone(), Some("first-path-failure"),
        ))
    );
    assert_eq!(
        verify_incoming(
            &locals,
            &source,
            &BTreeMap::new(),
            &summary.ports,
            None,
            &calls
        )
        .unwrap_err().label(),
        "source Loop carrier census mismatch"
    );
    let mut ports = summary.ports.clone();
    for port in &mut ports {
        port.covered = Box::new([]);
    }
    assert_eq!(
        verify_incoming(&locals, &source, &summary.headers, &ports, None, &calls).unwrap_err().label(),
        "source Loop incoming producer outside path"
    );
    let references: Vec<_> = summary
        .condition
        .references()
        .values()
        .filter_map(|reference| match reference {
            Reference::Scalar(read) => read.original_read(),
            _ => None,
        })
        .collect();
    assert_eq!(references.len(), 2);
    assert!(references.iter().any(
        |read| matches!(read.producer(), Producer::LoopHeader(actual) if Rc::ptr_eq(actual, basis))
    ));
    let plans = locals.expression_plans();
    assert_eq!(summary.body_expressions.len(), 3);
    assert_eq!(
        summary
            .body_expressions
            .iter()
            .filter(|plan| plan.initializer_frame().is_some())
            .count(),
        1
    );
    assert_eq!(
        summary
            .body_expressions
            .iter()
            .filter(|plan| plan.condition_frame().is_some())
            .count(),
        1
    );
    assert_eq!(
        summary
            .body_expressions
            .iter()
            .filter(|plan| plan.rebind_frame().is_some())
            .count(),
        1
    );
    for retained in summary.body_expressions.iter() {
        let original = plans
            .iter()
            .find(|plan| Rc::ptr_eq(plan.source(), retained.source()))
            .unwrap();
        match (
            retained.initializer_frame(),
            retained.condition_frame(),
            retained.rebind_frame(),
        ) {
            (Some(frame), _, _) => {
                assert!(Rc::ptr_eq(frame, original.initializer_frame().unwrap()))
            }
            (_, Some(frame), _) => assert!(Rc::ptr_eq(frame, original.condition_frame().unwrap())),
            (_, _, Some(frame)) => assert!(Rc::ptr_eq(frame, original.rebind_frame().unwrap())),
            _ => panic!("original checked body root"),
        }
        assert!(
            !Rc::ptr_eq(retained.source(), summary.condition.source()),
            "product must not retain its own inventory slot"
        );
    }
    let rebind = plans.iter().find_map(|plan| plan.rebind_frame()).unwrap();
    assert!(rebind.evaluation().references().values().any(|reference|
        matches!(reference, Reference::Scalar(read) if matches!(read.original_read().map(|read| read.producer()),
            Some(Producer::LoopHeader(actual)) if Rc::ptr_eq(actual, basis)))));
    assert!(
        homes.is_empty(),
        "body acquisition never becomes an outer Home"
    );
    assert!(
        !locals.in_source_loop_v1(),
        "scope assumptions do not escape"
    );
    assert!(
        locals
            .current_scalar_read_v1(&SourcePathV1::root_body(4).child(P::Value).expr(), &calls)
            .is_none(),
        "Header/body source success cannot grant After"
    );
    // Each immutable component is necessary to close the whole source product.
    let roots = std::mem::replace(&mut summary.body_expressions, Box::new([]));
    assert_eq!(
        summary.validate_for_recipe_v1(input).map_err(|refusal| refusal.label()),
        Err("source Loop execution root census")
    );
    summary.body_expressions = roots;
    let ports = std::mem::take(&mut summary.ports);
    assert_eq!(
        summary.validate_for_recipe_v1(input).map_err(|refusal| refusal.label()),
        Err("source Loop Exit port missing")
    );
    summary.ports = ports;
    let conditions = std::mem::replace(
        &mut summary.bool_expressions,
        Err(Refusal::Bool(loop_site.clone(), "missing projection".into())),
    );
    assert_eq!(
        summary.validate_for_recipe_v1(input).map_err(|refusal| refusal.label()),
        Err("source Loop Bool projection refused")
    );
    summary.bool_expressions = conditions;
    let incoming = std::mem::replace(&mut summary.incoming, Err(Refusal::Check("missing incoming closure")));
    assert_eq!(
        summary.validate_for_recipe_v1(input).map_err(|refusal| refusal.label()),
        Err("missing incoming closure")
    );
    summary.incoming = incoming;
    summary.validate_for_recipe_v1(input).unwrap();
    let product = crate::mir::loop_recipe_contract::produce_source_loop_recipe_v2(input, pending)
        .expect("same complete source tree reaches the typed source Loop");
    assert!(Rc::ptr_eq(&product.source.source, &source));
    let recipe = product.recipe.as_recipe();
    assert_eq!(
        recipe.carriers.len(),
        1,
        "only the original carried I64 has a Header"
    );
    assert_eq!(
        recipe.read_only_inputs.len(),
        2,
        "n/text are original readonly operands"
    );
    use crate::mir::loop_recipe_contract::{
        LoopOperationV2 as Operation, LoopRecipeItemV2 as Item,
    };
    assert_eq!(
        recipe
            .items
            .iter()
            .filter(|row| matches!(row.item, Item::If { .. }))
            .count(),
        1
    );
    assert_eq!(
        recipe.exits.len(),
        1,
        "one original Break, no internal Bool exit"
    );
    assert_eq!(
        recipe
            .items
            .iter()
            .filter(|row| matches!(
                row.item,
                Item::Operation {
                    operation: Operation::WriteBinding { .. }
                }
            ))
            .count(),
        1,
        "substring local is an SSA result, not another carried binding"
    );
    assert_eq!(
        recipe
            .items
            .iter()
            .filter(|row| matches!(
                row.item,
                Item::Operation {
                    operation: Operation::CallSlot { .. }
                }
            ))
            .count(),
        1
    );
    assert_eq!(
        recipe
            .items
            .iter()
            .filter(|row| matches!(
                row.item,
                Item::Operation {
                    operation: Operation::BoolExpression { .. }
                }
            ))
            .count(),
        2
    );
    assert_eq!(
        product.source.ports.len(),
        2,
        "retain both original cleanup obligations"
    );
    assert_eq!(
        product.execution.len(),
        4,
        "Loop condition, initializer, If condition and rebind"
    );
    let faults: Vec<_> = product
        .execution
        .iter()
        .flat_map(|evaluation| {
            evaluation
                .faults
                .iter()
                .map(move |fault| (evaluation, fault))
        })
        .collect();
    assert_eq!(
        faults.len(),
        1,
        "substring; conditional comparison Faults belong to the same Bool prefix"
    );
    for (evaluation, fault) in &faults {
        assert!(
            fault.prior_acquisitions.is_empty(),
            "failed substring never owns its result"
        );
        assert_eq!(
            fault.continuation.site().site(),
            evaluation.source.nodes()[fault.node].site()
        );
        assert_eq!(
            fault.continuation.target_function(),
            input.core().function_region()
        );
        assert_eq!(fault.continuation.crossed_scopes().len(), 1);
    }
    assert!(
        product
            .execution
            .iter()
            .all(|evaluation| evaluation.normal_temporary_ends.is_empty()),
        "only substring root transfers to ch, which ends at the real Loop ports"
    );
    let product = Rc::new(product);
    let mut homes = homes;
    let after_site = SourcePathV1::root_body(4).child(P::Value).expr();
    let binding = *product.source.headers.keys().next().unwrap();
    assert!(
        !locals.apply_source_loop_after_v2(
            Rc::clone(&product),
            &mut HomesV1::entry(vec![LiveHomeV1::Stable(binding)])
        ),
        "wrong entry Home snapshot cannot publish even one carrier"
    );
    assert!(locals.current_scalar_read_v1(&after_site, &calls).is_none());
    assert!(locals.apply_source_loop_after_v2(Rc::clone(&product), &mut homes));
    assert!(
        !locals.apply_source_loop_after_v2(Rc::clone(&product), &mut homes),
        "one original slot attaches once"
    );
    let read = locals
        .current_scalar_read_v1(&after_site, &calls)
        .expect("original source After read");
    assert!(
        matches!(read.producer(), Producer::LoopAfter { product: actual, binding: actual_binding }
        if Rc::ptr_eq(actual, &product) && *actual_binding == binding)
    );
    let weak = Rc::downgrade(&product);
    drop(read);
    drop(locals);
    let product =
        Rc::try_unwrap(product).expect("completed product must not own its own inventory slot");
    assert!(
        weak.upgrade().is_none(),
        "completed product must not own its own inventory slot"
    );
    // Sealed predecessor producers cannot be reassigned. An enclosing join
    // cannot redirect the sealed After rows to an earlier definition either.
    let mut candidate = product.source;
    let row = &mut candidate.incoming.as_mut().unwrap()[0];
    let entry = row.header_incoming().iter().find(|row| row.edge == Edge::LoopEntry).unwrap().value;
    row.after = entry;
    assert_eq!(candidate.validate_for_recipe_v1(input),
        Err(Refusal::Check("source Loop predecessor census mismatch")));
}

fn assert_text_join_home_is_decided_at_the_join_even_during_a_loop_read() {
    let ast = crate::tests::helpers::parser::parse_fixture_method(
        r#"static box Fixture { probe(flag) {
            local s = "a"
            if flag { if flag { s = "b" } else { s = "c" } }
            local t = "x"
            local i = 0
            loop(i < 1) {
                print(s)
                if flag { t = "y" } else { t = "z" }
                print(t)
                i = i + 1
            }
            return t
        } }"#,
        "Fixture",
        "probe",
    );
    let unit = crate::mir::compiler::VerifiedResolvedSourceUnitV1::resolve_function(ast).unwrap();
    let input = unit.root_function_input().unwrap();
    let expressions = input.core().expression_source();
    let flow = expressions.value_flow().unwrap();
    let mut locals = PrefixLocalFlow::new(input);
    let mut initializers = expressions.initializers();
    let s = initializers.next().unwrap().binding();
    let t = initializers.next().unwrap();
    locals.install_static_text(t.binding(), t.initializer_site().unwrap().clone());
    let i = initializers.next().unwrap();
    locals.install_observed(i.binding(), locals.observe(i.initializer_site().unwrap()).unwrap());

    let lexical = SourcePathV1::root_body(1);
    let loop_path = SourcePathV1::root_body(4);
    let loop_join = loop_path.child(P::LoopBody(1)).stmt();
    let literal = |binding, value| {
        let Some(SourceValueOriginV1::Expression(definition)) = flow.origin(value) else { return None };
        let Some(ResolvedLiteralSourceV1::String(utf8)) = expressions.literal(definition) else { return None };
        Some(SourceLoopTextProducerV1::Static {
            binding,
            definition: definition.clone(),
            utf8: utf8.as_ref().into(),
        })
    };
    let inner = BranchNormalTextSourceV1::prepare(
        flow, input.owner(), s, &lexical.child(P::IfThen(0)).stmt(),
        |value| literal(s, value), |value| literal(s, value),
    ).ok().expect("inner static join");
    let outer = BranchNormalTextSourceV1::prepare(
        flow, input.owner(), s, &lexical.stmt(),
        |value| (value == inner.value()).then(|| SourceLoopTextProducerV1::BranchNormal(Rc::clone(&inner))),
        |value| literal(s, value),
    ).ok().expect("outer lexical join with a branch producer");
    let loop_text = BranchNormalTextSourceV1::prepare(
        flow, input.owner(), t.binding(), &loop_join,
        |value| literal(t.binding(), value), |value| literal(t.binding(), value),
    ).ok().expect("loop-local join");

    locals.locals.insert(s, StoredLocal::TextBranch { source: Rc::clone(&outer) });
    let homes = [LiveHomeV1::TextBranch(Rc::clone(&outer))];
    let policy = crate::mir::builder::LoopFactsPolicyFrameV1::from_values(false, false, false, false, false, true);
    let plan = crate::mir::builder::issue_preissued_callable_loop_source_plan_v1(input, &loop_path.stmt(), policy).unwrap();
    let checkpoint = locals.stage_source_loop_headers_v1(Rc::clone(plan.original_source_v1()), &homes, &[]).unwrap();
    locals.locals.insert(t.binding(), StoredLocal::TextBranch { source: Rc::clone(&loop_text) });

    assert_eq!(locals.lexical_text_joins_v1(&lexical.stmt()), vec![Rc::clone(&outer)]);
    assert_eq!(locals.lexical_text_joins_v1(&loop_join), vec![Rc::clone(&loop_text)]);
    let s_read = loop_path.child(P::LoopBody(0)).child(P::Value).expr();
    assert!(locals.loop_text_reference_v1(&s_read, &homes).is_some());
    assert!(locals.loop_text_reference_v1(&s_read, &[]).is_none());
    let t_read = loop_path.child(P::LoopBody(2)).child(P::Value).expr();
    assert!(locals.loop_text_reference_v1(&t_read, &homes).is_some());
    assert!(locals.loop_text_reference_v1(&t_read, &[LiveHomeV1::TextBranch(loop_text)]).is_some());
    assert!(locals.loop_text_reference_v1(&t_read, &checkpoint.header_homes).is_none(),
        "the previous Header generation cannot stand in for a completed branch join");
}
