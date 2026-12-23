use super::*;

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

    pub(in crate::mir::builder) fn with_script_semantic_source_v1<R>(
        &mut self,
        source: CanonicalScriptCPreparedLoweringSourceV1<'_>,
        execute: impl FnOnce(&mut Self) -> Result<R, String>,
    ) -> Result<(R, ScriptSemanticLoweringState), String> {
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
        // A Script has no lifecycle walk, so only the fixed operand classes of
        // its own source reach the addition law.
        let root_input = source
            .source()
            .root_input()
            .map_err(|error| format!("[freeze:contract][mir/script-semantic/source-proof] {error:?}"))?;
        super::comparison_domain::refuse_addition_v1(
            &crate::mir::resolved_semantics::comparison_domain_record::ComparisonDomainRecordV1::of(
                root_input,
                |_| None,
            ),
        )?;
        let state = Rc::new(RefCell::new(ScriptSemanticLoweringState::new(
            source.into_lowering_input(),
        )?));
        let finish_state = Rc::clone(&state);
        let parent = std::mem::replace(&mut self.source_ledger, crate::mir::builder::recursive_child_lowering::SourceLedgerV1::Script(state));
        let result = self.with_source_transport_v1(
            RawInvocationSourceTransportV1::script_semantic_root(()),
            |port, ()| execute(port),
        );
        // Restore the enclosing scope before propagating any finish error.
        // The completed payload moves out; no shared mutable source survives.
        self.source_ledger = parent;
        let value = result?;
        let mut state = Rc::try_unwrap(finish_state)
            .map_err(|_| "[freeze:contract][script-source/retained-scope-alias]".to_owned())?
            .into_inner();
        state.finish_source_claims()?;
        Ok((value, state))
    }
}
