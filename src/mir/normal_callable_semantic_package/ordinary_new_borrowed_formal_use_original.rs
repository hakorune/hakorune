//! Canonical original read/use obligations, independent of transport classifiers.
//! Source identity only: no current read, execution, object or ABI authority.
use super::*;
use crate::mir::resolved_semantics::source_value_flow::VerifiedSourceValueFlowV1;
use crate::mir::resolved_semantics::ResolvedInitializerRelationV1;
use crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1;
use std::{collections::BTreeSet, sync::Arc};

#[derive(Debug)]
pub(super) struct AliasFlowUnavailable;

#[derive(Debug)]
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call)
struct OriginalFormalUseSourceV1
{
    owner: FunctionOwnerIdV1,
    batch_slot: u32,
    mode: crate::mir::callable_parameter_contract::CallableParameterDeclarationModeV1,
    parameters: Box<[(u32, BindingRefV1, CallableParameterContractKindV1)]>,
    roots: BTreeMap<BindingRefV1, BindingRefV1>,
    reads: Rc<BTreeMap<SourceExprSiteV1, ResolvedLexicalRefV1>>,
    return_plans: Option<Box<[std::rc::Rc<ExpressionSourcePlanV1>]>>,
    flow: Option<Arc<VerifiedSourceValueFlowV1>>,
    initializers: Rc<BTreeMap<SourceBindingSiteV1, ResolvedInitializerRelationV1>>,
    assignments: Rc<BTreeMap<SourceExprSiteV1, ResolvedAssignmentTargetV1>>,
    captures: Box<[(OwnedExprSiteV1, BindingRefV1, bool)]>,
    scalar_expression_use_requested: bool,
    /// The declaration's exit plan, lent before the body walk. Holding it
    /// requests no acquisition; the walk reads the same plan.
    planned_return: Option<Rc<crate::mir::callable_result_representation::NormalCarrierResultPlanV1>>,
}
impl OriginalFormalUseSourceV1 {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn is_unannotated_static_method_v1(
        &self,
    ) -> bool {
        self.mode == crate::mir::callable_parameter_contract::CallableParameterDeclarationModeV1::StaticBoxMethod
            && self.parameters.iter()
                .all(|(_, _, kind)| *kind == CallableParameterContractKindV1::OpaqueHandle)
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn issue(
        input: ResolvedOwnerLoweringInputV1<'_>,
        contract: &OwnedCallableParameterContractDeclarationV1,
        planned_return: Option<Rc<crate::mir::callable_result_representation::NormalCarrierResultPlanV1>>,
    ) -> Result<Rc<Self>, BorrowedFormalUseDraftErrorV1> {
        let function = input.core();
        if input.owner() != contract.owner
            || function.owner() != contract.owner
            || function
                .declaration_sites()
                .filter(|site| matches!(site, SourceBindingSiteV1::Parameter { .. }))
                .count()
                != contract.parameters.len()
        {
            return Err(BorrowedFormalUseDraftErrorV1::SourceIdentity);
        }
        let mut origins = BTreeMap::new();
        for (index, formal) in contract.parameters.iter().enumerate() {
            if formal.ordinal as usize != index
                || formal.binding.owner() != contract.owner
                || function.declaration_binding(&SourceBindingSiteV1::Parameter {
                    index: formal.ordinal,
                }) != Some(formal.binding)
                || !matches!(function.binding(formal.binding).map(|row| row.kind()),
                Some(BindingKindV1::Parameter { index }) if index == formal.ordinal)
            {
                return Err(BorrowedFormalUseDraftErrorV1::SourceIdentity);
            }
            if contract.borrows_ordinary_input_v1(formal) {
                if origins.insert(formal.binding, formal.binding).is_some() {
                    return Err(BorrowedFormalUseDraftErrorV1::SourceIdentity);
                }
            }
        }

        let source_rows = function.data();
        let reads = Rc::clone(&source_rows.variable_uses);
        let assignments = Rc::clone(&source_rows.assignment_targets);
        let return_plans = input.body_shape().and_then(|shape| {
            let ledger = input.forest().callable_source_ledger(input.owner()).ok()?;
            let mut plans = Vec::new();
            for statement in shape.statements() {
                if !matches!(statement,
                    crate::mir::resolved_semantics::BodyStatementShapeV1::Return { value: Some(_), .. }) {
                    continue;
                }
                plans.push(crate::mir::resolved_value_profile::expression_plan::statement_expression_source_plan_v1(
                    &ledger, shape, statement.site()).ok()??);
            }
            Some(plans.into_boxed_slice())
        });
        let mut captures = Vec::new();
        for (owner, product) in input.forest().semantic_owners() {
            for (site, target) in product.assignment_targets() {
                if let ResolvedAssignmentTargetV1::UpvarRebind(upvar) = target {
                    if upvar.source().owner() == input.owner() {
                        captures.push((
                            OwnedExprSiteV1::new(owner, site.clone()),
                            upvar.source(),
                            true,
                        ));
                    }
                }
            }
            for (site, reference) in product.variable_refs() {
                if let ResolvedLexicalRefV1::Upvar(upvar) = reference {
                    if upvar.source().owner() == input.owner() {
                        captures.push((
                            OwnedExprSiteV1::new(owner, site.clone()),
                            upvar.source(),
                            false,
                        ));
                    }
                }
            }
        }
        let mut original = Self {
            owner: input.owner(),
            batch_slot: contract.batch_slot,
            mode: contract.mode,
            parameters: contract
                .parameters
                .iter()
                .map(|row| (row.ordinal, row.binding, row.kind.clone()))
                .collect(),
            roots: origins,
            reads,
            return_plans,
            flow: function.expression_source().value_flow().map(Arc::clone),
            initializers: Rc::clone(function.expression_source().initializer_rows()),
            assignments,
            captures: captures.into_boxed_slice(),
            scalar_expression_use_requested: false,
            planned_return,
        };
        original.scalar_expression_use_requested = original.observe_scalar_expression_use_v1(input)?;
        Ok(Rc::new(original))
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn dynamic_return_roots_v1(
        &self,
    ) -> impl Iterator<Item = BindingRefV1> + '_ {
        self.return_plans.iter().flatten().filter_map(|plan| {
            let node = plan.nodes().first()?;
            self.tagged_entry_at_v1(node.site()).map(|(_, root)| root)
        })
    }

    /// The declaration's plan returns a borrowed formal in an owned carrier.
    /// Neither body uses nor caller actuals take part in this answer.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn plans_borrowed_return_v1(&self) -> bool {
        self.planned_return.is_some()
    }

    /// The declaration's plan also carries an exit which is not a borrow.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn plans_mixed_return_v1(&self) -> bool {
        self.planned_return.as_ref().is_some_and(|plan| !plan.borrows_every_exit_v1())
    }

    /// The body's plan must be the one this declaration's entrance holds:
    /// the same object, so another owner's equal-looking plan is refused.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn corroborates_planned_return_v1(
        &self, owner: FunctionOwnerIdV1,
        body: Option<&crate::mir::callable_result_representation::NormalCarrierResultPlanV1>,
    ) -> bool {
        self.owner == owner && match (self.planned_return.as_deref(), body) {
            (Some(entrance), Some(body)) => std::ptr::eq(entrance, body),
            (entrance, body) => entrance.is_none() && body.is_none(),
        }
    }

    /// Original evaluation purposes select work before domain/use completion.
    /// A scalar SUM alone cannot activate a previously unsupported Return.
    fn observe_scalar_expression_use_v1(&self, input: ResolvedOwnerLoweringInputV1<'_>)
        -> Result<bool, BorrowedFormalUseDraftErrorV1> {
        use crate::mir::resolved_value_profile::expression_plan::{
            assignment_expression_source_plan_v1, condition_expression_source_plan_v1,
            local_expression_source_plan_v1, loop_condition_expression_source_plan_v1, ExpressionNodeSourceV1,
        };
        if self.roots.is_empty() { return Ok(false); }
        let reject = |_| BorrowedFormalUseDraftErrorV1::SourceIdentity;
        let Some(shape) = input.body_shape() else { return Ok(false) };
        let ledger = input.forest().callable_source_ledger(input.owner()).map_err(reject)?;
        let assignments = shape.assignment_sources().iter().filter(|assignment|
            matches!(input.core().assignment_target(assignment.target_site()),
                Some(ResolvedAssignmentTargetV1::FieldWrite { .. })))
            .map(|assignment| assignment_expression_source_plan_v1(&ledger, shape, assignment));
        let conditions = input.core().if_region_sites()
            .map(|site| condition_expression_source_plan_v1(input, site))
            .chain(input.core().loop_sites()
                .map(|site| loop_condition_expression_source_plan_v1(input, site)));
        let initializers = input.core().expression_source().initializers().filter(|row| row.initializer_site().is_some())
            .map(|row| local_expression_source_plan_v1(&ledger, Some(shape), row));
        for plan in assignments.chain(conditions).chain(initializers) {
            let plan = plan.map_err(|_| BorrowedFormalUseDraftErrorV1::SourceIdentity)?;
            for (_, node) in plan.nodes_outside_calls() {
                let ExpressionNodeSourceV1::Reference(ResolvedLexicalRefV1::Local(binding)) = node.source() else { continue };
                if self.reads.get(node.site()) != Some(&ResolvedLexicalRefV1::Local(*binding)) {
                    return Err(BorrowedFormalUseDraftErrorV1::SourceIdentity);
                }
                if self.roots.get(binding) == Some(binding) { return Ok(true); }
                if let Ok(Some(_)) = self.borrowed_root_for_read(node.site(), *binding, |_| true) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn scalar_expression_use_requested_v1(&self) -> bool {
        self.scalar_expression_use_requested
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn matches_contract(
        &self,
        contract: &OwnedCallableParameterContractDeclarationV1,
    ) -> bool {
        self.owner == contract.owner
            && self.batch_slot == contract.batch_slot
            && self.mode == contract.mode
            && self.parameters.len() == contract.parameters.len()
            && self.parameters.iter().zip(&contract.parameters).all(
                |((ordinal, binding, kind), row)| {
                    *ordinal == row.ordinal && *binding == row.binding && kind == &row.kind
                },
            )
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn roots(
        &self,
    ) -> &BTreeMap<BindingRefV1, BindingRefV1> {
        &self.roots
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn reads(
        &self,
    ) -> impl Iterator<Item = (&SourceExprSiteV1, &ResolvedLexicalRefV1)> {
        self.reads.iter()
    }
    /// A local read can satisfy the borrowed-input use census without a Home
    /// evaluation only when its complete resolver value graph has no path to
    /// any borrowed entry. Joins are followed with cycle protection; unknown
    /// nodes and non-local references remain unproved.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn corroborates_non_entry_source_read_v1(
        &self,
        site: &SourceExprSiteV1,
        binding: BindingRefV1,
        entry_origins: &BTreeMap<BindingRefV1, BindingRefV1>,
        consumed: &dyn Fn(&SourceExprSiteV1) -> bool,
    ) -> bool {
        use crate::mir::resolved_semantics::source_value_flow::{
            SourceValueOriginV1, SourceValueRefV1, VerifiedSourceValueFlowV1,
        };

        fn visit(
            value: SourceValueRefV1,
            flow: &VerifiedSourceValueFlowV1,
            reads: &BTreeMap<SourceExprSiteV1, ResolvedLexicalRefV1>,
            entry_origins: &BTreeMap<BindingRefV1, BindingRefV1>,
            consumed: &dyn Fn(&SourceExprSiteV1) -> bool,
            active: &mut BTreeSet<SourceValueRefV1>,
            complete: &mut BTreeSet<SourceValueRefV1>,
            grounded: &mut bool,
        ) -> bool {
            if complete.contains(&value) {
                return true;
            }
            if !active.insert(value) {
                return true;
            }
            let result = match flow.origin(value) {
                Some(SourceValueOriginV1::Entry(binding)) => {
                    *grounded = true;
                    !entry_origins.contains_key(binding)
                }
                Some(SourceValueOriginV1::Expression(root)) => {
                    let root_path = root.node().segments();
                    // A computed value is a definition of its own.
                    *grounded = true;
                    reads
                        .iter()
                        .filter(|(read_site, _)| {
                            read_site.node().segments().starts_with(root_path)
                        })
                        .all(|(read_site, reference)| {
                            // A read swallowed by a scalar-result Core call flows nowhere.
                            if consumed(read_site) { return true; }
                            let ResolvedLexicalRefV1::Local(read_binding) = reference else {
                                return false;
                            };
                            if read_binding.owner() != flow.owner()                            {
                                return false;
                            }
                            flow.read(read_site, *read_binding).is_some_and(|dependency| {
                                visit(
                                    dependency,
                                    flow,
                                    reads,
                                    entry_origins,
                                    consumed,
                                    active,
                                    complete,
                                    grounded,
                                )
                            })
                        })
                }
                Some(SourceValueOriginV1::Join { incoming, .. }) => {
                    !incoming.is_empty()
                        && incoming.iter().all(|(_, dependency)| {
                            visit(
                                *dependency,
                                flow,
                                reads,
                                entry_origins,
                                consumed,
                                active,
                                complete,
                                grounded,
                            )
                        })
                }
                Some(SourceValueOriginV1::Unknown | SourceValueOriginV1::AssignmentResult { .. }) | None => false,
            };
            active.remove(&value);
            if result {
                complete.insert(value);
            }
            result
        }

        if binding.owner() != self.owner
            || self.reads.get(site) != Some(&ResolvedLexicalRefV1::Local(binding))
        {
            return false;
        }
        let Some(flow) = self
            .flow
            .as_deref()
            .filter(|flow| flow.owner() == self.owner && flow.is_complete())
        else {
            return false;
        };
        let Some(value) = flow.read(site, binding) else {
            return false;
        };
        // A cycle alone proves nothing: some definition must have been reached.
        let mut grounded = false;
        visit(
            value,
            flow,
            &self.reads,
            entry_origins,
            consumed,
            &mut BTreeSet::new(),
            &mut BTreeSet::new(),
            &mut grounded,
        ) && grounded
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call)
    fn cover_exact_bool_static_return_reads_v1(
        &self,
        owner: FunctionOwnerIdV1,
        batch_slot: u32,
        incoming: &[&super::BorrowedIncomingCallDraftV1],
        origins: &BTreeMap<BindingRefV1, BindingRefV1>,
        covered: &mut std::collections::BTreeSet<(SourceExprSiteV1, BindingRefV1)>,
    ) -> Result<Option<bool>, String> {
        let exact_bool_static = !incoming.is_empty() && incoming.iter().all(|call| match &call.source {
            super::BorrowedIncomingSourceV1::Static(source) => source.call_site() == &call.call
                && source.callee_owner() == owner && source.target_batch_slot() == batch_slot
                && matches!(source.source_result(),
                    crate::mir::callable_result_representation::VerifiedCallableResultDispositionV1::ExactBool { .. }),
            _ => false,
        });
        if !exact_bool_static { return Ok(None); }
        let Some(plans) = self.return_plans.as_deref() else { return Ok(Some(false)); };
        use crate::mir::resolved_value_profile::{
            expression_children::ExpressionChildrenV1,
            expression_plan::{ExpressionNodeSourceV1, ExpressionPlanRootV1},
            expression_root::StatementExpressionRoleV1,
        };
        for plan in plans {
            let ExpressionPlanRootV1::Statement { role: StatementExpressionRoleV1::ReturnValue, value, .. }
                = plan.root() else { return Err(super::super::freeze("static-input/qualified-use-identity")) };
            if plan.owner() != owner || plan.nodes().first().is_none_or(|node| node.site() != value)
                || plan.nodes().iter().any(|node| !matches!(node.children(), ExpressionChildrenV1::Known(_))) {
                return Err(super::super::freeze("static-input/qualified-use-identity"));
            }
            for (_, node) in plan.nodes_outside_calls() {
                let ExpressionNodeSourceV1::Reference(ResolvedLexicalRefV1::Local(binding)) = node.source()
                    else { continue; };
                if !origins.contains_key(binding) { continue; }
                let site = node.site().clone();
                if self.reads().filter(|(at, reference)| *at == &site
                    && **reference == ResolvedLexicalRefV1::Local(*binding)).count() != 1
                    || !covered.insert((site, *binding)) {
                    return Err(super::super::freeze("static-input/read-use-duplicate-or-foreign"));
                }
            }
        }
        Ok(Some(true))
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn initializers(
        &self,
    ) -> impl Iterator<Item = &ResolvedInitializerRelationV1> {
        self.initializers.values()
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn assignments(
        &self,
    ) -> &BTreeMap<SourceExprSiteV1, ResolvedAssignmentTargetV1> {
        &self.assignments
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn captures(
        &self,
    ) -> &[(OwnedExprSiteV1, BindingRefV1, bool)] {
        &self.captures
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn corroborates_checked_join_read(
        &self,
        read: &crate::mir::resolved_semantics::home_new_prefix::CurrentScalarReadV1,
    ) -> bool {
        read.has_checked_integer_join()
            && self
                .flow
                .as_ref()
                .is_some_and(|flow| read.point_for_original_flow_v1(flow).is_some())
    }

    /// The unannotated formal whose received pair actually reaches this read.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn tagged_entry_at_v1(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<(BindingRefV1, BindingRefV1)> {
        let (binding, entry) = self.flow.as_ref()?.read_entry_origin(site)?;
        let (_, entry) = self.opaque_formal_read(binding, entry)?;
        Some((binding, entry?))
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn opaque_formal_read(
        &self,
        binding: BindingRefV1,
        entry: Option<BindingRefV1>,
    ) -> Option<(BindingRefV1, Option<BindingRefV1>)> {
        let unannotated = |formal| self.parameters.iter().any(|(_, original, kind)| {
            *original == formal && *kind == CallableParameterContractKindV1::OpaqueHandle
        });
        let entry = entry.filter(|formal| unannotated(*formal));
        (entry.is_some() || unannotated(binding)).then_some((binding, entry))
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn has_declared_entry_initializer_v1(&self) -> bool {
        self.initializers.values().any(|initializer| {
            initializer.declared_type_name().is_some()
                && initializer.initializer_site().is_some_and(|site| self.tagged_entry_at_v1(site).is_some())
        })
    }

    pub(super) fn borrowed_root_for_read(
        &self,
        site: &SourceExprSiteV1,
        binding: BindingRefV1,
        follow: impl Fn(&SourceExprSiteV1) -> bool,
    ) -> Result<Option<BindingRefV1>, AliasFlowUnavailable> {
        if self.roots.is_empty() {
            return Ok(None);
        }
        let flow = self.flow.as_ref()
            .filter(|flow| flow.is_complete())
            .ok_or(AliasFlowUnavailable)?;
        let Some(point) = flow.read(site, binding) else {
            return Ok(None);
        };
        let formal = flow.alias_entry_origin(point, |site| {
            self.reads.get(site).copied().filter(|_| follow(site))
        });
        Ok(formal.filter(|formal| self.roots.get(formal) == Some(formal)))
    }

    /// Exact retained initializer and current source flow, not raw read membership.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn initializer_entry_alias_v1(
        &self, initializer: &ResolvedInitializerRelationV1, source_binding: Option<BindingRefV1>,
    ) -> Result<Option<BindingRefV1>, BorrowedFormalUseDraftErrorV1> {
        let reject = || BorrowedFormalUseDraftErrorV1::SourceIdentity;
        if initializer.binding().owner() != self.owner
            || self.initializers.values().filter(|row| *row == initializer).count() != 1 { return Err(reject()); }
        let Some(source_binding) = source_binding else { return Ok(None) };
        let SourceBindingSiteV1::Local { statement, ordinal } = initializer.declaration_site() else { return Err(reject()) };
        let site = crate::mir::resolved_semantics::SourcePathV1::from_node(statement.node())
            .child(crate::mir::resolved_semantics::SourcePathSegmentV1::Initializer(*ordinal)).expr();
        if initializer.initializer_site() != Some(&site)
            || source_binding.owner() != self.owner
            || self.reads.get(&site) != Some(&ResolvedLexicalRefV1::Local(source_binding)) { return Err(reject()); }
        let Ok(Some(formal)) = self.borrowed_root_for_read(&site, source_binding, |_| true) else {
            return Ok(None);
        };
        if initializer.declared_type_name().is_some() || formal == initializer.binding() { return Err(reject()); }
        Ok(Some(formal))
    }
    /// Account only for the original Return read of a fresh local construction.
    /// Constructor arguments remain separate uses; this grants no Home transfer.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn local_construction_return_read_v1(
        &self, root: &crate::mir::normal_callable_semantic_package::ResultOriginWitnessV1,
    ) -> Option<BindingRefV1> {
        use crate::mir::resolved_value_profile::{expression_plan::ExpressionPlanRootV1,
            expression_root::StatementExpressionRoleV1};
        if !matches!(root.step(), crate::mir::normal_callable_semantic_package::ResultWitnessStepV1::LocalConstruction(_)) {
            return None;
        }
        let acquisition = root.construction_site_v1()?;
        let mut plans = self.return_plans.as_deref()?.iter().filter(|plan|
            plan.owner() == self.owner && matches!(plan.root(), ExpressionPlanRootV1::Statement {
                role: StatementExpressionRoleV1::ReturnValue, value, .. } if value == root.site().site()));
        let plan = plans.next()?;
        let crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1::Reference(ResolvedLexicalRefV1::Local(binding))
            = plan.nodes().first()?.source() else { return None; };
        let mut initializers = self.initializers.values().filter(|row| row.binding() == *binding);
        let initializer = initializers.next()?;
        if plans.next().is_some() || initializers.next().is_some() || self.roots.contains_key(binding)
            || binding.owner() != self.owner || plan.nodes().first()?.site() != root.site().site()
            || root.site().owner() != self.owner || acquisition.owner() != self.owner
            || initializer.initializer_site() != Some(acquisition.site())
            || self.reads().filter(|(site, reference)| *site == root.site().site()
                && **reference == ResolvedLexicalRefV1::Local(*binding)).count() != 1 {
            return None;
        }
        let flow = self.flow.as_ref()?;
        let value = flow.read(root.site().site(), *binding)?;
        matches!(flow.origin(value), Some(crate::mir::resolved_semantics::source_value_flow::SourceValueOriginV1::Expression(site))
            if site == acquisition.site()).then_some(*binding)
    }

    /// Corroborate a returned residence through the SAME original alias flow.
    /// Source membership alone cannot turn a replaced/joined value into this Home.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn corroborates_text_residence_return_v1(
        &self, returned: &crate::mir::resolved_semantics::home_new_prefix::TerminalValueReturnV1,
    ) -> bool {
        use crate::mir::resolved_semantics::home_new_prefix::TerminalReturnedSourceV1;
        use crate::mir::resolved_semantics::source_value_flow::SourceValueOriginV1;
        let TerminalReturnedSourceV1::TextResidence { binding, acquisition } = returned.returned()
            else { return false };
        let Some(root) = acquisition.source().nodes().first().map(|node| node.site()) else { return false };
        if returned.owner() != self.owner || binding.owner() != self.owner
            || acquisition.source().owner() != self.owner || !acquisition.owns_root()
            || !acquisition.is_text_residence()
            || self.reads.get(returned.value_site()) != Some(&ResolvedLexicalRefV1::Local(*binding)) { return false; }
        let Some(flow) = &self.flow else { return false };
        flow.read(returned.value_site(), *binding).and_then(|point|
            flow.alias_origin_with_expression_boundary(point,
                |site| self.reads.get(site).copied(),
                |site| site == root))
            .and_then(|origin| flow.origin(origin))
            .is_some_and(|origin| matches!(origin, SourceValueOriginV1::Expression(site) if site == root))
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn lend_read(
        self: &Rc<Self>,
        site: &SourceExprSiteV1,
        binding: BindingRefV1,
        formal: BindingRefV1,
    ) -> Option<OriginalFormalReadLoanV1> {
        if self.reads.get(site) != Some(&ResolvedLexicalRefV1::Local(binding)) {
            return None;
        }
        if !self.roots.contains_key(&formal) {
            return None;
        }
        // Raw membership only. A Join/unknown point stays an obligation for the
        // existing source/current/Loop owner; this loan grants no alias view.
        let point = self.flow.as_ref().and_then(|flow| flow.read(site, binding));
        Some(OriginalFormalReadLoanV1 {
            original: Rc::clone(self),
            site: site.clone(),
            formal,
            point,
        })
    }
}

#[derive(Debug, Clone)]
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call)
struct OriginalFormalReadLoanV1
{
    original: Rc<OriginalFormalUseSourceV1>,
    site: SourceExprSiteV1,
    formal: BindingRefV1,
    point: Option<crate::mir::resolved_semantics::source_value_flow::SourceValueRefV1>,
}
impl PartialEq for OriginalFormalReadLoanV1 {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.original, &other.original)
            && self.site == other.site
            && self.formal == other.formal
            && self.point == other.point
    }
}
impl Eq for OriginalFormalReadLoanV1 {}
impl OriginalFormalReadLoanV1 {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn matches_contract(
        &self,
        contract: &OwnedCallableParameterContractDeclarationV1,
    ) -> bool {
        self.original.matches_contract(contract)
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn matches(
        &self,
        site: &SourceExprSiteV1,
        binding: BindingRefV1,
        formal: BindingRefV1,
    ) -> bool {
        self.formal == formal
            && &self.site == site
            && self.original.reads.get(site) == Some(&ResolvedLexicalRefV1::Local(binding))
    }
}
