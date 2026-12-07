//! Package-owned retention of one verified callable result/completion row.
//!
//! The completion is issued once by the resolver-owned verifier. One builder
//! collects contract rows inside the source loan; the S6C child then takes its
//! exclusive row, `seal` validates and retains the remaining rows, and the
//! physical header borrows the cohort. No stage verifies, copies, or reowns the
//! same `VerifiedFunctionCompletionV1`.

use crate::mir::builder::SelectedCallableConsumptionRoleV1;
use crate::mir::builder::SelectedNormalCallableKeyV1;
use crate::mir::exact_trivial_scalar_abi::ExactTrivialScalarAbiV1;
use crate::mir::instruction::InvokeCallResultKind;
use crate::mir::resolved_control_flow::{
    DeclaredFunctionResultContractV1, VerifiedFunctionCompletionV1,
};
use crate::mir::resolved_semantics::home_new_prefix::TerminalRelationV1;
use crate::mir::resolved_semantics::{FunctionOwnerIdV1, SourceStmtSiteV1};
use crate::parser::CallableDeclarationIdentityV1;
use hakorune_mir_defs::CanonicalSameModuleCallableKeyV1;
use std::collections::BTreeMap;
use std::rc::Rc;

use super::ordinary_new_coseal::lexical_instance_call::BorrowedResultCohortV1;
use super::model::{OwnedCallableParameterContractsV1};
use super::physical_header::CallablePhysicalHeaderIssueV1;
pub(super) use super::physical_header::{
    declared_scalar_agrees_v1, validate_result,
};
use super::selected_mapping::VerifiedSelectedCallableBatchMapV1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::mir) enum CallableResultContractIssueV1 {
    DuplicateBatchSlot { _batch_slot: u32 },
    CompletionOwnerMismatch { _batch_slot: u32 },
}

#[derive(Debug)]
pub(crate) struct VerifiedCallableResultContractCohortV1 {
    source_results: Option<Rc<super::callee_result_kind::CalleeResultKindCatalogV1>>,
    rows: Box<[VerifiedCallableResultContractRowV1]>,
    named_array_emissions: Box<[super::EmittedNamedArrayRequirementV1]>,
    completed_context: Option<(
        std::rc::Rc<super::selected_mapping::VerifiedSelectedCallableBatchMapV1>,
        std::rc::Rc<super::model::OwnedCallableParameterContractsV1>,
    )>,
}

#[derive(Debug)]
pub(super) struct VerifiedCallableResultContractRowV1 {
    batch_slot: u32,
    owner: FunctionOwnerIdV1,
    identity: CallableDeclarationIdentityV1,
    role: SelectedCallableConsumptionRoleV1,
    result: Option<ExactTrivialScalarAbiV1>,
    terminal_invoke_result: Option<InvokeCallResultKind>,
    borrowed_result: Option<std::sync::Arc<crate::mir::callable_semantic_batch::ResolvedCallableBorrowedResultDeclarationV1>>,
    completion: Rc<VerifiedFunctionCompletionV1>,
    // Exit-site keyed terminal relations; consumers needing a single row
    // must name the site or prove a uniform projection over the whole map.
    terminal_relations: Rc<BTreeMap<SourceStmtSiteV1, TerminalRelationV1>>,
}

#[derive(Clone, Copy)]
pub(crate) struct CallableResultContractRefV1<'a> {
    owner: FunctionOwnerIdV1,
    identity: &'a CallableDeclarationIdentityV1,
    role: SelectedCallableConsumptionRoleV1,
    result: Option<ExactTrivialScalarAbiV1>,
    completion: &'a VerifiedFunctionCompletionV1,
    borrowed_result: Option<&'a std::sync::Arc<crate::mir::callable_semantic_batch::ResolvedCallableBorrowedResultDeclarationV1>>,
    terminal_relations: &'a BTreeMap<SourceStmtSiteV1, TerminalRelationV1>,
}


impl VerifiedCallableResultContractCohortV1 {
    pub(super) fn row(&self, batch_slot: u32) -> Option<&VerifiedCallableResultContractRowV1> {
        self.rows
            .binary_search_by_key(&batch_slot, |row| row.batch_slot)
            .ok()
            .map(|index| &self.rows[index])
    }

    pub(super) fn rows(&self) -> impl Iterator<Item = &VerifiedCallableResultContractRowV1> {
        self.rows.iter()
    }
}

impl VerifiedCallableResultContractRowV1 {
    pub(super) const fn batch_slot(&self) -> u32 {
        self.batch_slot
    }

    pub(super) const fn owner(&self) -> FunctionOwnerIdV1 {
        self.owner
    }

    pub(super) fn identity(&self) -> &CallableDeclarationIdentityV1 {
        &self.identity
    }

    pub(super) const fn role(&self) -> SelectedCallableConsumptionRoleV1 {
        self.role
    }

    pub(super) const fn result(&self) -> Option<ExactTrivialScalarAbiV1> {
        self.result
    }

    pub(super) const fn terminal_invoke_result_v1(&self) -> Option<InvokeCallResultKind> {
        self.terminal_invoke_result
    }

    pub(super) fn borrow(&self) -> CallableResultContractRefV1<'_> {
        CallableResultContractRefV1::from_completion(
            self.owner,
            &self.identity,
            self.role,
            self.result,
            self.completion.as_ref(),
            self.terminal_relations.as_ref(), self.borrowed_result.as_ref(),
        )
    }
}

impl<'a> CallableResultContractRefV1<'a> {
    pub(crate) fn borrowed_result(&self) -> Option<&'a std::sync::Arc<crate::mir::callable_semantic_batch::ResolvedCallableBorrowedResultDeclarationV1>> {
        self.borrowed_result
    }

    pub(super) fn from_completion(
        owner: FunctionOwnerIdV1,
        identity: &'a CallableDeclarationIdentityV1,
        role: SelectedCallableConsumptionRoleV1,
        result: Option<ExactTrivialScalarAbiV1>,
        completion: &'a VerifiedFunctionCompletionV1,
        terminal_relations: &'a BTreeMap<SourceStmtSiteV1, TerminalRelationV1>,
        borrowed_result: Option<&'a std::sync::Arc<crate::mir::callable_semantic_batch::ResolvedCallableBorrowedResultDeclarationV1>>,
    ) -> Self {
        Self {
            owner,
            identity,
            role,
            result,
            completion,
            borrowed_result,
            terminal_relations,
        }
    }

    pub(crate) const fn owner(&self) -> FunctionOwnerIdV1 {
        self.owner
    }

    pub(crate) fn identity(&self) -> &CallableDeclarationIdentityV1 {
        self.identity
    }

    pub(crate) const fn result(&self) -> Option<ExactTrivialScalarAbiV1> {
        self.result
    }

    /// Corroborate a source-proven I64 class without manufacturing an annotation.
    /// This is declaration agreement only; the caller must retain its original
    /// complete source/result proof. None alone never proves I64 or excludes Unit.
    pub(super) fn declared_result_agrees_with_i64_source(&self) -> bool {
        declared_scalar_agrees_v1(self.result, self.completion, ExactTrivialScalarAbiV1::I64)
    }

    /// S2: the declaration is absent or names an owned `String`; both reach the same Text result.
    fn declares_text_or_nothing_v1(&self) -> bool {
        use crate::mir::exact_trivial_scalar_abi::DeclaredResultKindV1;
        match self.completion.function_exit_contract().declared_result() {
            DeclaredFunctionResultContractV1::Unannotated => true,
            DeclaredFunctionResultContractV1::Annotated(name) => DeclaredResultKindV1::classify(name) == Some(DeclaredResultKindV1::OwnedText),
            DeclaredFunctionResultContractV1::Void => false,
        }
    }

    fn complete_value_exits_v1(
        &self,
        valid: impl FnMut(&crate::mir::resolved_semantics::home_new_prefix::TerminalValueReturnV1) -> bool,
    ) -> bool {
        self.result.is_none() && self.completion.owner() == self.owner
            && callable_keys::complete_value_exits_v1(self.completion, self.terminal_relations, valid)
    }

    pub(super) fn has_complete_text_result_v1(&self) -> bool {
        self.declares_text_or_nothing_v1()
            && self.complete_value_exits_v1(text_return_source_v1)
    }

    pub(in crate::mir) fn corroborates_nullable_text_exits_v1(
        &self,
        exits: &crate::mir::callable_result_representation::NullableTextExitsV1,
    ) -> bool {
        use crate::mir::callable_result_representation::NullableTextExitV1 as Exit;
        use crate::mir::resolved_semantics::home_new_prefix::TerminalReturnedSourceV1;
        self.is_unannotated_result_v1()
            && exits.len() == self.completion.explicit_sites().len()
            && self.complete_value_exits_v1(|value| match exits.get(value.return_site()) {
                Some(Exit::Text) => text_return_source_v1(value),
                Some(Exit::Null) => matches!(value.returned(), TerminalReturnedSourceV1::NullLiteral),
                None => false,
            })
    }

    pub(super) fn has_nullable_text_result_v1(&self) -> bool {
        use crate::mir::resolved_semantics::home_new_prefix::TerminalReturnedSourceV1;
        let (mut text, mut null) = (false, false);
        let exact = self.is_unannotated_result_v1() && self.complete_value_exits_v1(|value| {
            if matches!(value.returned(), TerminalReturnedSourceV1::NullLiteral) {
                null = true;
                return true;
            }
            let valid = text_return_source_v1(value);
            text |= valid;
            valid
        });
        exact && text && null
    }

    pub(in crate::mir) fn has_owned_dynamic_result_v1(&self) -> bool {
        self.result.is_none() && self.completion.owner() == self.owner
            && owns_dynamic_carrier_result_v1(self.completion, self.terminal_relations)
    }

    fn is_unannotated_result_v1(&self) -> bool {
        self.completion.function_exit_contract().declared_result() == &DeclaredFunctionResultContractV1::Unannotated
    }

    pub(crate) fn completed_text_representation_v1(&self)
        -> Option<crate::mir::callable_result_representation::VerifiedCallableResultRepresentationV1> {
        completed_lifecycle_projection_v1(self.completed_text_kind_v1()?).map(|(_, repr)| repr)
    }

    fn completed_text_kind_v1(&self) -> Option<InvokeCallResultKind> {
        if self.has_complete_text_result_v1() {
            Some(InvokeCallResultKind::OwnedString)
        } else {
            self.has_nullable_text_result_v1().then_some(InvokeCallResultKind::NullableText)
        }
    }

    fn has_completed_static_carrier_return_v1(&self) -> bool {
        use crate::mir::resolved_semantics::home_new_prefix::{
            LocalCallResultSourceV1, TerminalReturnedSourceV1,
        };
        use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1;

        self.is_unannotated_result_v1() && self.complete_value_exits_v1(|value| {
            let TerminalReturnedSourceV1::DynamicExpression { source, .. } = value.returned()
            else {
                return false;
            };
            expression_return_source_v1(value, source, ExpressionValueClassV1::Dynamic)
                && source.calls().iter().any(|call| {
                    call.site().owner() == value.owner()
                        && call.site().site() == value.value_site()
                        && matches!(call.result_source(), Some(LocalCallResultSourceV1::Ordinary(loan))
                            if loan.is_completed_static_carrier_v1())
                })
        })
    }

    /// The original Static target and this exact completed declaration agree.
    fn completed_static_lifecycle_kind_v1(
        &self, selected: &VerifiedSelectedCallableBatchMapV1,
        source: &super::StaticIncomingSourceV1,
    ) -> Option<InvokeCallResultKind> {
        use crate::mir::callable_result_representation::VerifiedCallableResultDispositionV1 as Source;
        let kind = match source.source_result() {
            Source::NullableText(exits) => self.corroborates_nullable_text_exits_v1(exits)
                .then_some(InvokeCallResultKind::NullableText),
            Source::ExactString => self.has_complete_text_result_v1()
                .then_some(InvokeCallResultKind::OwnedString),
            Source::Unavailable(_) => self.completed_text_kind_v1()
                .or_else(|| self.has_completed_static_carrier_return_v1()
                    .then_some(InvokeCallResultKind::OwnedDynamicCarrier)),
            _ => None,
        }?;
        let slot = source.target_batch_slot();
        (source.catalog_brand().is_same(selected.catalog_brand())
            && selected.batch_slot(&SelectedNormalCallableKeyV1::Cataloged(source.target().clone())) == Some(slot)
            && selected.identity_for_batch_slot(slot).is_some_and(|identity| identity.same_as(self.identity))
            && selected.role_for_batch_slot(slot) == Some(self.role)
            && self.owner == source.callee_owner()).then_some(kind)
    }

    /// R9, S2, O2: the declaration agrees with the proven source: a scalar kind of the one table of
    /// declared spellings, or complete Text exits (a `String` declaration or none).
    pub(super) fn declared_result_agrees_with_source(&self) -> bool {
        use ExactTrivialScalarAbiV1 as Scalar;
        [Scalar::I64, Scalar::Bool].into_iter().any(|want| declared_scalar_agrees_v1(self.result, self.completion, want))
            || self.has_complete_text_result_v1()
    }

    /// Agreement with the independent ExactBool source result. An absent
    /// annotation alone never proves Bool or activates its physical ABI.
    pub(super) fn declared_result_agrees_with_bool_source(&self) -> bool {
        declared_scalar_agrees_v1(self.result, self.completion, ExactTrivialScalarAbiV1::Bool)
    }

    #[cfg(test)]
    pub(crate) fn declared_result(&self) -> &DeclaredFunctionResultContractV1 {
        self.completion.function_exit_contract().declared_result()
    }

    /// Every retained terminal relation keyed by its exact exit site.
    /// An empty map does not infer Unit, an ABI kind, or empty cleanup.
    pub(crate) const fn terminal_relations(
        &self,
    ) -> &'a BTreeMap<SourceStmtSiteV1, TerminalRelationV1> {
        self.terminal_relations
    }

    /// Test-only: the sole retained relation, `None` when the row keeps
    /// zero or several exit relations — never an arbitrary pick.
    #[cfg(test)]
    pub(crate) fn sole_terminal_relation(&self) -> Option<&'a TerminalRelationV1> {
        (self.terminal_relations.len() == 1)
            .then(|| self.terminal_relations.values().next())
            .flatten()
    }

    /// Borrow the issued product; callers must not infer missing obligations
    /// from a partial summary or absent Home analysis.
    pub(crate) const fn completion(&self) -> &'a VerifiedFunctionCompletionV1 {
        self.completion
    }
}

fn text_return_source_v1(
    value: &crate::mir::resolved_semantics::home_new_prefix::TerminalValueReturnV1,
) -> bool {
    use crate::mir::resolved_semantics::home_new_prefix::TerminalReturnedSourceV1;
    use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1;
    match value.returned() {
        TerminalReturnedSourceV1::TextResidence { .. } => true,
        TerminalReturnedSourceV1::TextExpression(source) =>
            expression_return_source_v1(value, source, ExpressionValueClassV1::String),
        _ => false,
    }
}

fn expression_return_source_v1(
    value: &crate::mir::resolved_semantics::home_new_prefix::TerminalValueReturnV1,
    source: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1,
    class: crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1,
) -> bool {
    use crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1;
    source.source().owner() == value.owner()
        && source.source().root().statement() == value.return_site()
        && source.source().nodes().first().is_some_and(|node| node.site() == value.value_site())
        && source.root_class() == ExpressionLeafClassV1::Value(class)
        && source.reference_coverage_is_exact()
}

/// Immutable borrow of the same completed callable result across input finishing.
/// It shares the original Completion and terminal map; it is not another index.
#[derive(Debug, Clone)]
pub(super) struct CompletedCallResultSourceV1 {
    owner: FunctionOwnerIdV1,
    identity: CallableDeclarationIdentityV1,
    role: SelectedCallableConsumptionRoleV1,
    terminal_invoke_result: Option<InvokeCallResultKind>,
    completion: Rc<VerifiedFunctionCompletionV1>,
    terminals: Rc<BTreeMap<SourceStmtSiteV1, TerminalRelationV1>>,
}
impl PartialEq for CompletedCallResultSourceV1 {
    fn eq(&self, other: &Self) -> bool {
        self.owner == other.owner && self.identity.same_as(&other.identity) && self.role == other.role
            && Rc::ptr_eq(&self.completion, &other.completion) && Rc::ptr_eq(&self.terminals, &other.terminals)
    }
}
impl Eq for CompletedCallResultSourceV1 {}
impl CompletedCallResultSourceV1 {
    pub(super) fn corroborates(&self, selected: &VerifiedSelectedCallableBatchMapV1, source: &super::StaticIncomingSourceV1) -> bool {
        CallableResultContractRefV1::from_completion(self.owner, &self.identity, self.role, None,
            &self.completion, &self.terminals, None).completed_static_lifecycle_kind_v1(selected, source)
            .is_some_and(|kind| Some(kind) == self.terminal_invoke_result)
    }
    pub(super) fn static_lifecycle_representation_v1(&self)
        -> Option<crate::mir::callable_result_representation::VerifiedCallableResultRepresentationV1> {
        completed_lifecycle_projection_v1(self.terminal_invoke_result?).map(|(_, repr)| repr)
    }
    pub(super) fn corroborates_instance_result(
        &self, selected: &VerifiedSelectedCallableBatchMapV1,
        source: &super::LexicalInstanceCallSourceTargetV1,
        result: crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1,
    ) -> bool {
        let slot = source.target_batch_slot();
        source.target().namespace() == hakorune_mir_defs::SameModuleCallableNamespaceV1::InstanceBoxMethod
            && selected.batch_slot(&SelectedNormalCallableKeyV1::Cataloged(source.target().clone())) == Some(slot)
            && selected.identity_for_batch_slot(slot).is_some_and(|identity| identity.same_as(&self.identity))
            && selected.role_for_batch_slot(slot) == Some(self.role)
            && self.owner == source.callee_owner()
            && result.invoke_result().is_some_and(|kind| Some(kind) == self.terminal_invoke_result)
    }
    pub(super) fn matches_retained(&self, completion: &Rc<VerifiedFunctionCompletionV1>,
        terminals: &Rc<BTreeMap<SourceStmtSiteV1, TerminalRelationV1>>) -> bool {
        Rc::ptr_eq(&self.completion, completion) && Rc::ptr_eq(&self.terminals, terminals)
    }
}
/// The verified return ABI has one projection into a Local evaluation and
/// its static publication demand. Identity and input closure are independent.
fn completed_lifecycle_projection_v1(
    kind: InvokeCallResultKind,
) -> Option<(
    crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1,
    crate::mir::callable_result_representation::VerifiedCallableResultRepresentationV1,
)> {
    use crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1 as Class;
    use crate::mir::callable_result_representation::VerifiedCallableResultRepresentationV1 as Repr;
    match kind {
        InvokeCallResultKind::OwnedString => Some((Class::Text, Repr::ExactString)),
        InvokeCallResultKind::NullableText => Some((Class::Dynamic, Repr::NullableText)),
        InvokeCallResultKind::OwnedDynamicCarrier => Some((Class::OwnedDynamic, Repr::OwnedDynamicCarrier)),
        _ => None,
    }
}

impl VerifiedCallableResultContractRowV1 {
    pub(super) fn completed_instance_result_v1(
        &self, selected: &VerifiedSelectedCallableBatchMapV1, source: &super::LexicalInstanceCallSourceTargetV1,
    ) -> Option<(CompletedCallResultSourceV1, crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1)> {
        let (class, _) = completed_lifecycle_projection_v1(self.terminal_invoke_result?)?;
        let result = self.result_source_loan_v1();
        result.corroborates_instance_result(selected, source, class).then_some((result, class))
    }

    pub(super) fn completed_static_lifecycle_class_v1(
        &self,
        selected: &VerifiedSelectedCallableBatchMapV1,
        source: &super::StaticIncomingSourceV1,
    ) -> Option<crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1> {
        let kind = self.borrow().completed_static_lifecycle_kind_v1(selected, source)?;
        completed_lifecycle_projection_v1(kind).map(|(class, _)| class)
    }

    fn result_source_loan_v1(&self) -> CompletedCallResultSourceV1 {
        CompletedCallResultSourceV1 {
            owner: self.owner, identity: self.identity.clone(), role: self.role,
            terminal_invoke_result: self.terminal_invoke_result,
            completion: Rc::clone(&self.completion), terminals: Rc::clone(&self.terminal_relations),
        }
    }
    pub(super) fn corroborates_static_carrier_v1(
        &self, selected: &VerifiedSelectedCallableBatchMapV1, source: &super::StaticIncomingSourceV1,
    ) -> bool {
        let slot = source.target_batch_slot();
        source.carries_owned_dynamic_result_v1()
            && selected.batch_slot(&SelectedNormalCallableKeyV1::Cataloged(source.target().clone())) == Some(slot)
            && selected.identity_for_batch_slot(slot).is_some_and(|identity| identity.same_as(&self.identity))
            && selected.role_for_batch_slot(slot) == Some(self.role)
            && self.owner == source.callee_owner()
            && self.terminal_invoke_result == Some(InvokeCallResultKind::OwnedDynamicCarrier)
    }

    pub(super) fn completed_static_lifecycle_source_v1(&self, selected: &VerifiedSelectedCallableBatchMapV1,
        source: &super::StaticIncomingSourceV1) -> Option<CompletedCallResultSourceV1> {
        self.completed_static_lifecycle_class_v1(selected, source).map(|_| self.result_source_loan_v1())
    }
}

/// Accumulates contract rows inside the ordinary source loan. The rows are
/// already the retained contract shape — no destructure/rebuild hop — so the
/// S6C child takes one row and `seal` keeps the rest under the same ownership.
#[derive(Debug)]
pub(super) struct VerifiedCallableResultContractBuilderV1 {
    rows: Vec<VerifiedCallableResultContractRowV1>,
    source_results: Option<Rc<super::callee_result_kind::CalleeResultKindCatalogV1>>,
}

impl VerifiedCallableResultContractBuilderV1 {
    pub(super) fn new(
        source_results: Option<Rc<super::callee_result_kind::CalleeResultKindCatalogV1>>,
    ) -> Self {
        Self { rows: Vec::new(), source_results }
    }

    pub(super) fn completed_static_lifecycle_class_v1(
        &self,
        selected: &VerifiedSelectedCallableBatchMapV1,
        source: &super::StaticIncomingSourceV1,
    ) -> Option<crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1> {
        self.row(source.target_batch_slot())?.completed_static_lifecycle_class_v1(selected, source)
    }

    // Called inside the same source loan as ordinary-New candidate issuance.

    pub(super) fn push_completion_with_scalar_results(
        &mut self,
        declaration: crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticDeclarationRefV1<'_>,
        selected: &VerifiedSelectedCallableBatchMapV1,
        completion: Rc<VerifiedFunctionCompletionV1>,
        terminal_relations: BTreeMap<SourceStmtSiteV1, TerminalRelationV1>,
        scalar_results: Option<&BorrowedResultCohortV1>,
        ) -> Result<(), CallablePhysicalHeaderIssueV1> {
        let batch_slot = declaration.batch_slot();
        let result = super::physical_header::validate_declared_result(completion.as_ref(), declaration.owner(),
            batch_slot, declaration.borrowed_result().map(|row| row.as_ref()), declaration.declared_result_box())?;
        super::physical_header::require_declared_result_agrees_with_exits_v1(result, &terminal_relations, completion.as_ref(), batch_slot)?;
        let role = selected
            .role_for_batch_slot(batch_slot)
            .ok_or(CallablePhysicalHeaderIssueV1::SelectedBatchSlotUnavailable)?;
        let Some(SelectedNormalCallableKeyV1::Cataloged(key)) =
            selected.key_for_batch_slot(batch_slot)
        else {
            return Err(CallablePhysicalHeaderIssueV1::ParameterCoverage {
                _batch_slot: batch_slot,
            });
        };
        let contract = CallableResultContractRefV1::from_completion(
            declaration.owner(), declaration.identity(), role, result, &completion, &terminal_relations,
            declaration.borrowed_result(),
        );
        let nullable_exits = self.source_results.as_ref()
            .and_then(|source| source.static_evidence(key))
            .and_then(|source| match source {
                crate::mir::callable_result_representation::VerifiedCallableResultDispositionV1::NullableText(exits) => Some(exits),
                _ => None,
            });
        let terminal_invoke_result = match nullable_exits {
            Some(exits) => contract.corroborates_nullable_text_exits_v1(exits)
                .then_some(InvokeCallResultKind::NullableText),
            None => contract.issue_terminal_invoke_result_v1(scalar_results),
        };
        self.rows.push(VerifiedCallableResultContractRowV1 {
            batch_slot,
            owner: declaration.owner(),
            identity: declaration.identity().clone(),
            role,
            result,
            terminal_invoke_result,
            borrowed_result: declaration.borrowed_result().cloned(),
            completion,
            terminal_relations: Rc::new(terminal_relations),
        });
        Ok(())
    }



    /// Borrow one already-issued row during the same single source walk.
    /// No second completion or result index is constructed.
    pub(super) fn row(&self, slot: u32) -> Option<&VerifiedCallableResultContractRowV1> {
        let mut rows = self.rows.iter().filter(|row| row.batch_slot == slot);
        let row = rows.next()?;
        rows.next().is_none().then_some(row)
    }

    pub(super) fn finish(mut self) -> Self {
        self.rows.sort_by_key(|row| row.batch_slot);
        self
    }

    pub(super) fn completion_index(
        &self,
    ) -> std::collections::BTreeMap<FunctionOwnerIdV1, Rc<VerifiedFunctionCompletionV1>> {
        self.rows
            .iter()
            .map(|row| (row.owner, Rc::clone(&row.completion)))
            .collect()
    }

    pub(super) fn terminal_relation_index(
        &self,
    ) -> std::collections::BTreeMap<
        FunctionOwnerIdV1,
        Rc<BTreeMap<SourceStmtSiteV1, TerminalRelationV1>>,
    > {
        self.rows
            .iter()
            .filter(|row| !row.terminal_relations.is_empty())
            .map(|row| (row.owner, Rc::clone(&row.terminal_relations)))
            .collect()
    }

    /// Retain the collected rows as the sealed cohort. This checks
    /// correspondence, never reissues source meaning or infers absent rows.
    pub(super) fn seal(
        mut self,
    ) -> Result<VerifiedCallableResultContractCohortV1, CallableResultContractIssueV1> {
        for (index, row) in self.rows.iter().enumerate() {
            if self.rows[..index]
                .iter()
                .any(|earlier| earlier.batch_slot == row.batch_slot)
            {
                return Err(CallableResultContractIssueV1::DuplicateBatchSlot {
                    _batch_slot: row.batch_slot,
                });
            }
            if row.completion.owner() != row.owner {
                return Err(CallableResultContractIssueV1::CompletionOwnerMismatch {
                    _batch_slot: row.batch_slot,
                });
            }
        }
        self.rows.sort_by_key(|row| row.batch_slot);
        Ok(VerifiedCallableResultContractCohortV1 {
            source_results: self.source_results,
            rows: self.rows.into_boxed_slice(),
            completed_context: None,
            named_array_emissions: Box::new([]),
        })
    }
}

pub(super) fn preflight_declaration(
    declaration: crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticDeclarationRefV1<'_>,
    selected: &VerifiedSelectedCallableBatchMapV1,
    parameter_contracts: &OwnedCallableParameterContractsV1,
) -> Result<bool, CallablePhysicalHeaderIssueV1> {
    let batch_slot = declaration.batch_slot();
    if !matches!(
        selected.key_for_batch_slot(batch_slot),
        Some(crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(
            _
        ))
    ) {
        return Ok(false);
    }
    let mut contracts = parameter_contracts.for_batch_slot(batch_slot);
    let Some(contract) = contracts.next() else {
        return Ok(false);
    };
    if contracts.next().is_some() {
        return Err(CallablePhysicalHeaderIssueV1::DuplicateParameterContract {
            _batch_slot: batch_slot,
        });
    }
    if contract.owner != declaration.owner() {
        return Err(CallablePhysicalHeaderIssueV1::ParameterOwnerMismatch {
            _batch_slot: batch_slot,
        });
    }
    if contract.parameters.len() != declaration.parameter_count() as usize {
        return Err(CallablePhysicalHeaderIssueV1::ParameterCoverage {
            _batch_slot: batch_slot,
        });
    }
    if selected.role_for_batch_slot(batch_slot).is_none() {
        return Err(CallablePhysicalHeaderIssueV1::SelectedBatchSlotUnavailable);
    }
    Ok(true)
}


impl VerifiedCallableResultContractCohortV1 {
    /// Move the same package context after successful consumption. This checks
    /// correspondence, never reissues source meaning or infers absent rows.
    pub(super) fn retain_completed_context(
        mut self,
        selected: std::rc::Rc<super::selected_mapping::VerifiedSelectedCallableBatchMapV1>,
        parameters: std::rc::Rc<super::model::OwnedCallableParameterContractsV1>,
    ) -> Result<Self, super::NormalCallableSemanticPackageInstallIssueV1> {
        use super::NormalCallableSemanticPackageInstallIssueV1 as Issue;
        if self.completed_context.is_some() {
            return Err(Issue::ResultContractMismatch);
        }
        for row in &self.rows {
            if selected.key_for_batch_slot(row.batch_slot).is_none()
                || !selected
                    .identity_for_batch_slot(row.batch_slot)
                    .is_some_and(|identity| identity.same_as(&row.identity))
                || selected.role_for_batch_slot(row.batch_slot) != Some(row.role)
            {
                return Err(Issue::ResultContractMismatch);
            }
            let mut matches = parameters.for_batch_slot(row.batch_slot);
            let parameter = matches.next().ok_or(Issue::MissingParameterContract)?;
            if matches.next().is_some() {
                return Err(Issue::DuplicateParameterContract);
            }
            if parameter.owner != row.owner {
                return Err(Issue::ParameterContractOwnerMismatch);
            }
        }
        self.completed_context = Some((selected, parameters));
        Ok(self)
    }

    pub(crate) fn completed_result(
        &self,
        key: &crate::mir::builder::SelectedNormalCallableKeyV1,
    ) -> Option<CallableResultContractRefV1<'_>> {
        self.completed_result_row_v1(key).map(|row| row.borrow())
    }

    pub(super) fn completed_result_row_v1(
        &self, key: &SelectedNormalCallableKeyV1,
    ) -> Option<&VerifiedCallableResultContractRowV1> {
        let (selected, _) = self.completed_context.as_ref()?;
        self.row(selected.batch_slot(key)?)
    }

    /// Borrow the original selected key; no physical-name reconstruction.
    pub(in crate::mir::normal_callable_semantic_package) fn completed_key_for_owner_v1(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> Option<&SelectedNormalCallableKeyV1> {
        let (selected, _) = self.completed_context.as_ref()?;
        let mut matching = self.rows.iter().filter(|row| row.owner == owner);
        let row = matching.next()?;
        if matching.next().is_some()
            || !selected
                .identity_for_batch_slot(row.batch_slot)
                .is_some_and(|identity| identity.same_as(&row.identity))
        {
            return None;
        }
        selected.key_for_batch_slot(row.batch_slot)
    }


}

#[cfg(test)]
#[path = "completed_result_context_tests.rs"]
mod completed_context_tests;

impl VerifiedCallableResultContractCohortV1 {
    pub(super) fn retain_named_array_emissions(
        mut self,
        rows: Box<[super::EmittedNamedArrayRequirementV1]>,
        ledger: &super::OrdinaryNewClaimLedgerV1,
    ) -> Result<Self, super::NormalCallableSemanticPackageInstallIssueV1> {
        for row in &rows {
            let key = SelectedNormalCallableKeyV1::Cataloged(row.caller().clone());
            let agrees = match self.completed_result(&key) {
                Some(contract) => contract.owner() == row.owner(),
                None if matches!(row, super::EmittedNamedArrayRequirementV1::OwnedHolder(_)) => {
                    self.corroborates_root_array_caller_v1(ledger, row.owner(), row.caller())
                        .map_err(|issue| super::NormalCallableSemanticPackageInstallIssueV1::CoreMethodSource(issue.into()))?
                }
                None => false,
            };
            if !agrees {
                return Err(
                    super::NormalCallableSemanticPackageInstallIssueV1::CoreMethodSource(
                        "named-array-completed-owner-mismatch".into(),
                    ),
                );
            }
        }
        self.named_array_emissions = rows;
        Ok(self)
    }

    /// Root correspondence borrows the original package context; it never
    /// supplies a selected-child result contract or physical completion.
    pub(in crate::mir::normal_callable_semantic_package) fn corroborates_root_array_caller_v1(
        &self, ledger: &super::OrdinaryNewClaimLedgerV1, owner: FunctionOwnerIdV1,
        caller: &CanonicalSameModuleCallableKeyV1,
    ) -> Result<bool, String> {
        let (selected, contracts) = self.completed_context.as_ref()
            .ok_or("[freeze:contract][named-array/completed-context-missing]")?;
        Ok(ledger.checked_root_array_holder_caller_v1(owner, selected, contracts)? == Some(caller))
    }

    pub(crate) fn named_array_emissions(&self) -> &[super::EmittedNamedArrayRequirementV1] {
        &self.named_array_emissions
    }

    pub(crate) fn take_named_array_emissions(
        &mut self,
    ) -> Box<[super::EmittedNamedArrayRequirementV1]> {
        std::mem::take(&mut self.named_array_emissions)
    }
}

#[path = "result_contract_callable_keys.rs"]
pub(super) mod callable_keys;
pub(super) use callable_keys::owns_dynamic_carrier_result_v1;

impl super::VerifiedNormalCallableSemanticPackageV1 {
    pub(in crate::mir) fn original_nullable_text_exits_v1(
        &self,
        target: &CanonicalSameModuleCallableKeyV1,
    ) -> Option<&crate::mir::callable_result_representation::NullableTextExitsV1> {
        use crate::mir::callable_result_representation::VerifiedCallableResultDispositionV1;
        match self.result_contracts.source_results.as_ref()?.static_evidence(target)? {
            VerifiedCallableResultDispositionV1::NullableText(exits) => Some(exits),
            _ => None,
        }
    }

    /// Borrow the same package's completed Text declaration before installation.
    pub(crate) fn completed_static_text_result_v1(&self,
        brand: &crate::mir::builder::SameModuleCallableCatalogBrandV1,
        target: &CanonicalSameModuleCallableKeyV1,
    ) -> Option<CallableResultContractRefV1<'_>> {
        self.completed_static_result_v1(brand, target).filter(|result| result.completed_text_kind_v1().is_some())
    }

    pub(crate) fn completed_static_result_v1(&self,
        brand: &crate::mir::builder::SameModuleCallableCatalogBrandV1,
        target: &CanonicalSameModuleCallableKeyV1,
    ) -> Option<CallableResultContractRefV1<'_>> {
        if !brand.is_same(self.selected.catalog_brand()) { return None; }
        let key = SelectedNormalCallableKeyV1::Cataloged(target.clone());
        let slot = self.selected.batch_slot(&key)?;
        let row = self.result_contracts.row(slot)?;
        if !self.selected.identity_for_batch_slot(slot)?.same_as(row.identity())
            || self.selected.role_for_batch_slot(slot) != Some(row.role())
            || !self.batch.declarations().any(|declaration| declaration.batch_slot() == slot
                && declaration.owner() == row.owner() && declaration.identity().same_as(row.identity())) {
            return None;
        }
        Some(row.borrow())
    }
}
