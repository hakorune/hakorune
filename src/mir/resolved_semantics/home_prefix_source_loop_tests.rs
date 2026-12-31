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
    port: &mut impl FnMut(
        &OwnedExprSiteV1,
        super::super::super::super::BorrowedCallActualRequestV1<'_>,
    ) -> Result<Option<super::super::super::super::BorrowedCallArgumentsV1>, E>,
) {
    assert_text_join_home_is_decided_at_the_join_even_during_a_loop_read();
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
        &mut None,
    )
    .unwrap()
    .0
    .expect("complete original source walk; Recipe/After still owed");
    let summary = &mut pending.summary;
    assert!(Rc::ptr_eq(&summary.source, &source));
    let body_condition = summary.body_expressions.iter()
        .find_map(|plan| plan.condition_frame()).expect("original body If");
    assert_eq!(body_condition.logical_nodes().len(), 1);
    let body_site = body_condition.source().root().statement();
    assert!(input.core().if_region_bundle(body_site).is_ok());
    assert!(summary.condition.logical_nodes().is_empty());
    assert!(summary.all_ports_available(), "{:?}", summary.refused);
    summary.validate_original_loop_v2(input).unwrap();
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
            .map(|(value, _)| value),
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
        assert_eq!(backedge.verify_retained_homes_and_header(&header, header_homes), Ok(()));
        let mut broken = summary.ports.iter()
            .find(|port| matches!(port.kind, SourceLoopPortKindV1::Break(_))).unwrap().clone();
        let external = LiveHomeV1::Stable(binding);
        assert_eq!(broken.verify_retained_homes_and_header(&header, &[external.clone()]),
            Err("execution-normal-home-closure"));
        let old = LiveHomeV1::Moved { origin: binding, binding };
        broken.homes = [broken.homes.as_ref(), &[old]].concat().into_boxed_slice();
        assert_eq!(broken.verify_retained_homes_and_header(&header, &[external]),
            Err("execution-normal-home-generation"));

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
        assert_eq!(port.verify_retained_homes_and_header(&header, header_homes),
            Err("source Loop Header narrowing not preserved"));
        port.locals.insert(binding, nullable);
        port.nonnull.insert(binding);
        assert_eq!(port.verify_retained_homes_and_header(&header, header_homes), Ok(()));
        port.locals.insert(binding, StoredLocal::MovedOut);
        port.nonnull.remove(&binding);
        port.kind = SourceLoopPortKindV1::Break(loop_site.clone());
        assert_eq!(port.verify_retained_homes_and_header(&header, header_homes), Ok(()));
    }
    // A summary is a complete census, never whichever paths happened to work.
    for removed in 0..summary.ports.len() {
        let mut ports = summary.ports.clone();
        ports.remove(removed);
        assert_eq!(
            verify_incoming(&locals, &source, &summary.headers, &ports, None, &calls, summary.condition_false).unwrap_err().label(),
            "source Loop predecessor census mismatch"
        );
    }
    let mut ports = summary.ports.clone();
    ports.push(ports[0].clone());
    assert_eq!(
        verify_incoming(&locals, &source, &summary.headers, &ports, None, &calls, summary.condition_false).unwrap_err().label(),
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
        verify_incoming(&locals, &source, &summary.headers, &ports, None, &calls, summary.condition_false).unwrap_err().label(),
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
            &calls,
            summary.condition_false,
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
            &calls,
            summary.condition_false,
        )
        .unwrap_err().label(),
        "source Loop carrier census mismatch"
    );
    let mut ports = summary.ports.clone();
    for port in &mut ports {
        port.covered = Box::new([]);
    }
    assert_eq!(
        verify_incoming(&locals, &source, &summary.headers, &ports, None, &calls, summary.condition_false).unwrap_err().label(),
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
    // The original source, transfer census and incoming values each remain required.
    let ports = std::mem::take(&mut summary.ports);
    assert_eq!(
        summary.validate_original_loop_v2(input).map_err(|refusal| refusal.label()),
        Err("source Loop Exit port census")
    );
    summary.ports = ports;
    let incoming = std::mem::replace(&mut summary.incoming, Err(Refusal::Check("missing incoming closure")));
    assert_eq!(
        summary.validate_original_loop_v2(input).map_err(|refusal| refusal.label()),
        Err("missing incoming closure")
    );
    summary.incoming = incoming;
    let product = crate::mir::loop_recipe_contract::produce_source_loop_product_v2(input, pending)
        .expect("same complete original Loop");
    assert!(Rc::ptr_eq(&product.source.source, &source));
    assert_eq!(product.source.ports.len(), 2, "both original cleanup obligations");
    let product = Rc::new(product);
    let mut homes = homes;
    let after_site = SourcePathV1::root_body(4).child(P::Value).expr();
    let binding = *product.source.headers.keys().next().unwrap();
    assert!(
        locals.publish_source_loop_v2(
            Rc::clone(&product),
            &mut HomesV1::entry(vec![LiveHomeV1::Stable(binding)])
        ).is_err(),
        "wrong entry Home snapshot cannot publish even one carrier"
    );
    assert!(locals.current_scalar_read_v1(&after_site, &calls).is_none());
    assert!(locals.publish_source_loop_v2(Rc::clone(&product), &mut homes).unwrap().is_continue());
    assert!(
        locals.publish_source_loop_v2(Rc::clone(&product), &mut homes).is_err(),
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
    row.after = Some(entry);
    assert_eq!(candidate.validate_original_loop_v2(input),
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
