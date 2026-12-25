//! Resolver-owned, AST-free source rows for one callable owner.
//!
//! This view is deliberately a query surface over an already sealed resolver
//! product.  It does not copy ValueIds, inspect AST nodes, issue Loop policy,
//! or lower a Recipe.  Each source family keeps its typed key and has one
//! explicit query instead of being flattened into a route-local map.

use std::collections::BTreeMap;

#[cfg(test)]
use super::direct_call::ResolvedDirectCallTargetV1;
use super::ids::BindingRefV1;
use super::ordered_capture::OrderedCaptureDemandV1;
use super::owner_forest::VerifiedSemanticOwnerForestV1;
use super::records::{
    ResolvedAssignmentTargetV1, ResolvedBindingRecordV1, ResolvedExitRecordV1, ResolvedLexicalRefV1,
};
use super::source_site::{
    FunctionOriginV1, ResolvedExitSiteV1, SourceBindingSiteV1, SourceExprSiteV1, SourceNodeSiteV1,
    SourceStmtSiteV1,
};
use super::{
    FunctionOwnerIdV1, LoopExecutionFrameKeyV1, RegionId, ResolvedIfConditionRegionRefV1,
    ResolvedIfRegionLookupErrorV1, ResolvedLoopPlacementV1, ResolvedLoopRegionLookupErrorV1,
    ResolvedScopeRegionPairV1, SemanticOwnerSourceKindV1,
    VerifiedResolvedLoopSourceV1, VerifiedResolvedSourceSiteInventoryV1,
};





/// Construction rejection for a callable view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CallableSourceLedgerRejectV1 {
    MissingOwner(FunctionOwnerIdV1),
}

/// A resolver-issued Loop source token paired with its opaque execution frame.
///
/// The frame is derived from the non-`Clone` source token.  No route id or raw
/// source suffix can mint either value.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct VerifiedCallableLoopMembershipV1 {
    source: VerifiedResolvedLoopSourceV1,
    frame: LoopExecutionFrameKeyV1,
    scope_region: ResolvedScopeRegionPairV1,
}

impl VerifiedCallableLoopMembershipV1 {
    pub(crate) fn source(&self) -> &VerifiedResolvedLoopSourceV1 {
        &self.source
    }

    pub(crate) fn frame(&self) -> &LoopExecutionFrameKeyV1 {
        &self.frame
    }

    pub(crate) const fn scope_region(&self) -> ResolvedScopeRegionPairV1 {
        self.scope_region
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        VerifiedResolvedLoopSourceV1,
        LoopExecutionFrameKeyV1,
        ResolvedScopeRegionPairV1,
    ) {
        (self.source, self.frame, self.scope_region)
    }
}

/// The verified source producer determines the language result class.
/// Dynamic Core results may still be open and cannot imply an element type.
type OriginalStaticResultProofV1<'row> = (
    &'row std::sync::Arc<super::VerifiedResolvedMethodCallSourceV1>,
    crate::mir::callable_result_representation::VerifiedCallableResultRepresentationV1,
);

#[derive(Clone, Copy, Default)]
pub(crate) struct CallableValueResultSourcesV1<'row, 'completed> {
    pub(crate) builtin_map_shape: Option<&'row super::VerifiedResolvedBodyShapeInventoryV1>,
    pub(crate) dynamic: &'row [crate::mir::source_call_target::VerifiedSourceBoundDynamicMemberCallV1],
    pub(crate) static_result: Option<&'row dyn Fn(
        &SourceExprSiteV1,
    ) -> Option<&'row crate::mir::callable_result_representation::OwnedCallableResultCallSiteV1>>,
    pub(crate) completed_static: Option<&'completed dyn Fn(
        &SourceExprSiteV1,
    ) -> Option<OriginalStaticResultProofV1<'completed>>>,
    /// The Array local whose `get` results the caller may borrow as elements.
    pub(crate) array_holder: Option<BindingRefV1>,
}

#[derive(Debug)]
pub(crate) enum CallableValueResultV1<'core, 'result, 'completed> {
    BuiltinMap,
    Text(Option<&'core super::VerifiedResolverCoreMethodCallableContractV1>),
    Scalar {
        kind: CallableScalarKindV1,
        core: Option<&'core super::VerifiedResolverCoreMethodCallableContractV1>,
    },
    Dynamic(&'core super::VerifiedResolverCoreMethodCallableContractV1),
    DynamicInvocation(&'result crate::mir::source_call_target::VerifiedSourceBoundDynamicMemberCallV1),
    Cataloged(&'result crate::mir::callable_result_representation::OwnedCallableResultCallSiteV1),
    CompletedStatic(OriginalStaticResultProofV1<'completed>),
    /// An element read of `array_holder`: a borrowed Dynamic carrier.
    ArrayElement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CallableScalarKindV1 {
    Integer,
    Bool,
    Null,
    Float,
}

#[derive(Debug)]
pub(crate) struct CallableValueSourceV1<'core, 'result, 'completed> {
    pub(crate) producer: SourceExprSiteV1,
    pub(crate) use_site: SourceExprSiteV1,
    pub(crate) result: CallableValueResultV1<'core, 'result, 'completed>,
}

impl CallableValueSourceV1<'_, '_, '_> {
    /// The use must name the LOCAL that lends the Map's existing share.
    pub(crate) fn builtin_map_lender(
        &self,
        ledger: &OwnerSourceReadsV1<'_>,
    ) -> Option<BindingRefV1> {
        if !matches!(self.result, CallableValueResultV1::BuiltinMap) {
            return None;
        }
        match ledger.variable_ref(&self.use_site) {
            Some(ResolvedLexicalRefV1::Local(binding)) => Some(binding),
            _ => None,
        }
    }

    pub(crate) fn is_text(&self) -> bool {
        use crate::mir::callable_result_representation::VerifiedCallableResultRepresentationV1 as Repr;
        match self.result {
            CallableValueResultV1::Cataloged(source) => source.result_representation() == Repr::ExactString,
            CallableValueResultV1::CompletedStatic((_, ref representation)) => *representation == Repr::ExactString,
            CallableValueResultV1::Text(_) => true,
            _ => false,
        }
    }

    /// A proved I64 value: an integer literal, an integer local or an I64
    /// Core result. Bool and Null are not integers here.
    pub(crate) fn is_integer(&self) -> bool {
        matches!(self.result, CallableValueResultV1::Scalar { kind: CallableScalarKindV1::Integer, .. })
    }

    /// The Dynamic invoke ABI can publish Text and Integer through its host
    /// table and Integer through its admitted program table. A Core Dynamic
    /// result such as Map/Get has no corresponding finite result contract.
    pub(crate) fn is_plain_carrier(&self) -> bool {
        use crate::mir::callable_result_representation::VerifiedCallableResultRepresentationV1 as Repr;
        match self.result {
            CallableValueResultV1::DynamicInvocation(call) => {
                call.call_site() == &self.producer && call.result_site() == &self.producer
            }
            CallableValueResultV1::Cataloged(source) => source.result_representation() == Repr::NullableText,
            CallableValueResultV1::CompletedStatic((_, ref representation)) => *representation == Repr::NullableText,
            CallableValueResultV1::ArrayElement => true,
            _ => false,
        }
    }

    /// The kind of a proved scalar value.
    pub(crate) fn scalar_kind(&self) -> Option<CallableScalarKindV1> {
        match self.result {
            CallableValueResultV1::Scalar { kind, .. } => Some(kind),
            _ => None,
        }
    }

    pub(crate) fn is_null(&self) -> bool {
        matches!(
            self.result,
            CallableValueResultV1::Scalar {
                kind: CallableScalarKindV1::Null,
                ..
            }
        )
    }
}

/// Immutable borrowed view over one resolver-owned callable product. Its
/// reads are any owner's; it adds only the guard that the owner is callable.
#[derive(Debug)]
pub(crate) struct CallableSemanticSourceLedgerView<'a> {
    reads: OwnerSourceReadsV1<'a>,
}

impl<'a> CallableSemanticSourceLedgerView<'a> {
    pub(crate) fn from_forest(
        forest: &'a VerifiedSemanticOwnerForestV1,
        owner: FunctionOwnerIdV1,
    ) -> Result<Self, CallableSourceLedgerRejectV1> {
        let Some(product) = forest.semantic_owner(owner) else {
            return Err(CallableSourceLedgerRejectV1::MissingOwner(owner));
        };
        Ok(Self { reads: OwnerSourceReadsV1 { forest, core: product.core(), owner } })
    }
}

impl<'a> std::ops::Deref for CallableSemanticSourceLedgerView<'a> {
    type Target = OwnerSourceReadsV1<'a>;

    fn deref(&self) -> &OwnerSourceReadsV1<'a> {
        &self.reads
    }
}

/// One owner's local reads, local rebinds and explicit externs, keyed by the
/// source node. An expression site wraps only its node, so keys stay unique.
#[derive(Debug, Default)]
pub(crate) struct OwnerLocalUseIndexesV1 {
    pub(crate) variables: BTreeMap<SourceNodeSiteV1, BindingRefV1>,
    pub(crate) rebinds: BTreeMap<SourceNodeSiteV1, BindingRefV1>,
    pub(crate) externs: BTreeMap<SourceNodeSiteV1, Box<str>>,
}

/// Source reads of one resolved owner, declared function or Script alike:
/// the queries Array source selection and the Home walk share.
#[derive(Debug)]
pub(crate) struct OwnerSourceReadsV1<'a> {
    forest: &'a VerifiedSemanticOwnerForestV1,
    core: &'a super::VerifiedResolvedOwnerCoreV1,
    owner: FunctionOwnerIdV1,
}

impl<'a> OwnerSourceReadsV1<'a> {
    pub(crate) fn from_forest(
        forest: &'a VerifiedSemanticOwnerForestV1,
        owner: FunctionOwnerIdV1,
    ) -> Option<Self> {
        let core = forest.semantic_owner(owner)?.core();
        Some(Self { forest, core, owner })
    }

    pub(crate) const fn owner(&self) -> FunctionOwnerIdV1 {
        self.owner
    }

    /// The error names the refusal; each caller adds its own prefix.
    pub(crate) fn local_use_indexes_v1(&self) -> Result<OwnerLocalUseIndexesV1, &'static str> {
        let own = |binding: BindingRefV1, refusal| {
            (binding.owner() == self.owner)
                .then_some(binding)
                .ok_or(refusal)
        };
        let mut indexes = OwnerLocalUseIndexesV1::default();
        for (site, reference) in self.core.variable_refs() {
            if let ResolvedLexicalRefV1::Local(binding) = reference {
                let binding = own(*binding, "foreign-variable-binding")?;
                indexes.variables.insert(site.node().clone(), binding);
            }
        }
        for (site, target) in self.core.assignment_targets() {
            if let ResolvedAssignmentTargetV1::BindingRebind(binding) = target {
                let binding = own(*binding, "foreign-assignment-binding")?;
                indexes.rebinds.insert(site.node().clone(), binding);
            }
        }
        indexes.externs = self
            .core
            .explicit_extern_calls()
            .map(|(site, call)| (site.node().clone(), call.symbol().into()))
            .collect();
        Ok(indexes)
    }

    pub(crate) const fn function_origin(&self) -> FunctionOriginV1 {
        self.core.function_origin()
    }

    pub(crate) const fn source_kind(&self) -> SemanticOwnerSourceKindV1 {
        self.core.source_kind()
    }

    pub(crate) const fn source_site_inventory(&self) -> &VerifiedResolvedSourceSiteInventoryV1 {
        self.core.source_site_inventory()
    }

    pub(crate) fn declaration_sites(&self) -> impl Iterator<Item = &SourceBindingSiteV1> {
        self.core.declaration_sites()
    }

    pub(crate) fn declaration_binding(
        &self,
        site: &SourceBindingSiteV1,
    ) -> Option<super::BindingRefV1> {
        self.core.declaration_binding(site)
    }

    pub(crate) fn bindings(
        &self,
    ) -> impl Iterator<Item = (super::BindingRefV1, &ResolvedBindingRecordV1)> {
        self.core.bindings()
    }

    /// Compare against child reads and writes using the same original owner forest.
    pub(crate) fn binding_capture_site_v1(&self, binding: BindingRefV1) -> Option<super::OwnedExprSiteV1> {
        use super::{ResolvedAssignmentTargetV1 as Target, ResolvedLexicalRefV1 as Reference};
        self.forest.semantic_owners().find_map(|(owner_id, owner)| {
            let use_site = owner.assignment_targets().find_map(|(site, target)|
                matches!(target, Target::UpvarRebind(upvar) if upvar.source() == binding).then_some(site))
                .or_else(|| owner.variable_refs().find_map(|(site, reference)|
                    matches!(reference, Reference::Upvar(upvar) if upvar.source() == binding).then_some(site)))?;
            Some(super::OwnedExprSiteV1::new(owner_id, use_site.clone()))
        })
    }

    /// A local proof must account for captures in every semantic child owner,
    /// including write-only upvars absent from this owner's variable refs.
    pub(crate) fn uncaptured_binding(&self, binding: BindingRefV1) -> bool {
        binding.owner() == self.owner && self.core.binding(binding).is_some()
            && self.binding_capture_site_v1(binding).is_none()
    }

    pub(crate) fn variable_refs(
        &self,
    ) -> impl Iterator<Item = (&SourceExprSiteV1, &ResolvedLexicalRefV1)> {
        self.core.variable_refs()
    }

    pub(crate) fn variable_ref(&self, site: &SourceExprSiteV1) -> Option<ResolvedLexicalRefV1> {
        self.core.variable_ref(site)
    }

    pub(crate) fn assignment_targets(
        &self,
    ) -> impl Iterator<Item = (&SourceExprSiteV1, &ResolvedAssignmentTargetV1)> {
        self.core.assignment_targets()
    }

    pub(crate) fn initializer_relations(
        &self,
    ) -> impl Iterator<Item = &super::ResolvedInitializerRelationV1> {
        self.core.expression_source().initializers()
    }

    pub(crate) fn read_reaches_initializer_v1(
        &self, site: &SourceExprSiteV1, binding: BindingRefV1, initializer: &SourceExprSiteV1,
    ) -> bool {
        let Some(flow) = self.core.expression_source().value_flow() else { return false; };
        matches!(flow.read(site, binding).and_then(|value| flow.origin(value)),
            Some(super::source_value_flow::SourceValueOriginV1::Expression(origin)) if origin == initializer)
    }

    /// All terminal lexical definitions reaching this exact original read.
    pub(super) fn lexical_read_origins_v1(
        &self, site: &SourceExprSiteV1, binding: BindingRefV1,
    ) -> Option<Vec<&super::source_value_flow::SourceValueOriginV1>> {
        let flow = self.core.expression_source().value_flow()?;
        let value = flow.read(site, binding)?;
        flow.alias_origins_v1(value, |site| self.variable_ref(site))?
            .into_iter().map(|value| flow.origin(value)).collect()
    }

    /// Original result producer and its reaching use. None means the
    /// resolver has insufficient evidence. No operand execution is granted.
    pub(crate) fn value_source_at<'core, 'result, 'completed>(
        &self,
        site: &SourceExprSiteV1,
        core_method: &impl Fn(
            &SourceExprSiteV1,
        )
            -> Option<&'core super::VerifiedResolverCoreMethodCallableContractV1>,
        result_sources: CallableValueResultSourcesV1<'result, 'completed>,
    ) -> Option<CallableValueSourceV1<'core, 'result, 'completed>> {
        let mut source = self.value_source_reaches(site, core_method, result_sources, &mut Default::default())?;
        source.use_site = site.clone();
        Some(source)
    }

    fn value_source_reaches<'core, 'result, 'completed>(
        &self,
        site: &SourceExprSiteV1,
        core_method: &impl Fn(
            &SourceExprSiteV1,
        )
            -> Option<&'core super::VerifiedResolverCoreMethodCallableContractV1>,
        result_sources: CallableValueResultSourcesV1<'result, 'completed>,
        visiting: &mut std::collections::BTreeSet<BindingRefV1>,
    ) -> Option<CallableValueSourceV1<'core, 'result, 'completed>> {
        use super::source_value_flow::SourceValueOriginV1;

        if !self.source_site_inventory().contains_expression(site) {
            return None;
        }
        let evidence = |result| CallableValueSourceV1 {
            producer: site.clone(),
            use_site: site.clone(),
            result,
        };
        use super::{
            CoreMethodHomeResultRelationV1 as CoreResult, ResolvedLiteralSourceV1 as Literal,
        };
        use CallableScalarKindV1 as Scalar;
        use CallableValueResultV1 as Result;

        if result_sources.builtin_map_shape.is_some_and(|shape| {
            shape.owner() == self.owner() &&
                matches!(shape.expression_shape(site), Some(super::BodyExpressionShapeV1::MapLiteral { .. }))
        }) {
            return Some(evidence(Result::BuiltinMap));
        }
        if let Some(value) = self.literal_source(site) {
            let kind = match value {
                Literal::String(_) => return Some(evidence(Result::Text(None))),
                Literal::Integer(_) | Literal::TypedInteger { .. } => Scalar::Integer,
                Literal::Bool(_) => Scalar::Bool,
                Literal::Null => Scalar::Null,
                Literal::Float(_) => Scalar::Float,
                Literal::Void => return None,
            };
            return Some(evidence(Result::Scalar { kind, core: None }));
        }
        // The sealed signed immediate is the same constant as an integer literal.
        if self.negative_float_immediate(site).is_some() {
            return Some(evidence(Result::Scalar { kind: Scalar::Float, core: None }));
        }
        if self.negative_integer_immediate(site).is_some() {
            return Some(evidence(Result::Scalar { kind: Scalar::Integer, core: None }));
        }
        if result_sources.array_holder.is_some_and(|holder| self.method_call(site).is_some_and(|call| {
            self.variable_ref(call.receiver_site()) == Some(ResolvedLexicalRefV1::Local(holder))
                && super::named_array_core_method_op_v1(call) == Some(crate::mir::core_method_op::CoreMethodOp::ArrayGet)
        })) {
            return Some(evidence(Result::ArrayElement));
        }
        if let Some(contract) = core_method(site) {
            if contract.owner() != self.owner()
                || contract.call_site() != site
                || contract.result_site() != site
                || !self
                    .method_call_source_v1(site)
                    .is_some_and(|source| std::sync::Arc::ptr_eq(source, contract.source()))
            {
                return None;
            }
            let kind = match contract.target().result() {
                CoreResult::TextToCaller => return Some(evidence(Result::Text(Some(contract)))),
                CoreResult::I64ToCaller => Scalar::Integer,
                CoreResult::BoolToCaller => Scalar::Bool,
                CoreResult::DynamicToCaller => return Some(evidence(Result::Dynamic(contract))),
                CoreResult::TextArrayToCaller | CoreResult::NoValue => return None,
            };
            return Some(evidence(Result::Scalar {
                kind,
                core: Some(contract),
            }));
        }
        let static_result = result_sources.static_result.and_then(|read| read(site));
        if let Some(row) = static_result.filter(|row| {
            row.result_representation()
                == crate::mir::callable_result_representation::VerifiedCallableResultRepresentationV1::NullableText
        }) {
            // Core and the holder read the same original caller and site row.
            return Some(evidence(Result::Cataloged(row)));
        }
        if let Some(proof) = result_sources.completed_static.and_then(|read| read(site)) {
            if !self.method_call_source_v1(site).is_some_and(|original| std::sync::Arc::ptr_eq(original, proof.0)) {
                return None;
            }
            return Some(evidence(Result::CompletedStatic(proof)));
        }
        if let Some(row) = static_result {
            return Some(evidence(Result::Cataloged(row)));
        }
        if let Some(call) = self.method_call(site) {
            let mut rows = result_sources.dynamic.iter().filter(|row| {
                row.owner() == self.owner()
                    && row.call_site() == call.site()
                    && row.result_site() == site
                    && row.receiver_site() == call.receiver_site()
            });
            let source = rows.next()?;
            return rows.next().is_none().then(|| evidence(Result::DynamicInvocation(source)));
        }
        if let Some(binary) = self.binary_source(site) {
            let [left, right] =
                crate::mir::resolved_value_profile::expression_children::binary_children_v1(
                    site, binary,
                )?;
            return (binary.operator().text_left_returns_text()
                && self.source_site_inventory().contains_expression(right)
                && self
                    .value_source_reaches(left, core_method, result_sources, visiting)?
                    .is_text())
            .then(|| evidence(Result::Text(None)));
        }

        let ResolvedLexicalRefV1::Local(binding) = self.variable_ref(site)? else {
            return None;
        };
        if !self.uncaptured_binding(binding) || !visiting.insert(binding) {
            return None;
        }
        let result = (|| {
            let expressions = self.core.expression_source();
            let initializer = expressions.sole_initializer(binding)?;
            let flow = expressions.value_flow()?;
            let value = flow.read(site, binding)?;
            let SourceValueOriginV1::Expression(origin) = flow.origin(value)? else {
                return None;
            };
            // The reaching definition answers, initializer or rebind alike. An
            // annotated local keeps its single-definition rule, and a rebind
            // answers only in the class the slot was declared with.
            let declared = initializer.initializer_site()?;
            if origin == declared {
                return self.value_source_reaches(declared, core_method, result_sources, visiting);
            }
            if initializer.declared_type_name().is_some() {
                return None;
            }
            let rebound = self.value_source_reaches(origin, core_method, result_sources, visiting)?;
            let slot = self.value_source_reaches(declared, core_method, result_sources, visiting)?;
            (std::mem::discriminant(&rebound.result) == std::mem::discriminant(&slot.result)
                && rebound.scalar_kind() == slot.scalar_kind())
            .then_some(rebound)
        })();
        visiting.remove(&binding);
        result
    }

    #[cfg(test)]
    pub(crate) fn conditional_expression_sources(
        &self,
    ) -> impl Iterator<Item = &super::ResolvedConditionalExpressionSourceV1> {
        self.core.expression_source().conditionals()
    }

    pub(crate) fn direct_call_observations(
        &self,
    ) -> impl Iterator<
        Item = (
            &SourceExprSiteV1,
            &super::direct_call::ResolvedDirectCallObservationV1,
        ),
    > {
        self.core.direct_call_observations()
    }

    pub(crate) fn literal_source(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<&super::ResolvedLiteralSourceV1> {
        self.core.expression_source().literal(site)
    }

    pub(crate) fn negative_integer_immediate(&self, site: &SourceExprSiteV1) -> Option<i64> {
        self.core.expression_source().negative_integer_immediate(site)
    }

    pub(crate) fn negative_float_immediate(&self, site: &SourceExprSiteV1) -> Option<u64> {
        self.core.expression_source().negative_float_immediate(site)
    }

    /// Does this owner write any `new`?
    pub(crate) fn has_construction_source_v1(&self) -> bool {
        self.core.expression_source().constructions().next().is_some()
    }

    /// Borrows named-construction syntax without selecting a constructor.
    pub(crate) fn construction_source(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<&super::ResolvedNewExpressionSourceV1> {
        self.core.expression_source().construction(site)
    }

    pub(crate) fn array_literal_source(&self, site: &SourceExprSiteV1) -> Option<&[SourceExprSiteV1]> {
        self.core.expression_source().array_literal(site)
    }

    pub(crate) fn unary_source(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<&super::ResolvedUnaryExpressionSourceV1> {
        self.core.expression_source().unary(site)
    }

    /// Borrows the resolver-sealed binary row for one exact expression site.
    pub(crate) fn binary_source(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<&super::ResolvedBinaryExpressionSourceV1> {
        self.core.expression_source().binary(site)
    }

    /// Borrows the resolver-sealed expression-If row for one exact site.
    pub(crate) fn conditional_source(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<&super::ResolvedConditionalExpressionSourceV1> {
        self.core.expression_source().conditional(site)
    }

    /// Borrows the initializer relation bound to one exact declaration site.
    pub(crate) fn initializer(
        &self,
        site: &SourceBindingSiteV1,
    ) -> Option<&super::ResolvedInitializerRelationV1> {
        self.core.expression_source().initializer(site)
    }

    /// Borrows the binding record for one resolved binding identity.
    pub(crate) fn binding(&self, id: BindingRefV1) -> Option<&ResolvedBindingRecordV1> {
        self.core.binding(id)
    }

    /// Borrows the resolved assignment target for one exact target site.
    pub(crate) fn assignment_target(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<&ResolvedAssignmentTargetV1> {
        self.core.assignment_target(site)
    }

    /// Borrows the resolver-sealed method-call row for one exact call site.
    pub(crate) fn method_call(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<&super::body_shape::VerifiedResolvedMethodCallSourceV1> {
        self.core.method_call(site)
    }

    /// Same canonical method row for source consumers that must retain identity.
    pub(crate) fn method_call_source_v1(
        &self, site: &SourceExprSiteV1,
    ) -> Option<&std::sync::Arc<super::body_shape::VerifiedResolvedMethodCallSourceV1>> {
        self.core.method_call_source_v1(site)
    }

    /// Borrows the resolver-sealed direct-call target for one exact call site.
    pub(crate) fn direct_call_target(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<super::ResolvedDirectCallTargetV1> {
        self.core.direct_call_target(site)
    }

    /// Borrows the resolver-sealed direct-call observation for one exact site.
    pub(crate) fn direct_call_observation(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<&super::ResolvedDirectCallObservationV1> {
        self.core.direct_call_observation(site)
    }

    /// Borrows the complete resolver-sealed Loop site inventory.
    pub(crate) fn loop_sites(&self) -> impl Iterator<Item = &SourceStmtSiteV1> {
        self.core.loop_sites()
    }


    pub(crate) fn method_calls(
        &self,
    ) -> impl Iterator<
        Item = (
            &SourceExprSiteV1,
            &super::body_shape::VerifiedResolvedMethodCallSourceV1,
        ),
    > {
        self.core.method_calls()
    }

    pub(crate) fn resolved_exits(
        &self,
    ) -> impl Iterator<Item = (&ResolvedExitSiteV1, &ResolvedExitRecordV1)> {
        self.core.resolved_exits()
    }

    /// Returns the resolver's existing capture boundary for this owner.
    pub(crate) fn capture_demands(&self) -> &[OrderedCaptureDemandV1] {
        self.forest.ordered_capture_demands(self.owner)
    }



    /// Issue exact Loop membership and frame identity from the sealed index.
    pub(crate) fn only_loop_site(
        &self,
    ) -> Result<VerifiedCallableLoopMembershipV1, ResolvedLoopRegionLookupErrorV1> {
        let site = self.core.only_loop_site()?;
        self.core.issue_callable_loop_membership(&site)
    }

    /// Issue exact Loop membership and frame identity from the sealed index.
    pub(crate) fn resolved_loop_source(
        &self,
        site: &SourceStmtSiteV1,
    ) -> Result<VerifiedCallableLoopMembershipV1, ResolvedLoopRegionLookupErrorV1> {
        self.core.issue_callable_loop_membership(site)
    }

    pub(crate) fn resolved_loop_placement(
        &self,
        loop_site: &SourceStmtSiteV1,
        site: &SourceExprSiteV1,
    ) -> Result<Option<ResolvedLoopPlacementV1>, ResolvedLoopRegionLookupErrorV1> {
        self.core.resolved_loop_placement(loop_site, site)
    }
}

impl super::product::VerifiedResolvedOwnerCoreV1 {
    /// Issues one resolver-owned Loop membership/frame product.
    ///
    /// This is the single constructor used by source-ledger consumers. It
    /// keeps the source token, frame, and scope/region pair together so a
    /// later relation cannot mix a frame from another owner or loop.
    pub(crate) fn issue_callable_loop_membership(
        &self,
        site: &SourceStmtSiteV1,
    ) -> Result<VerifiedCallableLoopMembershipV1, ResolvedLoopRegionLookupErrorV1> {
        let (source, scope_region) = self.resolved_loop_source_context(site)?;
        let frame = source.frame_key();
        Ok(VerifiedCallableLoopMembershipV1 {
            source,
            frame,
            scope_region,
        })
    }
}

impl VerifiedSemanticOwnerForestV1 {
    pub(crate) fn callable_source_ledger(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> Result<CallableSemanticSourceLedgerView<'_>, CallableSourceLedgerRejectV1> {
        CallableSemanticSourceLedgerView::from_forest(self, owner)
    }
}
