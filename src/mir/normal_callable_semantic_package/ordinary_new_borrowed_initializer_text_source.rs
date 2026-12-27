//! Original finite entry reads. Source proof only; current state is separate.
use super::super::super::borrowed_formal_source::{SourceValueAlternativeV1, SourceValueSumV1};
use super::*;
use crate::mir::callable_parameter_contract::CallableParameterDeclarationModeV1;
use crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1;
use crate::mir::normal_callable_semantic_package::BorrowedFormalEntryReadRequirementV1;
use crate::mir::resolved_semantics::source_value_flow::{
    SourceValueRefV1, VerifiedSourceValueFlowV1,
};
use crate::mir::resolved_semantics::{ResolvedLexicalRefV1, SourceExprSiteV1};
use crate::mir::resolved_value_profile::expression_plan::{
    ExpressionPlanRootV1, ExpressionSourcePlanV1,
};

#[derive(Debug, Clone)]
pub(crate) struct FiniteEntryReadV1 {
    requirement: BorrowedFormalEntryReadRequirementV1,
    sum: Rc<SourceValueSumV1>,
    flow: std::sync::Arc<VerifiedSourceValueFlowV1>,
    value: SourceValueRefV1,
    null_compare: Option<OwnedExprSiteV1>,
    tagged_string_add: bool,
}
impl PartialEq for FiniteEntryReadV1 {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.sum, &other.sum)
            && std::sync::Arc::ptr_eq(&self.flow, &other.flow)
            && self.value == other.value
            && self.null_compare == other.null_compare
            && self.tagged_string_add == other.tagged_string_add
            && self.requirement == other.requirement
            && Rc::ptr_eq(
                self.requirement.source_plan(),
                other.requirement.source_plan(),
            )
    }
}
impl Eq for FiniteEntryReadV1 {}
impl FiniteEntryReadV1 {
    pub(crate) fn requirement(&self) -> &BorrowedFormalEntryReadRequirementV1 {
        &self.requirement
    }
    pub(crate) fn null_compare_v1(&self) -> Option<&OwnedExprSiteV1> {
        self.null_compare.as_ref()
    }
    pub(crate) fn signed_only(&self) -> bool {
        self.sum.signed_only()
    }
    pub(in crate::mir) fn corroborates_finite_domain_v1(
        &self,
        domain: &Rc<SourceValueSumV1>,
    ) -> bool {
        Rc::ptr_eq(&self.sum, domain)
            && self
                .flow
                .read(self.requirement.read(), self.requirement.binding())
                == Some(self.value)
    }
    /// Finite original alternatives for this source read, not a runtime
    /// carrier. Null removal requires the SAME covered branch/entry proof.
    pub(crate) fn leaf_class(
        &self,
        exclusion: Option<&crate::mir::resolved_semantics::home_new_prefix::SourceNullExclusionV1>,
    ) -> Option<crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1>
    {
        use crate::mir::resolved_value_profile::{
            expression_class::ExpressionValueClassV1 as Class,
            expression_projection::ExpressionLeafClassV1 as Leaf,
        };
        // The raw guard observes only the tag. It proves no typed value or
        // non-null branch fact and cannot consume a null-exclusion loan.
        if self.null_compare.is_some() {
            return exclusion.is_none().then_some(Leaf::Value(Class::Opaque));
        }
        let mut classes = Vec::new();
        for alternative in self.sum.alternatives() {
            match alternative {
                SourceValueAlternativeV1::Text => classes.push(Class::String),
                SourceValueAlternativeV1::SignedI64 => classes.push(Class::I64),
                SourceValueAlternativeV1::Bool => classes.push(Class::Bool),
                SourceValueAlternativeV1::Null
                    if exclusion.is_some_and(|proof| {
                        proof.same_entry(&self.flow, self.requirement.formal().1)
                    }) => {}
                _ => return None,
            }
        }
        Leaf::from_classes(classes)
    }

    /// Resolve the physical read for the RHS of the original String Add.
    /// The same finite, caller-proved domain remains attached to the read.
    /// Exact Text retains its existing descriptor view.
    pub(crate) fn select_tagged_string_add_operand_v1(
        &mut self,
        exclusion: Option<&crate::mir::resolved_semantics::home_new_prefix::SourceNullExclusionV1>,
    ) {
        use crate::mir::resolved_value_profile::{
            expression_class::ExpressionValueClassV1 as Class,
            expression_projection::ExpressionLeafClassV1 as Leaf,
        };
        self.tagged_string_add = self.null_compare.is_none()
            && self.sum.finite_input()
            && self.requirement.source_plan().string_add_rhs_v1(self.requirement.read()).is_some()
            && self.leaf_class(exclusion) != Some(Leaf::Value(Class::String));
    }

    pub(crate) fn uses_tagged_string_add_operand_v1(&self) -> bool {
        self.tagged_string_add
    }

    pub(crate) fn execution_leaf_class_v1(
        &self,
        exclusion: Option<&crate::mir::resolved_semantics::home_new_prefix::SourceNullExclusionV1>,
    ) -> Option<crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1> {
        use crate::mir::resolved_value_profile::{
            expression_class::ExpressionValueClassV1 as Class,
            expression_projection::ExpressionLeafClassV1 as Leaf,
        };
        if self.uses_tagged_string_add_operand_v1() {
            Some(Leaf::Value(Class::Dynamic))
        } else {
            self.leaf_class(exclusion)
        }
    }

    /// Keep a multi-class finite formal tagged when every non-null case is
    /// exactly String or signed I64. Its consumers still need an operation
    /// envelope before this source class can execute.
    pub(crate) fn tagged_string_integer_only_v1(
        &self,
        exclusion: Option<&crate::mir::resolved_semantics::home_new_prefix::SourceNullExclusionV1>,
    ) -> bool {
        use crate::mir::resolved_value_profile::{
            expression_class::ExpressionValueClassV1 as Class,
            expression_projection::ExpressionLeafClassV1 as Leaf,
        };
        matches!(self.leaf_class(exclusion), Some(Leaf::Values(classes))
            if classes.iter().all(|class| matches!(class, Class::I64 | Class::String)))
    }
}

/// The current value of one borrowed formal at one source read: declaration,
/// ordinal, reaching definition and lifetime. It derives no class from `Other`
/// or physical MIR type and says nothing about which kinds can arrive; a
/// consumer that acquires the value proves that separately.
#[derive(Debug, Clone)]
pub(crate) struct DynamicEntryReadV1 {
    requirement: super::BorrowedFormalEntryReadRequirementV1,
    flow: std::sync::Arc<VerifiedSourceValueFlowV1>,
    value: SourceValueRefV1,
    integer_order: Option<crate::mir::resolved_semantics::borrowed_integer_comparison::BorrowedIntegerComparisonSourceV1>,
    materialized_return: bool,
}
impl PartialEq for DynamicEntryReadV1 {
    fn eq(&self, other: &Self) -> bool {
        self.requirement == other.requirement
            && Rc::ptr_eq(
                self.requirement.source_plan(),
                other.requirement.source_plan(),
            )
            && std::sync::Arc::ptr_eq(&self.flow, &other.flow)
            && self.value == other.value
            && self.integer_order == other.integer_order
            && self.materialized_return == other.materialized_return
    }
}
impl Eq for DynamicEntryReadV1 {}
impl DynamicEntryReadV1 {
    /// This read is the whole Return value, acquired into an owned carrier.
    pub(crate) fn materializes_return_v1(&self) -> bool {
        self.materialized_return
    }
    pub(crate) fn integer_order(&self) -> Option<&crate::mir::resolved_semantics::borrowed_integer_comparison::BorrowedIntegerComparisonSourceV1> {
        self.integer_order.as_ref()
    }
    pub(crate) fn requirement(&self) -> &super::BorrowedFormalEntryReadRequirementV1 {
        &self.requirement
    }
    pub(crate) fn leaf_class(
        &self,
    ) -> crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1 {
        crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1::Value(
            crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::Dynamic,
        )
    }
    pub(in crate::mir) fn corroborates_original_read_v1(&self) -> bool {
        self.flow
            .read(self.requirement.read(), self.requirement.binding())
            == Some(self.value)
    }
}

// Read lenders check the same declaration; an opaque Dynamic read never
// acquires a typed Text view.
fn borrowed_entry_contract_v1<'a>(
    contracts: &'a crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    owner: FunctionOwnerIdV1,
    root: BindingRefV1,
    text_allowed: bool,
) -> Result<Option<&'a OwnedCallableParameterContractDeclarationV1>, ()> {
    let contract = contracts.unique_for_owner(owner, || (), || (),
    )?;
    Ok(contract
        .parameters
        .iter()
        .any(|parameter| {
            parameter.binding == root
                && (parameter.kind == CallableParameterContractKindV1::OpaqueHandle
                    || text_allowed && parameter.kind.is_exact_text_v1()
                        && contract.borrows_ordinary_input_v1(parameter))
        })
        .then_some(contract))
}

/// The original declaration-rooted read both entry lenders share: `plan` is
/// the SAME original expression at this site and the read traces to `root`.
fn original_entry_read_origin_v1(
    input: ResolvedOwnerLoweringInputV1<'_>,
    site: &OwnedExprSiteV1,
    plan: &Rc<ExpressionSourcePlanV1>,
    read: &SourceExprSiteV1,
    binding: BindingRefV1,
    root: BindingRefV1,
    reject: impl Fn() -> String + Copy,
) -> Result<Option<(std::sync::Arc<VerifiedSourceValueFlowV1>, SourceValueRefV1)>, String> {
    let original_root = match plan.root() {
        ExpressionPlanRootV1::LocalInitializer { initializer, .. } =>
            initializer.initializer_site() == Some(site.site())
                && input.core().expression_source().initializers().filter(|row| *row == initializer).count() == 1,
        ExpressionPlanRootV1::Statement { statement, role: crate::mir::resolved_value_profile::expression_root::StatementExpressionRoleV1::ReturnValue, value } => {
            let ledger = input.forest().callable_source_ledger(input.owner()).map_err(|_| reject())?;
            let original = crate::mir::resolved_value_profile::expression_plan::statement_expression_source_plan_v1(
                &ledger, input.body_shape().ok_or_else(reject)?, statement).map_err(|_| reject())?;
            value == site.site() && original.as_deref() == Some(plan.as_ref())
        }
        ExpressionPlanRootV1::CallArgument { call, ordinal, .. } => {
            let original = crate::mir::resolved_value_profile::expression_plan::call_argument_expression_source_plan_v1(
                input, call, *ordinal).map_err(|_| reject())?;
            call.site() == site.site() && original.as_ref() == plan.as_ref()
        }
        ExpressionPlanRootV1::NewArgument { construction, ordinal, .. } => {
            let original = crate::mir::resolved_value_profile::expression_plan::new_argument_expression_source_plan_v1(
                input, site, *ordinal).map_err(|_| reject())?;
            construction.site() == site.site() && original.as_ref() == plan.as_ref()
        }
        ExpressionPlanRootV1::Assignment { assignment } => {
            let ledger = input.forest().callable_source_ledger(input.owner()).map_err(|_| reject())?;
            let original = crate::mir::resolved_value_profile::expression_plan::assignment_expression_source_plan_v1(
                &ledger, input.body_shape().ok_or_else(reject)?, assignment).map_err(|_| reject())?;
            assignment.value_site() == site.site() && original.as_ref() == plan.as_ref()
        }
        ExpressionPlanRootV1::IfCondition { statement, condition, .. } => {
            let original = crate::mir::resolved_value_profile::expression_plan::condition_expression_source_plan_v1(
                input, statement).map_err(|_| reject())?;
            condition == site.site() && original.as_ref() == plan.as_ref()
        }
        ExpressionPlanRootV1::LoopCondition { statement, condition, .. } => {
            let original = crate::mir::resolved_value_profile::expression_plan::loop_condition_expression_source_plan_v1(
                input, statement).map_err(|_| reject())?;
            condition == site.site() && original.as_ref() == plan.as_ref()
        }
        _ => false,
    };
    if input.owner() != plan.owner()
        || site.owner() != input.owner()
        || !original_root
        || root.owner() != input.owner()
        || binding.owner() != input.owner()
    {
        return Err(reject());
    }
    Ok(input
        .core()
        .entry_read_origin(read, binding)
        .map_err(|()| reject())?
        .filter(|(_, _, origin)| *origin == root)
        .map(|(flow, value, _)| (flow, value)))
}

pub(in crate::mir::normal_callable_semantic_package) fn lend_dynamic_entry_read_v1(
    input: ResolvedOwnerLoweringInputV1<'_>,
    prepared: &PreparedBorrowedFormalIngressV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    site: &OwnedExprSiteV1,
    plan: &Rc<ExpressionSourcePlanV1>,
    read: &SourceExprSiteV1,
    binding: BindingRefV1,
    root: BindingRefV1,
    integer_order: Option<&crate::mir::resolved_semantics::borrowed_integer_comparison::BorrowedIntegerComparisonSourceV1>,
) -> Result<Option<DynamicEntryReadV1>, String> {
    let reject = || freeze("borrowed-formal-entry/dynamic-source-identity");
    use crate::mir::resolved_semantics::borrowed_integer_comparison::{
        dynamic_scalar_comparison_demand_v1, scalar_comparison_class_v1,
    };
    if integer_order.is_some_and(|proof| !proof.matches_order_read(plan, read, root)) {
        return Err(reject());
    }
    let provider = prepared.dynamic_provider_owners.contains(&input.owner());
    let scalar_equality = !provider && dynamic_scalar_comparison_demand_v1(input, read, true, |other| {
        scalar_comparison_class_v1(input, other)
    });
    match plan.root() {
        ExpressionPlanRootV1::LocalInitializer { .. } | ExpressionPlanRootV1::CallArgument { .. } => {}
        ExpressionPlanRootV1::IfCondition { .. } => {
            if !provider && !scalar_equality && integer_order.is_none()
                && plan.string_add_rhs_v1(read).is_none()
                && !plan.nodes().iter().position(|node| node.site() == read).is_some_and(|node|
                    plan.boolean_context_node_v1(node) || plan.compares_with_proven_text_v1(node, |other|
                        matches!(input.core().expression_source().literal(other),
                            Some(crate::mir::resolved_semantics::ResolvedLiteralSourceV1::String(_)))))
            {
                return Ok(None);
            }
        }
        _ => return Err(reject()),
    }
    let Some((flow, value)) =
        original_entry_read_origin_v1(input, site, plan, read, binding, root, reject)?
    else {
        return Ok(None);
    };
    let Some(contract) =
        borrowed_entry_contract_v1(contracts, input.owner(), root, false).map_err(|()| reject())?
    else {
        return Ok(None);
    };
    // An instance body can retain its source reads and exits before it has a
    // caller. Static entry and an executable argument need either an original
    // ingress observation or a declaration that owns the entry with no call
    // (or an independently selected Dynamic provider).
    let requires_ingress = plan.root().call_argument().is_some()
        || contract.mode == CallableParameterDeclarationModeV1::StaticBoxMethod;
    if requires_ingress && !provider && (!prepared.source_incoming.has_original_call_to_v1(input.owner())
        && !prepared.declaration_only_entry_v1(input.owner())?
        || matches!(plan.root(), ExpressionPlanRootV1::IfCondition { .. })
            && prepared.only_unentered_callers_v1(input.owner(), &mut std::collections::BTreeSet::new())?)
    {
        return Ok(None);
    }
    let original = prepared.original_formal_read_v1(input.owner(), read, binding, root)?;
    let requirement =
        super::super::super::borrowed_formal_entry::issue_formal_entry_read_requirement_v1(
            contracts, plan, read, binding, root, original,
        )?;
    Ok(Some(DynamicEntryReadV1 {
        requirement,
        flow,
        value,
        integer_order: integer_order.cloned(),
        materialized_return: false,
    }))
}

/// The current value a `return x` acquires. Only the reach gate below asks
/// which kinds arrive; the read itself is the declaration's own evidence.
pub(in crate::mir::normal_callable_semantic_package) fn lend_return_entry_read_v1(
    input: ResolvedOwnerLoweringInputV1<'_>,
    prepared: &PreparedBorrowedFormalIngressV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    site: &OwnedExprSiteV1,
    plan: &Rc<ExpressionSourcePlanV1>,
    read: &SourceExprSiteV1,
    binding: BindingRefV1,
    root: BindingRefV1,
) -> Result<Option<DynamicEntryReadV1>, String> {
    let reject = || freeze("borrowed-text-entry/initializer-source-identity");
    let ExpressionPlanRootV1::Statement {
        statement,
        role: crate::mir::resolved_value_profile::expression_root::StatementExpressionRoleV1::ReturnValue,
        value: returned,
    } = plan.root() else {
        return Ok(None);
    };
    if returned != read || input.planned_carrier_return_v1(statement)
        != Some(crate::mir::callable_result_representation::NormalReturnValueV1::Borrowed)
    {
        return Ok(None);
    }
    let Some((flow, value)) =
        original_entry_read_origin_v1(input, site, plan, read, binding, root, reject)?
    else {
        return Ok(None);
    };
    if borrowed_entry_contract_v1(contracts, input.owner(), root, true).map_err(|()| reject())?.is_none() {
        return Ok(None);
    }
    // An acquisition keeps every finite alternative and asks only about the
    // argument it reads, like the finite read below.
    if prepared.lend_finite_input_sum_v1(root).is_none() {
        return Ok(None);
    }
    let requirement =
        super::super::super::borrowed_formal_entry::issue_text_entry_read_requirement_v1(
            contracts,
            plan,
            read,
            binding,
            root,
            prepared.original_formal_read_v1(input.owner(), read, binding, root)?,
        )?;
    Ok((requirement.node() == 0).then_some(DynamicEntryReadV1 {
        requirement,
        flow,
        value,
        integer_order: None,
        materialized_return: true,
    }))
}

pub(in crate::mir::normal_callable_semantic_package) fn lend_finite_entry_read_v1(
    input: ResolvedOwnerLoweringInputV1<'_>,
    prepared: &PreparedBorrowedFormalIngressV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    site: &OwnedExprSiteV1,
    plan: &Rc<ExpressionSourcePlanV1>,
    read: &SourceExprSiteV1,
    binding: BindingRefV1,
    root: BindingRefV1,
) -> Result<Option<FiniteEntryReadV1>, String> {
    let reject = || freeze("borrowed-text-entry/initializer-source-identity");
    let Some((flow, value)) =
        original_entry_read_origin_v1(input, site, plan, read, binding, root, reject)?
    else {
        return Ok(None);
    };
    // A source read must name a member of the same original entry contract as
    // its physical consumer. This grants no domain or completed actuals.
    if borrowed_entry_contract_v1(contracts, input.owner(), root, true).map_err(|()| reject())?.is_none() {
        return Ok(None);
    }
    // The read asks only about the argument it reads. Whether every formal has
    // a set stays with the entry structure that owns the whole declaration.
    let Some(sum) = prepared.lend_finite_input_sum_v1(root) else {
        return Ok(None);
    };
    let requirement =
        super::super::super::borrowed_formal_entry::issue_text_entry_read_requirement_v1(
            contracts,
            plan,
            read,
            binding,
            root,
            prepared.original_formal_read_v1(input.owner(), read, binding, root)?,
        )?;
    let null_compare = if matches!(plan.root(), ExpressionPlanRootV1::IfCondition { .. }) {
        use super::super::super::borrowed_formal_uses::{
            null_compare_operand_within_v1, BorrowedFormalUseDraftKindV1,
        };
        // The verified condition plan owns nested reach. No whole-If guard
        // or non-null fact is published from this local comparison.
        match null_compare_operand_within_v1(input, read, |binary| {
            plan.nodes_outside_calls().any(|(_, node)| node.site() == binary)
        }).map_err(|_| reject())? {
            Some(BorrowedFormalUseDraftKindV1::NullCompareOperand { binary }) => Some(binary),
            _ => None,
        }
    } else {
        None
    };
    Ok(Some(FiniteEntryReadV1 {
        requirement,
        sum,
        flow,
        value,
        null_compare,
        tagged_string_add: false,
    }))
}

impl PreparedBorrowedFormalIngressV1 {
    /// Consumer demand follows the original reaching definitions, never producer classes.
    pub(in crate::mir::normal_callable_semantic_package) fn shared_initializer_demand_v1(
        &self,
        input: ResolvedOwnerLoweringInputV1<'_>,
    ) -> Option<std::collections::BTreeSet<SourceExprSiteV1>> {
        use crate::mir::resolved_semantics::source_value_flow::SourceValueOriginV1;
        use crate::mir::resolved_value_profile::{
            expression_plan::{ExpressionNodeSourceV1 as Node, local_expression_source_plan_v1,
                assignment_expression_source_plan_v1, statement_expression_source_plan_v1},
            expression_class::ExpressionValueClassV1 as Class,
            expression_projection::{project_expression_class_v1, ExpressionLeafClassV1 as Leaf},
        };
        let mut required = std::collections::BTreeSet::new();
        let Some(shape) = input.body_shape() else { return Some(required); };
        let ledger = input.forest().callable_source_ledger(input.owner()).ok()?;
        let Some(flow) = input.core().expression_source().value_flow() else { return Some(required); };
        let queue_reads = |plan: &ExpressionSourcePlanV1, pending: &mut Vec<SourceValueRefV1>| -> Option<()> {
            for (_, node) in plan.nodes_outside_calls() {
                if let Node::Reference(ResolvedLexicalRefV1::Local(binding)) = node.source() {
                    pending.push(flow.read(node.site(), *binding)?);
                }
            }
            Some(())
        };
        let mut pending = Vec::new();
        for statement in shape.statements() {
            if !matches!(statement, crate::mir::resolved_semantics::BodyStatementShapeV1::Return { value: Some(_), .. }) { continue; }
            let Ok(Some(plan)) = statement_expression_source_plan_v1(&ledger, shape, statement.site()) else { continue; };
            if matches!(plan.nodes().first().map(|node| node.source()), Some(Node::Literal(_) | Node::Reference(_))) { continue; }
            if project_expression_class_v1(&plan, |index| {
                let node = &plan.nodes()[index];
                match node.source() {
                    Node::Reference(ResolvedLexicalRefV1::Local(binding)) if self.lend_original_read_sum_v1(flow, node.site(), *binding).is_some_and(|sum| sum.signed_only()) => Leaf::Value(Class::I64),
                    _ => Leaf::Unresolved,
                }
            }) == Some(Class::I64) { queue_reads(&plan, &mut pending)?; }
        }
        if pending.is_empty() { return Some(required); }
        let mut plans = std::collections::BTreeMap::new();
        for initializer in input.core().expression_source().initializers() {
            if let Ok(plan) = local_expression_source_plan_v1(&ledger, Some(shape), initializer) {
                if let Some(site) = plan.root().expression_site() { plans.insert(site.clone(), plan); }
            }
        }
        for assignment in shape.assignment_sources() {
            if let Ok(plan) = assignment_expression_source_plan_v1(&ledger, shape, assignment) {
                if let Some(site) = plan.root().expression_site() { plans.insert(site.clone(), plan); }
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        while let Some(value) = pending.pop() {
            if !seen.insert(value) { continue; }
            match flow.origin(value)? {
                SourceValueOriginV1::Entry(_) => {},
                SourceValueOriginV1::Join { incoming, .. } => pending.extend(incoming.iter().map(|(_, value)| *value)),
                SourceValueOriginV1::Expression(site) => {
                    required.insert(site.clone());
                    queue_reads(plans.get(site)?, &mut pending)?;
                }
                SourceValueOriginV1::Unknown => return None,
            }
        }
        Some(required)
    }

    /// Select the existing Home walk for original initializer/Return value demands.
    /// This is a source demand only; the qualifier still proves the whole root,
    /// current state and acquisition. Call-owned inputs are not parent leaves.
    pub(in crate::mir::normal_callable_semantic_package) fn requires_expression_walk_v1(
        &self,
        input: ResolvedOwnerLoweringInputV1<'_>,
        batch: &crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticBatchV1,
        contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
        is_artifact_root: bool,
    ) -> bool {
        use crate::mir::resolved_value_profile::expression_plan::{
            local_expression_source_plan_v1, ExpressionNodeSourceV1 as Node,
        };
        let Ok(ledger) = input.forest().callable_source_ledger(input.owner()) else {
            return false;
        };
        input
            .core()
            .expression_source()
            .initializers()
            .any(|initializer| {
                if initializer.initializer_site().is_some_and(|site| {
                    matches!(
                        input.core().expression_source().literal(site),
                        Some(crate::mir::resolved_semantics::ResolvedLiteralSourceV1::String(_))
                    )
                }) {
                    return true;
                }
                let Ok(plan) =
                    local_expression_source_plan_v1(&ledger, input.body_shape(), initializer)
                else {
                    return false;
                };
                if let Some(Node::Reference(ResolvedLexicalRefV1::Local(binding))) =
                    plan.nodes().first().map(|node| node.source())
                {
                    if let Some(flow) = input.core().expression_source().value_flow() {
                        if let Some(root) =
                            flow.read(plan.nodes()[0].site(), *binding)
                                .and_then(|value| {
                                    flow.alias_entry_origin(value, |site| {
                                        input.core().variable_ref(site)
                                    })
                                })
                        {
                            if self
                                .source_value_sum_v1(root)
                                .is_some_and(|sum| sum.signed_only())
                            {
                                return true;
                            }
                        }
                    }
                }
                self.requires_text_expression_plan_v1(input, &plan)
            })
            || input.body_shape().is_some_and(|shape| {
                shape.statements().iter().any(|statement| {
                    if !matches!(statement, crate::mir::resolved_semantics::BodyStatementShapeV1::Return { value: Some(_), .. }) {
                        return false;
                    }
                    let Ok(Some(plan)) = crate::mir::resolved_value_profile::expression_plan::statement_expression_source_plan_v1(
                        &ledger, shape, statement.site()) else { return false };
                    if self.requires_static_forwarding_return_walk_v1(input, batch, &plan, contracts) {
                        return true;
                    }
                    if is_artifact_root && self.requires_text_expression_plan_v1(input, &plan) {
                        return true;
                    }
                    // A computation over signed formals is evaluated in any owner,
                    // as the same computation in a Local initializer is.
                    if !is_artifact_root && !matches!(plan.nodes().first().map(|node| node.source()), Some(Node::Binary(_))) {
                        return false;
                    }
                    let Some(flow) = input.core().expression_source().value_flow() else {
                        return false;
                    };
                    use crate::mir::resolved_value_profile::{
                        expression_class::ExpressionValueClassV1 as Class,
                        expression_projection::{project_expression_class_v1, ExpressionLeafClassV1 as Leaf},
                    };
                    if matches!(plan.nodes().first().map(|node| node.source()), Some(Node::Literal(_))) {
                        return false;
                    }
                    project_expression_class_v1(&plan, |index| {
                        let node = &plan.nodes()[index];
                        match node.source() {
                            // Outside the artifact root no read point is solved
                            // for a Return operand; its entry formal answers.
                            Node::Reference(ResolvedLexicalRefV1::Local(binding))
                                if self.lend_original_read_sum_v1(flow, node.site(), *binding)
                                    .or_else(|| flow.read(node.site(), *binding)
                                        .filter(|_| !is_artifact_root)
                                        .and_then(|value| flow.alias_entry_origin(value, |site| input.core().variable_ref(site)))
                                        .and_then(|root| self.source_value_sum_v1(root)))
                                    .is_some_and(|sum| sum.signed_only()) => Leaf::Value(Class::I64),
                            _ => Leaf::Unresolved,
                        }
                    }) == Some(Class::I64)
                })
            })
    }

    /// Original ReturnValue demand selects the same Home walk as Text locals.
    /// Selection issues no completion, result class or execution permission.
    pub(in crate::mir::normal_callable_semantic_package) fn requires_text_return_walk_v1(
        &self,
        input: ResolvedOwnerLoweringInputV1<'_>,
        results: &crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::BorrowedResultCohortV1,
        completed: Option<(
            &crate::mir::normal_callable_semantic_package::selected_mapping::VerifiedSelectedCallableBatchMapV1,
            &crate::mir::normal_callable_semantic_package::result_contract::VerifiedCallableResultContractBuilderV1,
        )>,
    ) -> bool {
        // A new lifecycle Return needs an original consumer. Passive generated
        // methods and self-recursive-only unused helpers keep their prior lane.
        if !self
            .source_incoming
            .source_rows_v1()
            .any(|row| row.callee == input.owner() && row.call.owner() != input.owner())
        {
            return false;
        }
        if results.original_return_source_v1(&input.owner()).is_ok_and(|row|
            row.is_some_and(|original| original.is_text_return_v1(self))) {
            return true;
        }
        let Some(shape) = input.body_shape() else {
            return false;
        };
        let Ok(ledger) = input.forest().callable_source_ledger(input.owner()) else {
            return false;
        };
        shape.statements().iter().any(|statement| {
            if !matches!(statement, crate::mir::resolved_semantics::BodyStatementShapeV1::Return { value: Some(_), .. }) { return false; }
            let Ok(Some(plan)) = crate::mir::resolved_value_profile::expression_plan::statement_expression_source_plan_v1(
                &ledger, shape, statement.site()) else { return false };
            matches!(plan.nodes().first().map(|node| node.source()),
                Some(crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1::Literal(
                    crate::mir::resolved_semantics::ResolvedLiteralSourceV1::String(_))))
                || self.requires_text_expression_plan_v1(input, &plan)
                || input.has_unannotated_result_v1() && completed.zip(plan.nodes().first()).is_some_and(|((selected, completed), root)| {
                    let site = OwnedExprSiteV1::new(input.owner(), root.site().clone());
                    super::static_source::original_static_source_v1(self, &site)
                        .ok().flatten()
                        .filter(|source| source.is_return_root_v1(&plan))
                        .and_then(|source| completed.completed_static_lifecycle_class_v1(selected, source))
                        .is_some_and(crate::mir::resolved_semantics::home_new_prefix::LocalCallResultClassV1::is_carrier)
                })
        })
    }

    fn requires_text_expression_plan_v1(
        &self,
        input: ResolvedOwnerLoweringInputV1<'_>,
        plan: &ExpressionSourcePlanV1,
    ) -> bool {
        use crate::mir::resolved_semantics::ResolvedBinaryOperatorV1;
        use crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1 as Node;
        if plan.nodes().iter().any(|node| {
            matches!(node.source(), Node::MethodCall)
                && (self
                    .ordinary_core_source_v1(&OwnedExprSiteV1::new(
                        input.owner(),
                        node.site().clone(),
                    ))
                    .is_some()
                    || input
                        .core()
                        .method_call_source_v1(node.site())
                        .is_some_and(|method| {
                            super::ordinary_text_argument_source_v1(
                                self,
                                &OwnedExprSiteV1::new(input.owner(), node.site().clone()),
                                method,
                            )
                            .map_or(true, |source| source.is_some())
                        }))
        }) {
            return true;
        }
        if !plan
            .nodes()
            .first()
            .and_then(|node| input.core().expression_source().binary(node.site()))
            .is_some_and(|binary| binary.operator() == ResolvedBinaryOperatorV1::Add)
        {
            return false;
        }
        let required = plan
            .nodes_outside_calls()
            .any(|(_, leaf)| match leaf.source() {
                Node::Literal(crate::mir::resolved_semantics::ResolvedLiteralSourceV1::String(
                    _,
                )) => true,
                Node::Reference(ResolvedLexicalRefV1::Local(binding)) => {
                    let Some(flow) = input.core().expression_source().value_flow() else {
                        return false;
                    };
                    let Some(value) = flow.read(leaf.site(), *binding) else {
                        return false;
                    };
                    let Some(root) =
                        flow.alias_entry_origin(value, |site| input.core().variable_ref(site))
                    else {
                        return false;
                    };
                    self.source_value_sum_v1(root).is_some_and(|sum| {
                        sum.alternatives().len() == 1
                            && sum.alternatives().contains(&SourceValueAlternativeV1::Text)
                    })
                }
                _ => false,
            });
        required
    }
}
