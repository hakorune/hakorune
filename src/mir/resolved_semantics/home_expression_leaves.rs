//! Shared leaf qualification of one original whole-expression source plan.
//! Calls own their exact receiver/actual subtrees; fields remain batch obligations.
use super::super::{
    LocalCallObservationV1, LocalCallResultClassV1, OwnedExprSiteV1, SourceExprSiteV1,
};
use super::*;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
use crate::mir::resolved_value_profile::{
    expression_class::ExpressionValueClassV1 as Class,
    expression_projection::{project_expression_nodes_v1, ExpressionLeafClassV1 as Leaf},
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::mir::resolved_semantics::home_new_prefix) enum ExpressionLeafProfileV1 {
    Print,
    CheckedScalarDestination,
    BoolCondition,
    Argument,
    LocalInitializer,
    BindingRebind,
}

impl ExpressionLeafProfileV1 {
    /// Current implementation coverage only: the common issuer still proves
    /// the exact operand/domain law. No language ban or NoFault permission.
    pub(super) fn covers_comparison_node_v1(self, node: usize) -> bool {
        self == Self::BoolCondition
            || node == 0 && matches!(self, Self::Print | Self::LocalInitializer)
    }
    /// Limits of the current source representation, never an arithmetic law.
    pub(super) fn covers_arithmetic_domains_v1(
        self,
        exact_integer_operands: bool,
        owned_result_add: bool,
    ) -> bool {
        self != Self::BoolCondition || exact_integer_operands || owned_result_add
    }
    /// A condition evaluates an I64 operation node wherever it sits; a
    /// divisor is proven positive by the operation's own issuer.
    pub(super) fn covers_scalar_arithmetic_v1(
        self,
        integer_root: bool,
        integer_node: bool,
    ) -> bool {
        if matches!(self, Self::BoolCondition | Self::LocalInitializer) {
            integer_node
        } else {
            integer_root
        }
    }
    pub(super) fn covers_short_circuit_v1(self) -> bool {
        self == Self::BoolCondition
    }
    pub(super) fn covers_nullable_comparison_v1(self) -> bool {
        self == Self::BoolCondition
    }
    pub(super) fn uses_postorder_reference_queries_v1(self) -> bool {
        self == Self::BoolCondition
    }
    /// Value destinations materialize field Text as an owned copy; borrowed
    /// argument/rebind/condition leaves keep their existing read obligation.
    pub(super) fn materializes_text_fields_v1(&self) -> bool {
        matches!(
            self,
            ExpressionLeafProfileV1::Print | ExpressionLeafProfileV1::LocalInitializer
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ExpressionCallSourceV1 {
    Ordinary(LocalCallObservationV1),
    Core(crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1),
}

pub(super) struct QualifiedExpressionLeavesV1 {
    pub(super) cores:
        BTreeMap<usize, crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1>,
    pub(super) classes: Vec<Leaf>,
    pub(super) calls: BTreeMap<usize, LocalCallObservationV1>,
    pub(super) fields: Vec<LocalFieldReadRequestV1>,
    pub(super) transferred: BTreeSet<usize>,
    pub(super) references: BTreeMap<
        usize,
        (
            crate::mir::resolved_semantics::BindingRefV1,
            super::super::SourceScalarKind,
        ),
    >,
}

/// Invocation-local scope from the sole original Call/Core classification.
/// Consumed by leaf completion; no independent source, Home or physical grant.
pub(crate) struct PreparedExpressionCallsV1 {
    source: Rc<ExpressionSourcePlanV1>,
    profile: ExpressionLeafProfileV1,
    leaves: Vec<Leaf>,
    calls: BTreeMap<usize, LocalCallObservationV1>,
    cores:
        BTreeMap<usize, crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1>,
    transferred: BTreeSet<usize>,
    prior_homes: Box<[LiveHomeV1]>,
}

impl PreparedExpressionCallsV1 {
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn source(
        &self,
    ) -> &Rc<ExpressionSourcePlanV1> {
        &self.source
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn prior_homes(&self) -> &[LiveHomeV1] {
        &self.prior_homes
    }
    /// Snapshot implementation coverage; it grants no source or effect proof.
    pub(super) fn operation_coverage_v1(&self) -> ExpressionLeafProfileV1 {
        self.profile
    }
    pub(super) fn transfers_node_v1(&self, node: usize) -> bool {
        self.transferred.contains(&node)
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn is_local_initializer(&self) -> bool {
        self.profile == ExpressionLeafProfileV1::LocalInitializer
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn is_binding_rebind(&self) -> bool {
        self.profile == ExpressionLeafProfileV1::BindingRebind
    }
    pub(super) fn accepts_nullable_reference_v1(&self, source: &super::super::NullableResultReferenceV1) -> bool {
        self.is_bool_condition() || self.is_binding_rebind()
            && matches!(source, super::super::NullableResultReferenceV1::DeclaredFrom(_))
    }
    pub(super) fn is_bool_condition(&self) -> bool {
        self.profile == ExpressionLeafProfileV1::BoolCondition
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn has_owned_text_call(&self) -> bool {
        self.calls.values().any(|call| matches!(call.result_source(), Some(super::super::LocalCallResultSourceV1::Ordinary(loan)) if loan.result() == super::super::LocalCallResultClassV1::Text))
    }
    /// An original Static exact-i64 call stands in this expression as a value.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn has_static_i64_call(&self) -> bool {
        self.calls.values().any(|call| matches!(call.result_source(), Some(super::super::LocalCallResultSourceV1::Ordinary(loan))
            if loan.static_source().is_some() && loan.result() == super::super::LocalCallResultClassV1::I64))
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn has_dynamic_invocation_call(
        &self,
    ) -> bool {
        self.calls
            .values()
            .any(|call| call.dynamic_invocation_result_lifecycle_v1().is_some())
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn has_core(&self) -> bool {
        !self.cores.is_empty()
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn is_active_reference(
        &self,
        node: usize,
    ) -> bool {
        !self.transferred.contains(&node) && self.leaves.get(node) == Some(&Leaf::Unresolved)
            && self.source.nodes().get(node).is_some_and(|node| matches!(node.source(), ExpressionNodeSourceV1::Reference(_))
                && !self.source.nodes().iter().any(|parent| matches!(parent.source(),
                    ExpressionNodeSourceV1::Shape(crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess { object, .. })
                        if object == node.site())))
    }
    /// Reference leaves inside a Core I64 argument get their scalar class from
    /// that exact input contract. A call's result class never flows backward
    /// into its receiver or arguments.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn i64_core_input_reference_nodes_v1(
        &self,
    ) -> Option<BTreeSet<usize>> {
        use crate::mir::resolved_semantics::CoreMethodHomeParameterRelationV1 as Parameter;

        let mut references = BTreeSet::new();
        for (&core_node, core) in &self.cores {
            if !core.matches_plan(&self.source, core_node) {
                return None;
            }
            let original = core.source().source();
            let parameters = core.source().target().parameters();
            if original.arguments().len() != parameters.len() {
                return None;
            }
            for (argument, parameter) in original.arguments().iter().zip(parameters) {
                if *parameter != Parameter::I64Parameter
                    || core.dynamic_i64_operand_contains(argument.site())
                {
                    continue;
                }
                let argument_path = argument.site().node().segments();
                if self
                    .source
                    .nodes()
                    .iter()
                    .filter(|node| node.site() == argument.site())
                    .count()
                    != 1
                {
                    return None;
                }
                for (node_index, node) in self.source.nodes().iter().enumerate() {
                    if !matches!(
                        node.source(),
                        ExpressionNodeSourceV1::Reference(
                            crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(_)
                        )
                    ) {
                        continue;
                    }
                    let node_path = node.site().node().segments();
                    if !node_path.starts_with(argument_path) {
                        continue;
                    }
                    let nested_call_owns_node = self.source.nodes().iter().any(|candidate| {
                        if !matches!(
                            candidate.source(),
                            ExpressionNodeSourceV1::MethodCall
                                | ExpressionNodeSourceV1::DirectCall
                        ) {
                            return false;
                        }
                        let call_path = candidate.site().node().segments();
                        call_path.starts_with(argument_path) && node_path.starts_with(call_path)
                    });
                    if !nested_call_owns_node && !references.insert(node_index) {
                        return None;
                    }
                }
            }
        }
        Some(references)
    }
    pub(super) fn proves_text_operand_v1(
        &self,
        site: &SourceExprSiteV1,
        mut reference_class: impl FnMut(&SourceExprSiteV1) -> Leaf,
    ) -> bool {
        use crate::mir::resolved_value_profile::expression_projection::project_expression_subtree_class_v1;
        let Some(index) = self.source.nodes().iter().position(|node| node.site() == site) else {
            return false;
        };
        project_expression_subtree_class_v1(&self.source, index, &self.transferred, |node| {
            match self.leaves[node] {
                Leaf::Unresolved => reference_class(self.source.nodes()[node].site()),
                known => known,
            }
        }) == Some(Leaf::Value(Class::String))
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn seed_reference(
        &mut self,
        node: usize,
        class: Leaf,
    ) -> bool {
        if !self.is_active_reference(node) || class.value_classes().is_none() {
            return false;
        }
        self.leaves[node] = class;
        true
    }
}

pub(in crate::mir::resolved_semantics::home_new_prefix) fn prepare_expression_calls_v1<E>(
    source: &Rc<ExpressionSourcePlanV1>,
    profile: ExpressionLeafProfileV1,
    seeded: &BTreeMap<usize, Leaf>,
    prior_homes: &[LiveHomeV1],
    source_call: &mut impl FnMut(&OwnedExprSiteV1) -> Result<Option<ExpressionCallSourceV1>, E>,
) -> Result<Option<PreparedExpressionCallsV1>, E> {
    let statement = source.root().statement();
    let mut leaves = vec![Leaf::Unresolved; source.nodes().len()];
    for (index, class) in seeded {
        let Some(leaf) = leaves.get_mut(*index) else {
            return Ok(None);
        };
        *leaf = *class;
    }
    let mut transferred = BTreeSet::new();
    let mut calls = BTreeMap::new();
    let mut cores = BTreeMap::new();
    // Preorder discovers each call's real whole-input scope before descendants.
    // Those exact argument subtrees remain owned by the call/input recipe;
    // the enclosing frame must not emit them or acquire their owners twice.
    for (index, node) in source.nodes().iter().enumerate() {
        if transferred.contains(&index)
            || seeded.contains_key(&index)
            || !matches!(node.source(), ExpressionNodeSourceV1::MethodCall)
        {
            continue;
        }
        let site = OwnedExprSiteV1::new(source.owner(), node.site().clone());
        let Some(call) = source_call(&site)? else {
            return Ok(None);
        };
        let call = match call {
            ExpressionCallSourceV1::Core(core) => {
                if !core.matches_plan(source, index) {
                    return Ok(None);
                }
                let Some(class) = core.result_class() else {
                    return Ok(None);
                };
                leaves[index] = Leaf::Value(class);
                // A named-local Map receiver must be a live Home here; its read
                // belongs to the Core call, never a separate value.
                if core.local_map().is_some_and(|binding| prior_homes.iter().all(|home| home.binding() != binding)) {
                    return Ok(None);
                }
                let receiver = core.field_map().map(|field| field.field_site())
                    .or_else(|| core.field_array_access_v1().map(|count| count.receiver().site()))
                    .or_else(|| {
                        (core.local_map().is_some() || core.local_array_v1().is_some())
                            .then(|| core.source().source().receiver_site())
                    });
                if let Some(receiver) = receiver {
                    // Only this exact receiver projection belongs to the Core
                    // call. Key subtrees keep their own Text/read obligations.
                    for (child, node) in source.nodes().iter().enumerate() {
                        if node
                            .site()
                            .node()
                            .segments()
                            .starts_with(receiver.node().segments())
                        {
                            transferred.insert(child);
                        }
                    }
                }
                cores.insert(index, core);
                continue;
            }
            ExpressionCallSourceV1::Ordinary(call) => call,
        };
        let Some(loan) = call.result_source() else {
            return Ok(None);
        };
        let result = loan.result();
        let class = match result {
            LocalCallResultClassV1::I64 => Class::I64,
            LocalCallResultClassV1::Bool if profile == ExpressionLeafProfileV1::BoolCondition => {
                Class::Bool
            }
            LocalCallResultClassV1::Dynamic | LocalCallResultClassV1::OwnedDynamic
                if matches!(
                    profile,
                    ExpressionLeafProfileV1::BoolCondition
                        | ExpressionLeafProfileV1::Argument
                        | ExpressionLeafProfileV1::LocalInitializer
                        | ExpressionLeafProfileV1::CheckedScalarDestination
                        | ExpressionLeafProfileV1::Print
                        | ExpressionLeafProfileV1::BindingRebind
                ) =>
            {
                Class::Dynamic
            }
            LocalCallResultClassV1::Text
                if matches!(
                    profile,
                    ExpressionLeafProfileV1::Print
                        | ExpressionLeafProfileV1::Argument
                        | ExpressionLeafProfileV1::LocalInitializer
                ) =>
            {
                Class::String
            }
            _ => return Ok(None),
        };
        if call.owner() != source.owner()
            || call.statement() != statement
            || call.site() != &site
            || !call.is_expression_value()
            || call.result() != result
            || loan.call_site() != &site
            || call.prior_homes() != prior_homes
            || call.arguments().len() != loan.argument_sites().len()
        {
            return Ok(None);
        }
        let Some(receiver) = source
            .nodes()
            .iter()
            .position(|node| node.site() == loan.receiver_site())
        else {
            return Ok(None);
        };
        leaves[receiver] = Leaf::Identity;
        for argument in std::iter::once(loan.receiver_site()).chain(loan.argument_sites().iter()) {
            if !source.nodes().iter().any(|node| node.site() == argument) {
                return Ok(None);
            }
            for (child, node) in source.nodes().iter().enumerate() {
                if node
                    .site()
                    .node()
                    .segments()
                    .starts_with(argument.node().segments())
                {
                    transferred.insert(child);
                }
            }
        }
        leaves[index] = Leaf::Value(class);
        calls.insert(index, call);
    }
    Ok(Some(PreparedExpressionCallsV1 {
        source: Rc::clone(source),
        profile,
        leaves,
        calls,
        cores,
        transferred,
        prior_homes: prior_homes.into(),
    }))
}

pub(super) fn qualify_expression_leaves_with_calls_v1<E>(
    prepared: PreparedExpressionCallsV1,
    scalar_reference: &mut impl FnMut(
        &SourceExprSiteV1,
    ) -> Option<(
        crate::mir::resolved_semantics::BindingRefV1,
        super::super::SourceScalarKind,
    )>,
    order: &[usize],
    field_request: &mut impl FnMut(&SourceExprSiteV1) -> Option<LocalFieldReadRequestV1>,
) -> Result<Result<QualifiedExpressionLeavesV1, &'static str>, E> {
    let PreparedExpressionCallsV1 {
        source,
        profile,
        mut leaves,
        calls,
        cores,
        transferred,
        prior_homes: _,
    } = prepared;
    let source = &source;
    let mut references = BTreeMap::new();
    let mut fields = Vec::new();
    // Establish borrowed receiver roles before postorder reaches their Local
    // reference leaves. A receiver is not an Integer/Bool operand use.
    for &index in order {
        if transferred.contains(&index) {
            continue;
        }
        let node = &source.nodes()[index];
        if matches!(
            node.source(),
            ExpressionNodeSourceV1::Shape(
                crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess { .. }
            )
        ) {
            let Some(request) = field_request(node.site()) else {
                return Ok(Err("field-read-not-requested"));
            };
            if request.node_in_plan(source) != Some(index) {
                return Ok(Err("field-request-outside-plan"));
            }
            let Some(receiver) = source
                .nodes()
                .iter()
                .position(|node| node.site() == &request.receiver_site)
            else {
                return Ok(Err("field-receiver-outside-plan"));
            };
            leaves[receiver] = Leaf::Identity;
            leaves[index] = if request
                .path
                .as_ref()
                .is_some_and(|path| path.is_intermediate())
            {
                Leaf::Identity
            } else if leaves[index] == Leaf::Value(Class::String) {
                // This seed comes from the same field batch's closed Text
                // source; the retained descriptor still owes physical proof.
                Leaf::Value(Class::String)
            } else if matches!(profile, ExpressionLeafProfileV1::BoolCondition)
                && request.is_nullable_object_comparison_v1(source) {
                Leaf::Value(Class::BoxReference)
            } else {
                Leaf::Value(Class::I64)
            };
            fields.push(request);
        }
    }
    // A checked ArrayBox access owns the receiver's Identity class. The source
    // row ties a local alias or field path to the same Array provider; do not
    // route that receiver through scalar or Text reference classification.
    for core in cores.values() {
        let Some(array) = core.field_array_access_v1() else {
            continue;
        };
        if !core.matches_plan(source, core.node())
            || !array.matches_expression_receiver_v1(source)
        {
            return Ok(Err("field-array-core-mismatch"));
        }
        let receiver = core.source().source().receiver_site();
        let Some(index) = source.nodes().iter().position(|node| node.site() == receiver) else {
            return Ok(Err("field-array-receiver-outside-plan"));
        };
        if array.receiver_alias_v1().is_none() {
            let Some(request) = field_request(receiver) else { return Ok(Err("field-array-receiver-unrequested")); };
            if request.node_in_plan(source) != Some(index) { return Ok(Err("field-array-request-outside-plan")); }
            fields.push(request);
        }
        match leaves[index] {
            Leaf::Unresolved => leaves[index] = Leaf::Identity,
            Leaf::Identity => {}
            _ => return Ok(Err("field-array-receiver-class-conflict")),
        }
    }
    // A named-local Map receiver is read by its Core call alone; it is an
    // Identity, never a scalar or Text operand of the expression.
    for core in cores.values().filter(|core| core.local_map().is_some()) {
        let receiver = core.source().source().receiver_site();
        let Some(index) = source.nodes().iter().position(|node| node.site() == receiver) else {
            return Ok(Err("local-map-receiver-outside-plan"));
        };
        match leaves[index] {
            Leaf::Unresolved => leaves[index] = Leaf::Identity,
            Leaf::Identity => {}
            _ => return Ok(Err("local-map-receiver-class-conflict")),
        }
    }
    // A Core Text receiver read is a distinct source contract from the
    // expression's ordinary scalar leaves. Seed it before generic local
    // reference classification so the receiver is not incorrectly required
    // to have a CurrentScalarReadV1 proof.
    for core in cores.values() {
        let Some(read) = core.text_entry_receiver_read() else {
            continue;
        };
        if !core.matches_plan(core.plan(), core.node()) || !Rc::ptr_eq(read.source_plan(), source) {
            return Ok(Err("text-entry-core-mismatch"));
        }
        let Some(leaf) = leaves.get_mut(read.node()) else {
            return Ok(Err("text-entry-node-missing"));
        };
        if !matches!(source.nodes().get(read.node()), Some(node)
            if node.site() == read.read()
                && matches!(node.source(), ExpressionNodeSourceV1::Reference(
                    crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(binding)) if *binding == read.binding()))
        {
            return Ok(Err("text-entry-node-not-local"));
        }
        match *leaf {
            Leaf::Unresolved => *leaf = Leaf::Value(Class::String),
            Leaf::Value(Class::String) => {}
            _ => return Ok(Err("text-entry-receiver-class-conflict")),
        }
    }
    for &index in order {
        if transferred.contains(&index) {
            continue;
        }
        let node = &source.nodes()[index];
        match node.source() {
            ExpressionNodeSourceV1::Literal(ResolvedLiteralSourceV1::Integer(_)) => {}
            ExpressionNodeSourceV1::Literal(ResolvedLiteralSourceV1::String(_))
                if matches!(
                    profile,
                    ExpressionLeafProfileV1::Print
                        | ExpressionLeafProfileV1::BoolCondition
                        | ExpressionLeafProfileV1::Argument
                        | ExpressionLeafProfileV1::LocalInitializer
                        | ExpressionLeafProfileV1::BindingRebind
                ) => {}
            ExpressionNodeSourceV1::Literal(ResolvedLiteralSourceV1::Bool(_))
                if matches!(
                    profile,
                    ExpressionLeafProfileV1::BoolCondition | ExpressionLeafProfileV1::BindingRebind
                        | ExpressionLeafProfileV1::LocalInitializer | ExpressionLeafProfileV1::Print
                ) || source.nodes().iter().enumerate().any(|(parent, _)| source.copy_operand_node_v1(parent) == Some(index)) => {}
            ExpressionNodeSourceV1::Literal(ResolvedLiteralSourceV1::Float(_))
                if matches!(profile, ExpressionLeafProfileV1::LocalInitializer | ExpressionLeafProfileV1::Print
                    | ExpressionLeafProfileV1::BindingRebind) => {}
            ExpressionNodeSourceV1::Literal(ResolvedLiteralSourceV1::Null)
                if matches!(profile, ExpressionLeafProfileV1::BoolCondition | ExpressionLeafProfileV1::LocalInitializer
                    | ExpressionLeafProfileV1::Print) => {}
            ExpressionNodeSourceV1::Literal(_) => return Ok(Err("literal-leaf-unsupported")),
            ExpressionNodeSourceV1::Shape(
                crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess { .. },
            ) => {}
            ExpressionNodeSourceV1::Reference(
                crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(binding),
            ) if matches!(
                profile,
                ExpressionLeafProfileV1::BoolCondition
                    | ExpressionLeafProfileV1::Argument
                    | ExpressionLeafProfileV1::LocalInitializer
                    | ExpressionLeafProfileV1::BindingRebind
            ) && leaves[index] == Leaf::Unresolved =>
            {
                let Some((original, kind)) = scalar_reference(node.site()) else {
                    return Ok(Err("scalar-reference-unproved"));
                };
                if original != *binding || binding.owner() != source.owner() {
                    return Ok(Err("scalar-reference-binding-drift"));
                }
                leaves[index] = Leaf::Value(match kind {
                    super::super::SourceScalarKind::Integer => Class::I64,
                    super::super::SourceScalarKind::Bool => Class::Bool,
                });
                references.insert(index, (original, kind));
            }
            _ => {}
        }
    }
    let Some(classes) = project_expression_nodes_v1(&source, &transferred, |index| leaves[index])
    else {
        return Ok(Err("node-classes-unprojectable"));
    };
    // A Core result never erases its receiver or argument obligations. Those
    // children were evaluated in the SAME postorder, unlike transferred Calls.
    for core in cores.values() {
        let original = core.source().source();
        let class = |site| {
            source
                .nodes()
                .iter()
                .position(|node| node.site() == site)
                .map(|node| classes[node])
        };
        let expected_receiver = if core.field_map().is_some() || core.field_array_access_v1().is_some() || core.local_map().is_some() || core.local_array_v1().is_some() {
            Leaf::Identity
        } else {
            Leaf::Value(Class::String)
        };
        if class(original.receiver_site()) != Some(expected_receiver) {
            return Ok(Err("core-receiver-class-mismatch"));
        }
        for (argument, parameter) in original
            .arguments()
            .iter()
            .zip(core.source().target().parameters())
        {
            let expected = match parameter {
                crate::mir::resolved_semantics::CoreMethodHomeParameterRelationV1::I64Parameter
                    if core.dynamic_i64_operand_contains(argument.site()) => Class::Dynamic,
                crate::mir::resolved_semantics::CoreMethodHomeParameterRelationV1::I64Parameter => Class::I64,
                crate::mir::resolved_semantics::CoreMethodHomeParameterRelationV1::TextParameter => Class::String,
                _ => return Ok(Err("core-parameter-relation-unsupported")),
            };
            if class(argument.site()) != Some(Leaf::Value(expected)) {
                return Ok(Err("core-argument-class-mismatch"));
            }
        }
    }
    Ok(Ok(QualifiedExpressionLeavesV1 {
        classes,
        calls,
        cores,
        fields,
        transferred,
        references,
    }))
}
