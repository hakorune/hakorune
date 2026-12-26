//! Original checked comparison source and append; final SSA proof remains owed.
use super::super::super::borrowed_formal_uses::BorrowedFormalUseDraftKindV1 as Use;
use super::*;
use crate::mir::builder::ops::CompletedOrdinaryBinaryV1;
use crate::mir::function::integer_comparison_record::CompletedOrdinaryComparisonV1;
use crate::mir::dynamic_operator_contract::{
    DynamicOperatorNormalResultV1 as Normal,
    DynamicOperatorValueClassV1 as Class, VerifiedDynamicOperatorExecutionEnvelopeV1,
};
use crate::mir::resolved_semantics::ResolvedBinaryOperatorV1 as Operator;
use crate::mir::{BasicBlockId, CompareOp, MirInstruction};
use std::sync::Arc;

#[derive(Debug, PartialEq, Eq)]
struct SourceWitness {
    site: OwnedExprSiteV1,
    binding: BindingRefV1,
    formal: BindingRefV1,
    envelope: &'static VerifiedDynamicOperatorExecutionEnvelopeV1,
}

/// Owns the existing source receipts across ordered child descent. Not replay
/// permission, final operand correspondence, or proof Normal has executed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct BorrowedCompareSourceLoanV1 {
    binary: OwnedExprSiteV1,
    left: OwnedExprSiteV1,
    right: OwnedExprSiteV1,
    operator: CompareOp,
    literal: Option<(OwnedExprSiteV1, i64)>,
    witnesses: Box<[SourceWitness]>,
}
impl BorrowedCompareSourceLoanV1 {
    pub(crate) fn owner(&self) -> FunctionOwnerIdV1 {
        self.binary.owner()
    }
    pub(crate) fn site(&self) -> &OwnedExprSiteV1 {
        &self.binary
    }
    pub(in crate::mir) fn operand_sites(&self) -> (&OwnedExprSiteV1, &OwnedExprSiteV1) {
        (&self.left, &self.right)
    }
    pub(in crate::mir) fn operand_formals(
        &self,
    ) -> impl Iterator<Item = (BindingRefV1, usize)> + '_ {
        self.witnesses
            .iter()
            .map(|witness| (witness.formal, usize::from(witness.site == self.right)))
    }
    pub(super) fn literal(&self) -> Option<(&OwnedExprSiteV1, i64)> {
        self.literal.as_ref().map(|(site, value)| (site, *value))
    }
    pub(super) fn formal_reads(&self) -> impl Iterator<Item = (&OwnedExprSiteV1, BindingRefV1, BindingRefV1)> + '_ {
        self.witnesses.iter().map(|row| (&row.site, row.binding, row.formal))
    }
    pub(in crate::mir) fn operator(&self) -> CompareOp {
        self.operator
    }
}

/// Original Compare use and its shared append, retained for literal, Copy and Bool checks.
#[derive(Debug)]
pub(in crate::mir) struct BorrowedCompareMaterializationV1 {
    source: BorrowedCompareSourceLoanV1,
    append: Arc<CompletedOrdinaryComparisonV1>,
}

impl BorrowedCompareMaterializationV1 {
    pub(in crate::mir) fn source(&self) -> &BorrowedCompareSourceLoanV1 {
        &self.source
    }
    pub(in crate::mir) fn children(&self) -> (ValueId, ValueId) {
        self.append.children
    }

    pub(in crate::mir) fn owner(&self) -> FunctionOwnerIdV1 {
        self.source.owner()
    }
    pub(in crate::mir) fn value(&self) -> ValueId {
        self.append.value
    }
    pub(in crate::mir) fn original(&self) -> &(BasicBlockId, MirInstruction) {
        self.append.original()
    }
}

use crate::mir::resolved_semantics::borrowed_integer_comparison::BorrowedIntegerComparisonSourceV1;

impl BorrowedIntegerComparisonSourceV1 {
    /// The one answer for an ordering checked at the operation itself; the
    /// writer and both raw-compare readers ask here.
    pub(in crate::mir) fn checked_at_v1(
        ledger: &OrdinaryNewClaimLedgerV1,
        site: &OwnedExprSiteV1,
    ) -> Option<Self> {
        if !ledger.has_borrowed_ordinary_entry_v1(site.owner()) {
            return None;
        }
        ledger.completion_for_owner(site.owner())
            .and_then(|completion| completion.cleanup().root_flow())
            .and_then(|flow| flow.comparison_prefix(site))
            .map(|row| row.source.clone())
    }
}

impl OrdinaryNewClaimLedgerV1 {
    /// A probe selects original source inventory; it grants no validation.
    pub(crate) fn has_borrowed_compare_source_v1(&self, owner: FunctionOwnerIdV1) -> bool {
        self.borrowed_formal_ingress_v1()
            .and_then(|source| {
                source
                    .definitions
                    .get(&owner)
                    .or_else(|| source.source_only_definitions.get(&owner))
            })
            .is_some_and(|definition| {
                definition
                    .uses
                    .iter()
                    .any(|row| matches!(&row.kind, Use::CompareOperand { .. }))
            })
    }

    pub(crate) fn comparison_operands_at_site_v1(
        &self,
        owner: FunctionOwnerIdV1,
        site: &OwnedExprSiteV1,
        operator: Option<CompareOp>,
    ) -> Result<Option<BorrowedCompareSourceLoanV1>, String> {
        if site.owner() != owner {
            return Err(freeze("borrowed-compare/source-owner"));
        }
        let Some(source) = self.borrowed_formal_ingress_v1()
        else {
            return Ok(None);
        };
        if let Some(definition) = source.source_only_definitions.get(&owner) {
            // With no original caller, a source-only instance definition
            // cannot emit a tagged formal equality through the raw writer.
            if matches!(operator, Some(CompareOp::Eq | CompareOp::Ne))
                && definition.uses.iter().any(|row| {
                    matches!(&row.kind, Use::DynamicComparisonOperand { binary } if binary == site)
                })
                && { let contracts = self.original_parameter_contracts.as_ref();
                    contracts.iter().any(|contract| contract.owner == owner && contract.mode ==
                        crate::mir::callable_parameter_contract::CallableParameterDeclarationModeV1::InstanceBoxMethod)
                }
                && !source.source_incoming.has_original_call_to_v1(owner)
            {
                return Err(freeze("borrowed-compare/source-only-entry"));
            }
            if !definition.uses.iter().any(|row| {
                matches!(&row.kind,
                Use::CompareOperand { binary, .. } if binary == site)
            }) {
                return Ok(None);
            }
        }
        if !self.has_borrowed_compare_source_v1(owner) {
            return Ok(None);
        }
        // The raw compare is the shortcut for a proven Integer entry. Without
        // one, an ordering is checked where it executes.
        let Some(definition) = self.comparison_execution_definition_v1(source, owner)? else {
            if BorrowedIntegerComparisonSourceV1::checked_at_v1(self, site).is_some() {
                return Ok(None);
            }
            return Err(format!("{}: owner={owner:?} site={site:?} incoming={:?}",
                freeze("borrowed-compare/source-only-entry"),
                source.source_incoming.exact_rows().filter(|row| row.callee == owner)
                    .map(|row| (&row.call, row.source.target(),
                        self.borrowed_formal_actuals.get(&row.call)
                            .map(|actual| actual.as_ref().map(|actual| actual.require_executable_v1().is_ok()))))
                    .collect::<Vec<_>>()));
        };
        let selected = Self::comparison_operands_from_source(source, definition, owner, site, operator)?;
        if selected.is_some() {
            let values = self.borrowed_ordinary_entry_values_v1(owner)?;
            self.check_borrowed_ordinary_entry_values_v1(owner, &Ok(values))?;
        }
        Ok(selected)
    }

    fn comparison_operands_from_source(
        source: &PreparedBorrowedFormalIngressV1,
        definition: &super::super::super::borrowed_formal_uses::BorrowedFormalUsesDraftV1,
        owner: FunctionOwnerIdV1,
        site: &OwnedExprSiteV1,
        operator: Option<CompareOp>,
    ) -> Result<Option<BorrowedCompareSourceLoanV1>, String> {
        let mut selected: Option<BorrowedCompareSourceLoanV1> = None;
        let mut witnesses = Vec::new();
        for row in &definition.uses {
            let Use::CompareOperand { binary, source: comparison } = &row.kind else {
                continue;
            };
            if binary != site {
                continue;
            }
            let (source_operator, left, right, envelope) = comparison.comparison_parts();
            // Equality also admits Object identity in the language. The
            // Integer envelope may be lent only for the complete original
            // Integer domain, never merely because a sibling is an origin.
            if matches!(source_operator, Operator::Equal | Operator::NotEqual)
                && !source.source_value_sum_v1(row.formal).is_some_and(|sum| sum.signed_only()) {
                return Err(freeze("borrowed-compare/integer-source-unproved"));
            }
            let (Some(expected), Some(family)) = (
                source_operator.compare_op(),
                crate::mir::resolved_value_profile::expression_class::comparison_operator_family_v1(source_operator),
            ) else {
                return Err(freeze("borrowed-compare/source-operator"));
            };
            let domain = envelope.domain();
            if operator != Some(expected)
                || (row.site != *left && row.site != *right)
                || left.owner() != owner
                || right.owner() != owner
                || definition.origins.get(&row.binding) != Some(&row.formal)
                || domain.family() != family
                || domain.left() != Class::NormalInteger
                || domain.right() != Class::NormalInteger
                || envelope.normal_result() != Normal::TrivialBool
            {
                return Err(freeze("borrowed-compare/source-identity"));
            }
            if let Some(previous) = &selected {
                if previous.left != *left
                    || previous.right != *right
                    || previous.operator != expected
                    || previous.literal() != comparison.integer_literal()
                {
                    return Err(freeze("borrowed-compare/source-ambiguous"));
                }
            } else {
                selected = Some(BorrowedCompareSourceLoanV1 {
                    binary: binary.clone(),
                    left: left.clone(),
                    right: right.clone(),
                    operator: expected,
                    literal: comparison.integer_literal().map(|(site, value)| (site.clone(), value)),
                    witnesses: Box::new([]),
                });
            }
            // Each operand row keeps its own original receipt. Each row
            // borrows the same original issuer reference without reissuing it.
            witnesses.push(SourceWitness {
                site: row.site.clone(),
                binding: row.binding,
                formal: row.formal,
                envelope: envelope,
            });
        }
        if let Some(selected) = &mut selected {
            selected.witnesses = witnesses.into_boxed_slice();
        }
        Ok(selected)
    }

    pub(super) fn check_borrowed_compare_source_loan(
        &self,
        loan: &BorrowedCompareSourceLoanV1,
    ) -> Result<(), String> {
        let owner = loan.owner();
        let source = self.borrowed_formal_ingress_v1()
            .ok_or_else(|| freeze("borrowed-compare/source-membership"))?;
        let definition = self.comparison_execution_definition_v1(source, owner)?
            .ok_or_else(|| freeze("borrowed-compare/source-membership"))?;
        let current = Self::comparison_operands_from_source(
            source, definition, owner, &loan.binary, Some(loan.operator),
        )?.ok_or_else(|| freeze("borrowed-compare/source-membership"))?;
        let values = self.borrowed_ordinary_entry_values_v1(owner)?;
        self.check_borrowed_ordinary_entry_values_v1(owner, &Ok(values))?;
        if current != *loan
            || !current
                .witnesses
                .iter()
                .zip(loan.witnesses.iter())
                .all(|(current, original)| std::ptr::eq(current.envelope, original.envelope))
        {
            return Err(freeze("borrowed-compare/source-membership"));
        }
        Ok(())
    }

    /// Pre-finalization children are observations only; they are not equated
    /// to finalized Compare operands without the original LocalSSA lineage.
    pub(in crate::mir) fn observe_comparison_append_v1(
        &self,
        loan: BorrowedCompareSourceLoanV1,
        completed: &CompletedOrdinaryBinaryV1,
    ) -> Result<std::rc::Rc<BorrowedCompareMaterializationV1>, String> {
        self.check_borrowed_compare_source_loan(&loan)?;
        let CompletedOrdinaryBinaryV1::Comparison(append) = completed else {
            return Err(freeze("borrowed-compare/completion-not-compare"));
        };
        let value = append.value;
        if !matches!(&append.original.1, MirInstruction::Compare { dst, op, .. }
            if *dst == value && *op == loan.operator)
        {
            return Err(freeze("borrowed-compare/physical-identity"));
        }
        self.record_borrowed_materialization_v1(
            loan.owner(),
            value,
            BorrowedCompareMaterializationV1 {
                source: loan,
                append: Arc::clone(append),
            },
            |entry, _| entry.comparison_consumers.is_none().then_some(&mut entry.comparisons),
            "borrowed-compare/entry-missing",
            "borrowed-compare/duplicate-materialization",
        )
    }

    pub(in crate::mir) fn borrowed_compare_producers(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> Vec<std::rc::Rc<BorrowedCompareMaterializationV1>> {
        self.borrowed_entry_values
            .borrow()
            .get(&owner)
            .into_iter()
            .flat_map(|entry| entry.comparisons.values().cloned())
            .collect()
    }

    /// Seal source-site coverage once, when the original appends are handed to
    /// the physical condition verifier with their Copy and Branch uses.
    pub(in crate::mir::normal_callable_semantic_package) fn require_comparison_observations_v1<'a>(
        &self,
        owner: FunctionOwnerIdV1,
        installed: impl Iterator<Item = &'a std::rc::Rc<BorrowedCompareMaterializationV1>>,
    ) -> Result<(), String> {
        let installed: Vec<_> = installed.collect();
        let Some(source) = self.borrowed_formal_ingress_v1()
        else {
            return if installed.is_empty() {
                Ok(())
            } else {
                Err(freeze("borrowed-compare/source-missing"))
            };
        };
        let Some(definition) = self.comparison_execution_definition_v1(source, owner)? else {
            return if installed.is_empty() {
                Ok(())
            } else {
                Err(freeze("borrowed-compare/owner"))
            };
        };
        let expected: std::collections::BTreeSet<_> = definition
            .uses
            .iter()
            .filter_map(|row| match &row.kind {
                Use::CompareOperand { binary, .. } => Some(binary.clone()),
                _ => None,
            })
            .collect();
        if expected.is_empty() && installed.is_empty() {
            return Ok(());
        }
        let entries = self.borrowed_entry_values.borrow();
        let entry = entries
            .get(&owner)
            .ok_or_else(|| freeze("borrowed-compare/entry-missing"))?;
        self.check_borrowed_ordinary_entry_values_v1(owner, &entry.values)?;
        let observed: std::collections::BTreeSet<_> = entry
            .comparisons
            .values()
            .map(|record| record.source.binary.clone())
            .collect();
        if expected != observed || installed.len() != entry.comparisons.len() {
            return Err(freeze("borrowed-compare/reuse-coverage"));
        }
        let mut values = std::collections::BTreeSet::new();
        for record in installed {
            self.check_borrowed_compare_source_loan(&record.source)?;
            if !matches!(&record.original().1, MirInstruction::Compare { dst, op, .. }
                if *dst == record.value() && *op == record.source.operator)
            {
                return Err(freeze("borrowed-compare/physical-identity"));
            }
            if record.owner() != owner
                || !values.insert(record.value())
                || !entry
                    .comparisons
                    .get(&record.value())
                    .is_some_and(|original| std::rc::Rc::ptr_eq(original, record))
            {
                return Err(freeze("borrowed-compare/reuse-identity"));
            }
        }
        Ok(())
    }


}

#[cfg(test)]
#[path = "ordinary_new_borrowed_compare_materialization_tests.rs"]
mod tests;

impl OrdinaryNewClaimLedgerV1 {
    /// Register new comparison lifecycle effects with the existing physical
    /// boundary. The checked comparison keeps borrowing the same entry.
    pub(in crate::mir) fn record_borrowed_integer_check(
        &self,
        owner: FunctionOwnerIdV1,
        check: &crate::mir::function::integer_comparison_record::ComparisonBinding,
        frame: (crate::mir::BasicBlockId, MirInstruction),
    ) -> Result<(), String> {
        let mut entries = self.borrowed_entry_values.borrow_mut();
        let entry = entries.get_mut(&owner).ok_or_else(|| freeze("borrowed-integer/entry"))?;
        let source = &check.source;
        if source.site().owner() != owner || !entry.values.as_ref().is_ok_and(|values|
            values.contains(&(source.ordinal(), source.formal(), check.tagged)))
            || entry.integer_checks.contains_key(source.site())
        {
            return Err(freeze("borrowed-integer/effect-origin"));
        }
        let mut bindings = check.support.clone();
        bindings.extend([check.append.original.clone(), frame]);
        entry.integer_checks.insert(source.site().clone(), bindings);
        Ok(())
    }

    pub(in crate::mir::normal_callable_semantic_package) fn append_borrowed_integer_checks(
        &self,
        owner: FunctionOwnerIdV1,
        bindings: &mut Vec<(crate::mir::BasicBlockId, MirInstruction)>,
    ) {
        if let Some(entry) = self.borrowed_entry_values.borrow().get(&owner) {
            for binding in entry.integer_checks.values().flatten() {
                if !bindings.contains(binding) {
                    bindings.push(binding.clone());
                }
            }
        }
    }
}
