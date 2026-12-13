//! Passive original Return requirements, before result/Completion eligibility.
//! This immutable source loan has no numeric class or executable disposition.
use super::*;
use super::super::borrowed_formal_source::{OriginalBorrowedFormalSourceV1, SourceValueAlternativeV1};
use super::super::source::CallTargetReferenceV1;
use crate::mir::resolved_semantics::{BindingKindV1, BodyMeReceiverV1};
use crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1;

#[derive(Debug)]
struct OriginalReturnSourceV1 {
    owner: FunctionOwnerIdV1,
    batch_slot: u32,
    key: CanonicalSameModuleCallableKeyV1,
    receiver: BindingRefV1,
    flow: Option<std::sync::Arc<crate::mir::resolved_semantics::source_value_flow::VerifiedSourceValueFlowV1>>,
    body: OriginalReturnBodySourceV1,
}
#[derive(Debug)]
enum OriginalReturnBodySourceV1 {
    Fields { plans: Box<[Rc<ExpressionSourcePlanV1>]>, field_values: Box<[SourceExprSiteV1]> },
    LiteralScalars { plans: Box<[Rc<ExpressionSourcePlanV1>]>, class: BorrowedResultClassV1 },
    /// Exact computed Return trees without an inferred result class. The
    /// sealed result owner remains the only authority for scalar class.
    ComputedValueReturns { plans: Box<[Rc<ExpressionSourcePlanV1>]> },
    UnitCandidate {
        body: crate::mir::compiler::located::SourceBodySiteV1,
        body_end: u32,
        bare_returns: Box<[crate::mir::resolved_semantics::SourceStmtSiteV1]>,
    },
}
#[derive(Debug, Clone)]
pub(crate) struct OriginalReturnSourceLoanV1(Rc<OriginalReturnSourceV1>);
impl PartialEq for OriginalReturnSourceLoanV1 {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for OriginalReturnSourceLoanV1 {}
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) type OriginalReturnsV1 =
    BTreeMap<FunctionOwnerIdV1, Result<Option<OriginalReturnSourceLoanV1>, String>>;

pub(super) fn exact_me_receiver_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    site: &SourceExprSiteV1,
    receiver: BindingRefV1,
) -> bool {
    input.function().variable_ref(site) == Some(ResolvedLexicalRefV1::Local(receiver))
        && matches!(input.body_shape().and_then(|shape| shape.expression_shape(site)),
            Some(BodyExpressionShapeV1::Me { receiver: BodyMeReceiverV1::Lexical(original), .. }) if *original == receiver)
}

/// Capture each original Return tree once, then select passive field requests
/// from those SAME plans. Numeric/Completion success cannot select this family.
fn original_return_plans_v1(
    input: ResolvedFunctionLoweringInputV1<'_>, receiver: BindingRefV1,
) -> Result<(Vec<Rc<ExpressionSourcePlanV1>>, Vec<SourceExprSiteV1>), String> {
    let shape = input.body_shape().ok_or_else(|| freeze("borrowed-result/original-return-shape"))?;
    let ledger = input.forest().callable_source_ledger(input.owner())
        .map_err(|_| freeze("borrowed-result/original-return-ledger"))?;
    let mut plans = Vec::new();
    let mut field_values = Vec::new();
    for statement in shape.statements() {
        let crate::mir::resolved_semantics::BodyStatementShapeV1::Return { value: Some(value), .. } = statement
            else { continue; };
        let plan = crate::mir::resolved_value_profile::expression_plan::statement_expression_source_plan_v1(
            &ledger, shape, statement.site(),
        ).map_err(|_| freeze("borrowed-result/original-return-plan"))?
            .ok_or_else(|| freeze("borrowed-result/original-return-missing"))?;
        if plan.owner() != input.owner() { return Err(freeze("borrowed-result/original-return-owner")); }
        if plan.nodes().iter().any(|node| {
            let Some((root, fields)) = plan.field_path_v1(node.site()) else { return false; };
            let crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1::Shape(
                BodyExpressionShapeV1::FieldAccess { object, .. }) = plan.nodes()[fields[0]].source()
                else { return false; };
            root == receiver && exact_me_receiver_v1(input, object, receiver)
        }) { field_values.push(value.clone()); }
        plans.push(plan);
    }
    Ok((plans, field_values))
}

impl OriginalReturnSourceLoanV1 {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn matches(
        &self,
        reference: &super::super::source::CallTargetReferenceV1,
    ) -> bool {
        self.0.owner == reference.callee_owner
            && self.0.batch_slot == reference.target_batch_slot
            && self.0.key == reference.target
            && reference.argument_sites.len() == self.0.key.arity() as usize
    }
    /// Affirmative other-result evidence, independent of scalar proof success.
    /// Every original Return has Text source evidence. This selects the result
    /// family only; acquisition, completion and physical Return remain owed.
    pub(in crate::mir::normal_callable_semantic_package) fn is_text_return_v1(&self, ingress: &PreparedBorrowedFormalIngressV1) -> bool {
        self.text_returns_with_sums_v1(
            |flow, site, binding| ingress.lend_original_read_sum_v1(flow, site, binding).is_some_and(|sum| sum.text_only()),
            |class, name| ingress.source_declared_field_sum_v1(class, name).is_some_and(|sum| sum.text_only()),
            |site| ingress.ordinary_core_source_v1(site).is_some_and(|core| core.operands().result_sum_v1().text_only()),
            false,
        )
    }
    /// Select demand only; completion and all-exit coverage remain independent.
    pub(in crate::mir::normal_callable_semantic_package) fn is_nullable_text_return_request_v1(&self, ingress: &PreparedBorrowedFormalIngressV1) -> bool {
        self.text_returns_with_sums_v1(
            |flow, site, binding| ingress.lend_original_read_sum_v1(flow, site, binding).is_some_and(|sum| sum.text_only()),
            |class, name| ingress.source_declared_field_sum_v1(class, name).is_some_and(|sum| sum.text_only()),
            |site| ingress.ordinary_core_source_v1(site).is_some_and(|core| core.operands().result_sum_v1().text_only()),
            true,
        )
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn is_original_text_return_v1(
        &self, source: &super::super::borrowed_formal_source::OriginalBorrowedFormalSourceV1,
    ) -> bool {
        self.text_returns_with_sums_v1(
            |flow, site, binding| source.lend_original_read_sum_v1(flow, site, binding).is_some_and(|sum| sum.text_only()),
            |class, name| source.source_declared_field_sum_v1(class, name).is_some_and(|sum| sum.text_only()),
            |site| source.ordinary_core_source_v1(site).is_some_and(|core| core.operands().result_sum_v1().text_only()),
            false,
        )
    }
    fn text_returns_with_sums_v1(
        &self,
        mut read_is_text: impl FnMut(&std::sync::Arc<crate::mir::resolved_semantics::source_value_flow::VerifiedSourceValueFlowV1>, &SourceExprSiteV1, BindingRefV1) -> bool,
        mut field_is_text: impl FnMut(&str, &str) -> bool,
        mut core_is_text: impl FnMut(&OwnedExprSiteV1) -> bool,
        nullable: bool,
    ) -> bool {
        use crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1 as Node;
        let plans = self.plans();
        let mut null_count = 0usize;
        let answer = !plans.is_empty() && plans.iter().all(|plan| {
            let Some(root) = plan.nodes().first() else { return false; };
            if plan.owner() != self.0.owner { return false; }
            if matches!(root.source(), Node::Literal(ResolvedLiteralSourceV1::Null)) {
                null_count += 1;
                return nullable && plan.nodes().len() == 1;
            }
            match root.source() {
                Node::Literal(crate::mir::resolved_semantics::ResolvedLiteralSourceV1::String(_)) => return true,
                Node::MethodCall => return core_is_text(&OwnedExprSiteV1::new(plan.owner(), root.site().clone())),
                Node::Reference(crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(binding)) => {
                    return self.0.flow.as_ref().is_some_and(|flow|
                        read_is_text(flow, root.site(), *binding));
                }
                _ => {}
            }
            let Node::Shape(BodyExpressionShapeV1::FieldAccess { object, field, .. }) = root.source() else { return false; };
            let Some((receiver, fields)) = plan.field_path_v1(root.site()) else { return false; };
            plan.owner() == self.0.owner && receiver == self.0.receiver && fields.len() == 1
                && plan.nodes().iter().any(|node| node.site() == object && matches!(node.source(),
                    Node::Reference(crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(binding))
                    | Node::Shape(BodyExpressionShapeV1::Me { receiver: BodyMeReceiverV1::Lexical(binding), .. }) if *binding == self.0.receiver))
                && field_is_text(self.0.key.owner(), field)
        });
        answer && (!nullable || (null_count > 0 && null_count < plans.len()))
    }
    pub(super) fn plan(&self, value: &SourceExprSiteV1) -> Option<&Rc<ExpressionSourcePlanV1>> {
        self.plans().iter().find(|plan| {
            plan.nodes()
                .first()
                .is_some_and(|node| node.site() == value)
        })
    }
    pub(super) fn field_plans(&self) -> impl Iterator<Item = &Rc<ExpressionSourcePlanV1>> {
        let values = match &self.0.body {
            OriginalReturnBodySourceV1::Fields { field_values, .. } => field_values.as_ref(),
            OriginalReturnBodySourceV1::LiteralScalars { .. }
            | OriginalReturnBodySourceV1::ComputedValueReturns { .. }
            | OriginalReturnBodySourceV1::UnitCandidate { .. } => &[],
        };
        self.plans().iter().filter(move |plan| plan.nodes().first().is_some_and(|node| values.contains(node.site())))
    }
    fn plans(&self) -> &[Rc<ExpressionSourcePlanV1>] {
        match &self.0.body {
            OriginalReturnBodySourceV1::Fields { plans, .. }
            | OriginalReturnBodySourceV1::LiteralScalars { plans, .. }
            | OriginalReturnBodySourceV1::ComputedValueReturns { plans } => plans,
            OriginalReturnBodySourceV1::UnitCandidate { .. } => &[],
        }
    }
    /// Exact computed returns may be considered only after the independent
    /// result owner has sealed a supported scalar class for the same plans.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn corroborates_scalar_class_v1(
        &self, class: BorrowedResultClassV1,
    ) -> bool {
        match &self.0.body {
            OriginalReturnBodySourceV1::Fields { .. } => class == BorrowedResultClassV1::I64,
            OriginalReturnBodySourceV1::LiteralScalars { class: original, .. } => class == *original,
            OriginalReturnBodySourceV1::ComputedValueReturns { plans } => {
                !plans.is_empty() && matches!(class, BorrowedResultClassV1::I64 | BorrowedResultClassV1::Bool)
            }
            OriginalReturnBodySourceV1::UnitCandidate { .. } => false,
        }
    }
    /// An explicit Normal null return excludes an unconditional I64 result.
    /// Only the returned root counts; a nested null operand proves nothing.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn has_null_return_v1(
        &self, reference: &super::super::source::CallTargetReferenceV1,
    ) -> bool {
        use crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1 as Node;
        self.matches(reference) && self.plans().iter().any(|plan| {
            plan.owner() == self.0.owner && plan.nodes().len() == 1
                && matches!(plan.nodes().first().map(|node| node.source()),
                    Some(Node::Literal(ResolvedLiteralSourceV1::Null)))
        })
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn is_value_return_source_v1(&self) -> bool {
        !self.plans().is_empty()
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn is_computed_value_return_source_v1(&self) -> bool {
        matches!(self.0.body, OriginalReturnBodySourceV1::ComputedValueReturns { .. })
            && self.is_value_return_source_v1()
    }
    /// Original Return purpose, independent of provisional result class.
    pub(super) fn directly_returns_call_v1(&self, call: &OwnedExprSiteV1) -> bool {
        self.0.owner == call.owner() && self.plans().iter().any(|plan|
            plan.owner() == call.owner() && plan.root().expression_site() == Some(call.site()))
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn selects_scalar_return_source_v1(
        &self, has_borrowed_definition: bool,
    ) -> bool {
        match &self.0.body {
            OriginalReturnBodySourceV1::Fields { .. } => true,
            OriginalReturnBodySourceV1::LiteralScalars { .. } => !has_borrowed_definition,
            // A computed tree is passive source evidence. Its arity says
            // nothing about the returned value; scalar promotion requires a
            // separately grounded result-cohort class.
            OriginalReturnBodySourceV1::ComputedValueReturns { .. } => false,
            OriginalReturnBodySourceV1::UnitCandidate { .. } => false,
        }
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn is_literal_scalar_v1(&self) -> bool {
        matches!(self.0.body, OriginalReturnBodySourceV1::LiteralScalars { .. })
    }
    pub(super) fn matches_declaration_v1(&self, owner: FunctionOwnerIdV1, batch_slot: u32,
        key: &CanonicalSameModuleCallableKeyV1,
    ) -> bool {
        self.0.owner == owner && self.0.batch_slot == batch_slot && &self.0.key == key
            && self.plans().iter().all(|plan| plan.owner() == owner)
    }
    pub(super) fn corroborates_literal_returns_v1(&self, returns: &[OwnedExprSiteV1], class: BorrowedResultClassV1) -> bool {
        let OriginalReturnBodySourceV1::LiteralScalars { plans, class: original } = &self.0.body else { return false };
        !plans.is_empty() && class == *original && plans.len() == returns.len()
            && plans.iter().all(|plan| plan.owner() == self.0.owner && literal_scalar_class_v1(plan) == Some(class)
                && plan.nodes().first().is_some_and(|node| returns.iter()
                    .filter(|site| site.owner() == self.0.owner && site.site() == node.site()).count() == 1))
            && returns.iter().all(|site| plans.iter().filter(|plan| plan.nodes().first()
                .is_some_and(|node| plan.owner() == site.owner() && node.site() == site.site())).count() == 1)
    }
    /// No return needs a retained borrowed Mul product: every Multiply of a plan is
    /// an ordinary I64 operation over exact values, as `plain_multiply` states.
    pub(super) fn corroborates_no_borrowed_mul_returns_v1(
        &self,
        returns: &[OwnedExprSiteV1],
        plain_multiply: impl Fn(&Rc<ExpressionSourcePlanV1>) -> bool,
    ) -> bool {
        let plans = self.plans();
        !plans.is_empty() && plans.len() == returns.len()
            && plans.iter().all(|plan| {
                let Some(site) = plan.root().expression_site() else { return false };
                plan.owner() == self.0.owner
                    && returns.iter().filter(|returned| returned.owner() == plan.owner() && returned.site() == site).count() == 1
                    && plan.nodes().iter().all(|node| node.binary().is_none_or(|binary|
                        binary.operator() != crate::mir::resolved_semantics::ResolvedBinaryOperatorV1::Multiply
                            || plain_multiply(plan)))
            })
            && returns.iter().all(|returned| plans.iter().filter(|plan|
                plan.root().expression_site().is_some_and(|site|
                    plan.owner() == returned.owner() && site == returned.site())).count() == 1)
    }
    pub(in crate::mir::normal_callable_semantic_package) fn is_unit_candidate_v1(&self) -> bool {
        matches!(self.0.body, OriginalReturnBodySourceV1::UnitCandidate { .. })
    }
    /// Corroboration against the existing canonical Completion, never issuance.
    pub(in crate::mir::normal_callable_semantic_package) fn matches_unit_completion_v1(
        &self, completion: &crate::mir::resolved_control_flow::VerifiedFunctionCompletionV1,
    ) -> bool {
        use crate::mir::resolved_control_flow::{DeclaredFunctionResultContractV1, SealedFunctionExitDispositionV1 as Exit};
        let OriginalReturnBodySourceV1::UnitCandidate { body, body_end, bare_returns } = &self.0.body else { return false; };
        if completion.owner() != self.0.owner || completion.returns_value()
            || completion.explicit_sites() != bare_returns.as_ref()
            || !matches!(completion.function_exit_contract().declared_result(), DeclaredFunctionResultContractV1::Unannotated)
            || completion.implicit_body_end().is_some_and(|(original, end)| original != body || end != *body_end)
        { return false; }
        matches!(completion.function_exit_contract().disposition(),
            Exit::ExplicitUnit { .. } | Exit::ExplicitUnitSet { .. }
            | Exit::ImplicitUnit { .. } | Exit::ExplicitUnitSetWithImplicitEnd { .. })
    }
    pub(super) fn receiver(&self) -> BindingRefV1 {
        self.0.receiver
    }
}

fn literal_scalar_class_v1(plan: &ExpressionSourcePlanV1) -> Option<BorrowedResultClassV1> {
    use crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1 as Node;
    if plan.nodes().len() != 1 { return None; }
    let Node::Literal(literal) = plan.nodes().first()?.source() else { return None };
    primitive_literal_class_v1(literal)
}

fn primitive_literal_class_v1(literal: &ResolvedLiteralSourceV1) -> Option<BorrowedResultClassV1> {
    match literal {
        ResolvedLiteralSourceV1::Integer(_) => Some(BorrowedResultClassV1::I64),
        ResolvedLiteralSourceV1::Bool(_) => Some(BorrowedResultClassV1::Bool),
        _ => None,
    }
}

/// Reuse the existing result owner map across raw capture and qualification.
/// No Completion query participates in affirmative source-family selection.
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn prepare_original_returns_v1(
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    selected: &VerifiedSelectedCallableBatchMapV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
) -> OriginalReturnsV1 {
    contracts.iter().filter(|contract|
        contract.mode == crate::mir::callable_parameter_contract::CallableParameterDeclarationModeV1::InstanceBoxMethod).map(|contract| {
        let source = batch.with_lowering_input(contract.batch_slot, |input| {
            let key = selected.key_for_batch_slot(contract.batch_slot).and_then(|key| match key {
                crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(key) => Some(key), _ => None,
            }).ok_or_else(|| freeze("borrowed-result/original-return-key"))?;
            if input.owner() != contract.owner || input.function().owner() != contract.owner
                || key.namespace() != hakorune_mir_defs::SameModuleCallableNamespaceV1::InstanceBoxMethod || key.arity() as usize != contract.parameters.len()
                || contracts.for_owner(contract.owner).count() != 1
                || contract.parameters.iter().enumerate().any(|(ordinal, row)|
                    row.ordinal as usize != ordinal || row.binding.owner() != input.owner())
            { return Err(freeze("borrowed-result/original-return-owner")); }
            let mut receivers = input.function().bindings().filter(|(_, row)| row.kind() == BindingKindV1::Receiver);
            let receiver = receivers.next().map(|(binding, _)| binding).ok_or_else(|| freeze("borrowed-result/original-return-receiver"))?;
            if receivers.next().is_some() { return Err(freeze("borrowed-result/original-return-receiver")); }
            let (plans, field_values) = original_return_plans_v1(input, receiver)?;
            let literal_class = plans.first().and_then(|plan| literal_scalar_class_v1(plan))
                .filter(|class| plans.iter().all(|plan| literal_scalar_class_v1(plan) == Some(*class)));
            let body = if !field_values.is_empty() && contract.parameters.is_empty() {
                OriginalReturnBodySourceV1::Fields { plans: plans.into_boxed_slice(), field_values: field_values.into_boxed_slice() }
            } else if let Some(class) = literal_class {
                OriginalReturnBodySourceV1::LiteralScalars { plans: plans.into_boxed_slice(), class }
            } else if !plans.is_empty() {
                OriginalReturnBodySourceV1::ComputedValueReturns { plans: plans.into_boxed_slice() }
            } else {
                let shape = input.body_shape().ok_or_else(|| freeze("unit-source/body-shape"))?;
                if shape.statements().iter().any(|statement| matches!(statement,
                    crate::mir::resolved_semantics::BodyStatementShapeV1::Return { value: Some(_), .. })) { return Ok(None); }
                let original = input.source().root_body().map_err(|_| freeze("unit-source/body"))?;
                OriginalReturnBodySourceV1::UnitCandidate {
                    body: original.site().clone(),
                    body_end: u32::try_from(original.statements().len()).map_err(|_| freeze("unit-source/body-length"))?,
                    bare_returns: shape.statements().iter().filter_map(|statement| match statement {
                        crate::mir::resolved_semantics::BodyStatementShapeV1::Return { site, value: None } => Some(site.clone()),
                        _ => None,
                    }).collect(),
                }
            };
            Ok(Some(OriginalReturnSourceLoanV1(Rc::new(OriginalReturnSourceV1 {
                owner: input.owner(), batch_slot: contract.batch_slot, key: key.clone(), receiver,
                flow: input.function().expression_source().value_flow().cloned(), body,
            }))))
        }).map_err(|_| freeze("borrowed-result/original-return-input")).and_then(|result| result);
        (contract.owner, source)
    }).collect()
}

/// Raw Return capture and optional numeric qualification share one owner row.
/// Numeric refusal/profile retirement never destroys the immutable source loan.
#[derive(Debug)]
struct OriginalResultRowV1 {
    original: Result<Option<OriginalReturnSourceLoanV1>, String>,
    scalar: Option<Result<BorrowedI64ResultSourceV1, String>>,
    declared_borrow: Option<std::sync::Arc<crate::mir::callable_semantic_batch::ResolvedCallableBorrowedResultDeclarationV1>>,
}
type ScalarResultV1 = Result<BorrowedI64ResultSourceV1, String>;

#[derive(Debug)]
pub(in crate::mir::normal_callable_semantic_package) struct BorrowedResultCohortV1 {
    rows: BTreeMap<FunctionOwnerIdV1, OriginalResultRowV1>,
    pub(super) field_candidates: Result<Rc<composition::FieldCandidatesV1>, String>,
    pub(super) field_component: Result<Option<Rc<composition::ClosedFieldComponentV1>>, String>,
}
impl Default for BorrowedResultCohortV1 {
    fn default() -> Self { Self::unavailable(freeze("borrowed-result/original-cohort-unprepared")) }
}
impl BorrowedResultCohortV1 {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn unavailable(issue: String) -> Self {
        Self::unavailable_with_original_v1(issue, BTreeMap::new())
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn unavailable_with_original_v1(issue: String, originals: OriginalReturnsV1) -> Self {
        Self { rows: originals.into_iter().map(|(owner, original)|
            (owner, OriginalResultRowV1 { original, scalar: None, declared_borrow: None })).collect(),
            field_candidates: Err(issue.clone()), field_component: Err(issue) }
    }
    pub(super) fn from_original_returns_v1(originals: OriginalReturnsV1) -> Self {
        Self::unavailable_with_original_v1(freeze("borrowed-result/original-cohort-unprepared"), originals)
    }
    /// Preserve the original result owner in this SAME Return row.
    pub(super) fn retain_declared_borrowed_results_v1(&mut self, batch: &VerifiedResolvedCallableSemanticBatchV1) {
        for declaration in batch.declarations() {
            if let Some(borrowed) = declaration.borrowed_result() {
                self.rows.entry(declaration.owner()).or_insert_with(|| OriginalResultRowV1 {
                    original: Ok(None), scalar: None, declared_borrow: None,
                }).declared_borrow = Some(std::sync::Arc::clone(borrowed));
            }
        }
    }
    pub(in crate::mir::normal_callable_semantic_package) fn declared_borrowed_result_v1(&self, owner: FunctionOwnerIdV1)
        -> Option<&std::sync::Arc<crate::mir::callable_semantic_batch::ResolvedCallableBorrowedResultDeclarationV1>> {
        self.rows.get(&owner)?.declared_borrow.as_ref()
    }
    pub(super) fn value_return_owners_v1(&self) -> impl Iterator<Item = FunctionOwnerIdV1> + '_ {
        self.rows.iter().filter_map(|(owner, row)| row.original.as_ref().ok()?.as_ref()?
            .is_value_return_source_v1().then_some(*owner))
    }
    #[cfg(test)]
    pub(super) fn prepared(rows: BTreeMap<FunctionOwnerIdV1, ScalarResultV1>,
        field_candidates: Rc<composition::FieldCandidatesV1>,
    ) -> Self {
        let mut cohort = Self::from_original_returns_v1(BTreeMap::new());
        cohort.field_candidates = Ok(field_candidates);
        cohort.field_component = Ok(None);
        for (owner, scalar) in rows { cohort.insert(owner, scalar); }
        cohort
    }
    pub(super) fn require_field_component_v1(&self, component: &Rc<composition::ClosedFieldComponentV1>) -> Result<(), String> {
        let original = self.field_candidates.as_ref().map_err(Clone::clone)?;
        let retained = self.field_component.as_ref().map_err(Clone::clone)?.as_ref()
            .ok_or_else(|| freeze("borrowed-result/field-component-unsealed"))?;
        if !Rc::ptr_eq(retained, component) || !component.belongs_to(original) {
            return Err(freeze("borrowed-result/field-component-identity"));
        }
        Ok(())
    }
    /// Source-only loan, independent of absence/error/sealing of a scalar row.
    pub(in crate::mir::normal_callable_semantic_package) fn original_return_source_v1(&self, owner: &FunctionOwnerIdV1)
        -> Result<Option<&OriginalReturnSourceLoanV1>, String> {
        self.rows.get(owner).map(|row| row.original.as_ref().map(Option::as_ref).map_err(Clone::clone))
            .unwrap_or(Ok(None))
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn instance_result_classes_v1(
        &self,
        needs: &[Result<Option<PreparedSourceCallNeedV1>, String>],
        source: Option<&OriginalBorrowedFormalSourceV1>,
    ) -> Vec<(
        CallTargetReferenceV1,
        BTreeSet<SourceValueAlternativeV1>,
    )> {
        use crate::mir::normal_callable_semantic_package::callee_result_kind::CallResultSumSourceV1;
        // Default-off: why a Call need stays without a result class.
        let unclassified = |reference: &CallTargetReferenceV1, why: &str| {
            if crate::config::env::builder_debug_enabled() {
                eprintln!("[result-class] unclassified call={:?} callee={:?}: {why}", reference.call_site, reference.callee_owner);
            }
        };
        needs
            .iter()
            .filter_map(|row| {
                if crate::config::env::builder_debug_enabled() {
                    if let Err(error) = row { eprintln!("[result-class] need refused: {error}"); }
                }
                let need = match row.as_ref().ok()?.as_ref() {
                    Some(need) => need,
                    None => {
                        if crate::config::env::builder_debug_enabled() { eprintln!("[result-class] no need row"); }
                        return None;
                    }
                };
                let reference = need.reference();
                if let Some(class) = need.result_requirement().borrowed_nullable_local_source()
                    .and_then(|loan| loan.map_slot_class_for_original_call_v1(&reference))
                {
                    // MapSlot yields a nominal class with possible Null. This
                    // carries no receiver liveness or entry permission.
                    let values = CallResultSumSourceV1::NullableNominal(class).original_call_sum_alternatives_v1()?;
                    return Some((reference, values));
                }
                if crate::config::env::builder_debug_enabled() {
                    eprintln!("[result-class] need call={:?} callee={:?}", reference.call_site, reference.callee_owner);
                }
                let retained = self.original_return_source_v1(&reference.callee_owner).ok().flatten();
                if retained.is_some_and(|original| original.matches(&reference)
                    && source.is_some_and(|source| original.is_original_text_return_v1(source)))
                {
                    return Some((reference, CallResultSumSourceV1::OriginalValue(SourceValueAlternativeV1::Text).original_call_sum_alternatives_v1()?));
                }
                // Result classes belong to the original Return cohort, including
                // strict input and stored-receiver calls. This source projection
                // grants neither receiver admission nor execution permission.
                let original = match need.result_requirement() {
                    LexicalCallSourceResultRequirementV1::ScalarReturnSource(original) => original,
                    LexicalCallSourceResultRequirementV1::ExistingBorrowedResult =>
                        match retained {
                            Some(original) => original,
                            None => {
                                unclassified(&reference, "no original return source for the callee");
                                return None;
                            }
                        },
                    _ => {
                        unclassified(&reference, "result requirement is not a scalar return source");
                        return None;
                    }
                };
                let class = self.source_value_alternative_for_v1(&reference, original);
                if class.is_none() {
                    unclassified(&reference, "return source has no single value class");
                }
                Some((reference, CallResultSumSourceV1::OriginalValue(class?).original_call_sum_alternatives_v1()?))
            })
            .collect()
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn source_value_alternative_for_v1(
        &self,
        reference: &crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::CallTargetReferenceV1,
        original: &OriginalReturnSourceLoanV1,
    ) -> Option<super::super::borrowed_formal_source::SourceValueAlternativeV1> {
        use super::super::borrowed_formal_source::SourceValueAlternativeV1 as SourceValue;
        if !original.matches(reference) {
            return None;
        }
        let proof = self.get(&reference.callee_owner)?.as_ref().ok()?;
        if !proof.matches_original_return_v1(original)
            || !matches!(proof.phase, pending::BorrowedResultSourcePhaseV1::Pending { .. })
        {
            return None;
        }
        match proof.class {
            BorrowedResultClassV1::I64 => Some(SourceValue::SignedI64),
            BorrowedResultClassV1::Bool => Some(SourceValue::Bool),
            BorrowedResultClassV1::UnresolvedScalar | BorrowedResultClassV1::Nullable => None,
        }
    }
    /// Retained source kind only; no executable or Normal-only permission.
    pub(in crate::mir::normal_callable_semantic_package) fn source_result_class_v1(&self, owner: &FunctionOwnerIdV1)
        -> Option<crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1> {
        use crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1 as Class;
        match self.get(owner)?.as_ref().ok()?.class {
            BorrowedResultClassV1::I64 => Some(Class::I64),
            BorrowedResultClassV1::Bool => Some(Class::Bool),
            BorrowedResultClassV1::Nullable | BorrowedResultClassV1::UnresolvedScalar => None,
        }
    }
    /// The callee's explicit value returns are a Normal-only exact i64 (see
    /// `BorrowedI64ResultSourceV1::is_normal_i64_result_v1`).
    pub(in crate::mir::normal_callable_semantic_package) fn is_normal_i64_result_v1(&self, owner: &FunctionOwnerIdV1) -> bool {
        self.get(owner).and_then(|row| row.as_ref().ok()).is_some_and(|proof| proof.is_normal_i64_result_v1())
    }
    // Existing scalar-map projection. No caller sees source-only rows as a
    // successful or unresolved numeric result; ordering is still canonical.
    pub(in crate::mir::normal_callable_semantic_package) fn get(&self, owner: &FunctionOwnerIdV1) -> Option<&ScalarResultV1> {
        self.rows.get(owner)?.scalar.as_ref()
    }
    pub(in crate::mir::normal_callable_semantic_package) fn get_mut(&mut self, owner: &FunctionOwnerIdV1) -> Option<&mut ScalarResultV1> {
        self.rows.get_mut(owner)?.scalar.as_mut()
    }
    pub(in crate::mir::normal_callable_semantic_package) fn iter(&self) -> impl Iterator<Item = (&FunctionOwnerIdV1, &ScalarResultV1)> {
        self.rows.iter().filter_map(|(owner, row)| row.scalar.as_ref().map(|scalar| (owner, scalar)))
    }
    pub(in crate::mir::normal_callable_semantic_package) fn iter_mut(&mut self) -> impl Iterator<Item = (&FunctionOwnerIdV1, &mut ScalarResultV1)> {
        self.rows.iter_mut().filter_map(|(owner, row)| row.scalar.as_mut().map(|scalar| (owner, scalar)))
    }
    pub(in crate::mir::normal_callable_semantic_package) fn values_mut(&mut self) -> impl Iterator<Item = &mut ScalarResultV1> {
        self.iter_mut().map(|(_, scalar)| scalar)
    }
    pub(in crate::mir::normal_callable_semantic_package) fn insert(&mut self, owner: FunctionOwnerIdV1, scalar: ScalarResultV1) -> Option<ScalarResultV1> {
        self.rows.entry(owner).or_insert_with(|| OriginalResultRowV1 { original: Ok(None), scalar: None, declared_borrow: None }).scalar.replace(scalar)
    }
    pub(in crate::mir::normal_callable_semantic_package) fn retain(&mut self, mut keep: impl FnMut(&FunctionOwnerIdV1, &mut ScalarResultV1) -> bool) {
        for (owner, row) in &mut self.rows {
            if let Some(mut scalar) = row.scalar.take() {
                if keep(owner, &mut scalar) { row.scalar = Some(scalar); }
            }
        }
    }
    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn values(&self) -> impl Iterator<Item = &ScalarResultV1> { self.iter().map(|(_, scalar)| scalar) }
    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn keys(&self) -> impl Iterator<Item = &FunctionOwnerIdV1> { self.iter().map(|(owner, _)| owner) }
    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn len(&self) -> usize { self.iter().count() }
    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn is_empty(&self) -> bool { self.iter().next().is_none() }
    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn remove(&mut self, owner: &FunctionOwnerIdV1) -> Option<ScalarResultV1> { self.rows.get_mut(owner)?.scalar.take() }
    #[cfg(test)]
    pub(in crate::mir::normal_callable_semantic_package) fn clear(&mut self) { for row in self.rows.values_mut() { row.scalar = None; } }
}
#[cfg(test)]
impl std::ops::Index<&FunctionOwnerIdV1> for BorrowedResultCohortV1 {
    type Output = ScalarResultV1;
    fn index(&self, owner: &FunctionOwnerIdV1) -> &Self::Output { self.get(owner).expect("existing scalar result row") }
}
