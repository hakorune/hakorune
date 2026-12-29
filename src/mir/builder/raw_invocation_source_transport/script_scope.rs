use super::*;
use crate::mir::builder::program_root_work_plan::ScriptTailV1;

impl RawInvocationChildPortV1<'_, '_> {
    pub(super) fn lower_script_binding_rebind_v1(
        &mut self,
        builder: &mut MirBuilder,
        input: ASTNode,
        role: ExprChildRoleV1,
    ) -> Result<ValueId, String> {
        let ledger = self
            .source_ledger.script().cloned()
            .expect("script rebind lowering requires semantic ledger");
        let target_site = self
            .current_source_context_v1()
            .ok_or_else(|| "[freeze:contract][script-lexical/rebind-parent-site]".to_owned())?
            .child_expression(&input, role)?
            .site()
            .cloned()
            .ok_or_else(|| "[freeze:contract][script-lexical/rebind-target-site]".to_owned())?;
        let binding = ledger
            .borrow()
            .assignment_binding(&target_site)
            .ok_or_else(|| "[freeze:contract][script-lexical/rebind-binding]".to_owned())?;
        let value = lower_raw_expression_with_recursion_guard_v1(builder, self, input)?;
        ledger.borrow_mut().rebind(binding, value)?;
        Ok(value)
    }

    /// Lower the Script root. A body the Home walk covers to its end, with
    /// nothing to settle and no tail value, lowers as the ledger's root; any
    /// other keeps the Script state. This is decided once, before lowering.
    pub(in crate::mir::builder) fn with_script_semantic_source_v1<R>(
        &mut self,
        builder: &mut MirBuilder,
        source: CanonicalScriptCPreparedLoweringSourceV1<'_>,
        array_holders: &[crate::mir::resolved_semantics::NamedArrayHolderSourceLoanV1],
        array_loans: Option<(
            crate::mir::normal_callable_semantic_package::OwnedArrayLifecycleSourceLoanV1<'_>,
            Rc<crate::mir::normal_callable_semantic_package::NamedArrayEmissionCollectorV1>,
        )>,
        ledger: Option<Rc<crate::mir::normal_callable_semantic_package::OrdinaryNewClaimLedgerV1>>,
        tail: Option<crate::mir::builder::program_root_work_plan::ScriptTailV1>,
        execute: impl FnOnce(&mut MirBuilder, &mut RawInvocationChildPortV1<'_, '_>) -> Result<R, String>,
    ) -> Result<(R, Option<ScriptSemanticLoweringState>), String> {
        let root = &source.source().forest().root();
        if source
            .source()
            .projection()
            .owner_root(source.source().source(), *root)
            .is_err()
            || source
                .source()
                .runtime_source_indices()
                .iter()
                .any(|index| {
                    !matches!(
                        source.source().source(),
                        ASTNode::Program { statements, .. } if statements.get(*index).is_some()
                    )
                })
        {
            return Err("[freeze:contract][mir/script-semantic/source-proof]".to_owned());
        }
        // A Script's value flow is incomplete, so only the fixed operand classes
        // of its own source reach the addition law.
        let root_input = source
            .source()
            .root_input()
            .map_err(|error| format!("[freeze:contract][mir/script-semantic/source-proof] {error:?}"))?;
        super::comparison_domain::refuse_fixed_arithmetic_v1(
            &crate::mir::resolved_semantics::comparison_domain_record::ComparisonDomainRecordV1::of(
                root_input,
                |_| None,
            ),
        )?;
        // A Script tail expression is the root's result when it is a proven
        // Integer. A proven String has no process status: it is dropped and
        // the root Faults. Any other tail value keeps the Script state.
        use crate::mir::resolved_semantics::comparison_domain_record as class;
        let tail_index = match tail {
            Some(ScriptTailV1::Expression(ordinal)) =>
                source.source().runtime_source_indices().get(ordinal).copied(),
            _ => None,
        };
        let unsupported = tail_index
            .filter(|index| class::program_value_is_string_v1(root_input, *index))
            .map(|_| crate::mir::resolved_control_flow::ProcessResultKindV1::String);
        let walkable = match tail {
            Some(ScriptTailV1::Statement) => true,
            Some(ScriptTailV1::Expression(_)) => unsupported.is_some() || tail_index
                .is_some_and(|index| class::program_value_is_integer_v1(root_input, index)),
            Some(ScriptTailV1::Empty) | None => false,
        };
        // A feature the walk has not moved covers nothing; broken evidence is
        // an error.
        let completion = match ledger.as_ref().filter(|_| walkable) {
            Some(_) => source.source().home_walk_v1(array_holders)?.ok(),
            None => None,
        };
        if let Some(issue) = completion.as_ref()
            .and_then(|completion| completion.cleanup().root_flow())
            .and_then(|flow| flow.explicit_ownership_failure())
        {
            return Err(format!("[freeze:contract][mir/script-semantic/ownership] {issue:?}"));
        }
        let covered = completion.filter(|completion| {
            completion.cleanup().root_flow()
                .is_some_and(|flow| flow.settles_at_most_arrays_at_its_body_end_v1())
        });
        let covered = match unsupported {
            Some(kind) => covered.and_then(|completion| completion.with_unsupported_tail_v1(kind)),
            None => covered,
        };
        // A Script's `new` is admitted only when the ledger root holds it: the
        // Script state has no checked construction and no End for it.
        if covered.is_none()
            && crate::mir::resolved_semantics::OwnerSourceReadsV1::from_forest(source.source().forest(), *root)
                .ok_or_else(|| "[freeze:contract][mir/script-semantic/source-proof]".to_owned())?
                .has_construction_source_v1()
        {
            return Err("[freeze:contract][mir/script-semantic/uncovered-construction]".to_owned());
        }
        if let (Some(completion), Some(ledger)) = (covered, ledger) {
            let value = self.with_covered_script_root_v1(
                builder, root_input, Rc::new(completion), ledger, array_loans, execute,
            )?;
            return Ok((value, None));
        }
        let state = Rc::new(RefCell::new(ScriptSemanticLoweringState::new(
            source.into_lowering_input(),
        )?));
        let finish_state = Rc::clone(&state);
        let parent = std::mem::replace(&mut self.source_ledger, crate::mir::builder::recursive_child_lowering::SourceLedgerV1::Script(state));
        let result = self.with_source_transport_v1(
            RawInvocationSourceTransportV1::script_semantic_root(()),
            |port, ()| execute(builder, port),
        );
        // Restore the enclosing scope before propagating any finish error.
        // The completed payload moves out; no shared mutable source survives.
        self.source_ledger = parent;
        let value = result?;
        let mut state = Rc::try_unwrap(finish_state)
            .map_err(|_| "[freeze:contract][script-source/retained-scope-alias]".to_owned())?
            .into_inner();
        state.finish_source_claims()?;
        Ok((value, Some(state)))
    }
}
