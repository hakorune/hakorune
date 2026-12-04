//! Exact original Integer Return and SAME Compare through the existing finishing owner.
use super::super::root_home::{RootHomeExitEntry, RootHomeExitProgress};
use super::*;
use crate::mir::normal_callable_semantic_package::CheckedIntegerGuardV1;
use std::collections::BTreeMap;

type Binding = (BasicBlockId, MirInstruction);

impl FinalizedRootSourceHandoffV1 {
    /// Complete source census for a checked Integer result. Reproject the
    /// recorded return itself, which follows the existing cleanup suffix.
    pub(in crate::mir) fn usize_return_sources_v1(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
    ) -> Result<BTreeMap<(BasicBlockId, usize), crate::mir::resolved_semantics::SourceStmtSiteV1>, String> {
        use crate::mir::resolved_control_flow::DeclaredFunctionResultContractV1;

        let completion = self.ledger.completion_for_owner(owner)
            .filter(|completion| completion.owner() == owner)
            .ok_or_else(|| freeze("usize-return/completion"))?;
        if !matches!(completion.function_exit_contract().declared_result(),
            DeclaredFunctionResultContractV1::Annotated(name) if name.as_ref() == "usize")
            || completion.implicit_body_end().is_some()
        {
            return Err(freeze("usize-return/source-contract"));
        }
        self.ledger.with_finished_projection(owner, |symbol, _| {
            if symbol == function.signature.name {
                Ok(())
            } else {
                Err(freeze("usize-return/function"))
            }
        })?;
        let mut result = BTreeMap::new();
        for site in completion.explicit_sites() {
            let original = {
                let exits = self.ledger.root_exits.borrow();
                let bindings = match exits.get(&(owner, site.clone().into())) {
                    Some(RootHomeExitProgress::Emitted { bindings, .. }) => Some(bindings),
                    Some(RootHomeExitProgress::Finalized(_)) if owner == self.owner =>
                        self.call_entries.get(site).map(|(_, bindings)| bindings),
                    _ => None,
                };
                if let Some(bindings) = bindings {
                    let mut returns = bindings.iter().filter(|(_, row)|
                        matches!(row, MirInstruction::Return { value: Some(_) }));
                    let original = returns.next().ok_or_else(|| freeze("usize-return/raw-return"))?;
                    if returns.next().is_some() {
                        return Err(freeze("usize-return/raw-return-duplicate"));
                    }
                    Some(original.clone())
                } else {
                    self.ledger.terminal_scalar_literal_values.borrow()
                        .get(&(owner, site.clone())).and_then(|row| row.returned.clone())
                        .or_else(|| (owner == self.owner).then(|| {
                            self.ledger.terminal_scalar_literal_value.borrow()
                                .get(site).and_then(|row| row.returned.clone())
                        }).flatten())
                }
            };
            let coordinate = if let Some(original) = original {
                let (symbol, finished) = self.ledger.finished_binding_for_owner(owner, &original)?;
                find_finished_producer(&symbol, &finished, function)?
            } else if completion.explicit_sites().len() == 1 {
                // The generic single-exit lane has no separate Home record.
                // A complete census still binds its sole Return to its sole
                // verified source statement.
                let mut returns = function.blocks.iter().filter(|(_, block)| {
                    matches!(block.terminator, Some(MirInstruction::Return { value: Some(_) }))
                });
                let (id, block) = returns.next().ok_or_else(|| freeze("usize-return/normal-exit"))?;
                if returns.next().is_some() {
                    return Err(freeze("usize-return/normal-exit-duplicate"));
                }
                (*id, block.instructions.len())
            } else {
                return Err(freeze("usize-return/source-site-missing"));
            };
            if result.insert(coordinate, site.clone()).is_some() {
                return Err(freeze("usize-return/finished-site-duplicate"));
            }
        }
        Ok(result)
    }

    pub(in crate::mir) fn with_borrowed_ordinary_integer_returns_v1(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
        mut compare_at: impl FnMut(
            &CheckedIntegerGuardV1,
        ) -> Result<((BasicBlockId, usize), Binding), String>,
        mut visit: impl FnMut(
            BindingRefV1,
            BindingRefV1,
            &OwnedExprSiteV1,
            &(BasicBlockId, MirInstruction),
            (BasicBlockId, usize),
            (BasicBlockId, usize),
            &(BasicBlockId, MirInstruction),
        ) -> Result<(), String>,
    ) -> Result<(), String> {
        let source = self.borrowed_ordinary_entry_source_for_function_v1(owner, function)?;
        for (binding, formal, exit, value, source_guard) in source.integer_return_uses()? {
            let (guard, compare) = compare_at(source_guard)?;
            // Independent expected operand from the original source binding, not Return itself.
            let expected_value = self.integer_return_source_value(owner, function, binding, formal, None)?;
            let (finished, coordinate) =
                self.integer_return_projection_v1(owner, &exit, expected_value, function)?;
            visit(
                binding,
                formal,
                value,
                &finished,
                coordinate,
                guard,
                &compare,
            )?;
        }
        Ok(())
    }
    /// A finite entry's signed-only source loan needs no runtime Compare.
    /// Return occurrences remain exact; unrelated reads gain no permission.
    pub(in crate::mir) fn with_finite_entry_integer_returns_v1(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
        mut visit: impl FnMut(
            BindingRefV1,
            &(BasicBlockId, MirInstruction),
            (BasicBlockId, usize),
        ) -> Result<(), String>,
    ) -> Result<(), String> {
        let entry = self.borrowed_ordinary_entry_source_for_function_v1(owner, function)?;
        if !entry.uses_finite_input_v1() {
            return Ok(());
        }
        // Unit/no-value owners have no terminal relation table. Absence
        // selects no Return use; the independent operand scan still refuses
        // any unproved borrowed Return it actually encounters.
        let Some(terminals) = self.ledger.terminal_relation_index.get(&owner) else {
            return Ok(());
        };
        for relation in terminals.values() {
            let TerminalRelationV1::Scalar(terminal) = relation else {
                continue;
            };
            let Some(read) = terminal.entry_read() else {
                continue;
            };
            let required = read.requirement();
            let (ordinal, formal) = required.formal();
            let domain = entry
                .formal_domain_v1(ordinal, formal)?
                .ok_or_else(|| format!("{} function={} exit={:?} ordinal={ordinal} formal={formal:?} domain-missing",
                    freeze("borrowed-return/original-contract"), function.signature.name, terminal.return_site()))?;
            if terminal.owner() != owner
                || required.read() != terminal.value_site()
                || required.source_plan().owner() != owner
                || required.source_plan().root().statement() != terminal.return_site()
                || !read.signed_only()
                || !domain.signed_only()
                || !domain.corroborates_finite_read_v1(read)
                || entry.origins().get(&required.binding()) != Some(&formal)
            {
                return Err(format!("{} function={} exit={:?} owner_match={} read_match={} plan_owner_match={} statement_match={} signed_read={} signed_domain={} same_domain={} origin={:?} formal={formal:?}",
                    freeze("borrowed-return/original-contract"), function.signature.name, terminal.return_site(),
                    terminal.owner() == owner, required.read() == terminal.value_site(),
                    required.source_plan().owner() == owner,
                    required.source_plan().root().statement() == terminal.return_site(),
                    read.signed_only(), domain.signed_only(), domain.corroborates_finite_read_v1(read),
                    entry.origins().get(&required.binding())));
            }
            let expected = self.integer_return_source_value(
                owner, function, required.binding(), formal, Some(ordinal),
            )?;
            let (finished, coordinate) = self.integer_return_projection_v1(
                owner,
                terminal.return_site(),
                expected,
                function,
            )?;
            visit(formal, &finished, coordinate)?;
        }
        Ok(())
    }

    fn integer_return_source_value(
        &self, owner: FunctionOwnerIdV1, function: &MirFunction,
        binding: BindingRefV1, formal: BindingRefV1, ordinal: Option<u32>,
    ) -> Result<ValueId, String> {
        if binding == formal {
            return self.borrowed_ordinary_entry_values_v1(owner)?.iter()
                .find(|(index, root, _)| *root == formal && ordinal.is_none_or(|n| n == *index))
                .map(|(_, _, value)| *value)
                .ok_or_else(|| freeze("borrowed-return/entry-formal-missing"));
        }
        let mut value = None;
        self.with_borrowed_ordinary_alias_copies_v1(owner, function, |_, _, alias, root, original, _| {
            if alias == binding && (root != formal || value.replace(original).is_some()) {
                return Err(freeze("borrowed-return/alias-correspondence"));
            }
            Ok(())
        })?;
        value.ok_or_else(|| freeze("borrowed-return/alias-missing"))
    }

    fn integer_return_projection_v1(
        &self,
        owner: FunctionOwnerIdV1,
        exit: &crate::mir::resolved_semantics::SourceStmtSiteV1,
        expected_value: crate::mir::ValueId,
        function: &MirFunction,
    ) -> Result<((BasicBlockId, MirInstruction), (BasicBlockId, usize)), String> {
        let original = {
            let exits = self.ledger.root_exits.borrow();
            let Some(RootHomeExitProgress::Emitted {
                bindings,
                entry: RootHomeExitEntry::Plain { .. },
                ..
            }) = exits.get(&(owner, exit.clone().into()))
            else {
                return Err(freeze("borrowed-return/original-exit-missing"));
            };
            let mut returns = bindings.iter().filter(|(_, instruction)| {
                matches!(instruction, MirInstruction::Return { value: Some(_) })
            });
            let original = returns
                .next()
                .ok_or_else(|| freeze("borrowed-return/original-return-missing"))?;
            if returns.next().is_some() {
                return Err(freeze("borrowed-return/original-return-duplicate"));
            }
            original.clone()
        };
        if !matches!(original.1, MirInstruction::Return { value: Some(value) } if value == expected_value)
        {
            return Err(freeze("borrowed-return/source-binding-operand"));
        }
        let (symbol, finished) = self.ledger.finished_binding_for_owner(owner, &original)?;
        let coordinate = find_finished_producer(&symbol, &finished, function)?;
        if !matches!(finished.1, MirInstruction::Return { value: Some(_) }) {
            return Err(freeze("borrowed-return/finished-return-kind"));
        }
        Ok((finished, coordinate))
    }
}
