//! Owner-closed input derived only from a verified resolved source unit.

use crate::mir::resolved_semantics::{
    FunctionOwnerIdV1,
    VerifiedCallableIndexV1, VerifiedResolvedBodyShapeInventoryV1,
    VerifiedResolvedOwnerCoreV1, VerifiedSemanticOwnerForestV1,
};

use super::lowering_input::{CanonicalLoweringErrorV1, VerifiedResolvedSourceUnitV1};
use super::source_projection::VerifiedSourceProjectionV1;
use super::source_view::FunctionSourceViewV1;

#[derive(Debug, Clone, Copy)]
pub(crate) struct ResolvedOwnerLoweringInputV1<'a> {
    owner: FunctionOwnerIdV1,
    local_new_targets: Option<&'a crate::mir::plugin_source_calls::NewSourceTargetsV1>,
    plugin_calls: Option<&'a crate::mir::plugin_source_calls::PluginSourceCallsV1>,
    source: FunctionSourceViewV1<'a>,
    core: &'a VerifiedResolvedOwnerCoreV1,
    forest: &'a VerifiedSemanticOwnerForestV1,
    body_shape: Option<&'a VerifiedResolvedBodyShapeInventoryV1>,
    callable_index: Option<&'a VerifiedCallableIndexV1>,
    normal_result:
        Option<&'a crate::mir::callable_result_representation::NormalCarrierResultPlanV1>,
    normal_integer_branches:
        Option<&'a crate::mir::callable_result_representation::NormalIntegerBranchesV1>,
    counted_direct_object: Option<hakorune_mir_defs::CanonicalObjectIdV1>,
}

impl VerifiedResolvedSourceUnitV1 {
    pub(crate) fn root_function_input(
        &self,
    ) -> Result<ResolvedOwnerLoweringInputV1<'_>, CanonicalLoweringErrorV1> {
        let input = ResolvedOwnerLoweringInputV1::from_exact_parts_without_callable(
            self.syntax_root(),
            self.forest(),
            self.projection(),
        )?;
        let body_shape = self.body_shape(input.owner()).ok_or_else(|| {
            CanonicalLoweringErrorV1::SourceUnitResolution {
                detail: "resolved_source_unit_body_shape_missing".to_string(),
            }
        })?;
        Ok(input.with_body_shape(body_shape))
    }
}

impl<'a> ResolvedOwnerLoweringInputV1<'a> {
    pub(in crate::mir) fn from_exact_parts_without_callable(
        syntax_root: &'a crate::ast::ASTNode,
        forest: &'a VerifiedSemanticOwnerForestV1,
        projection: &'a VerifiedSourceProjectionV1,
    ) -> Result<Self, CanonicalLoweringErrorV1> {
        let owner = &forest.root();
        let function =
            forest
                .owner(*owner)
                .ok_or_else(|| CanonicalLoweringErrorV1::SourceUnitResolution {
                    detail: "verified_forest_root_product_missing".to_string(),
                })?;
        let source = FunctionSourceViewV1::from_exact_parts(syntax_root, *owner, forest, projection);
        Self::from_root_parts(source, function.core(), forest, None)
    }

    /// The forest's Script root as an owner input. A Script is no declared
    /// callable, so every callable-only part stays absent. The addition law
    /// and the observations read it; the Script root lowering does not yet.
    pub(in crate::mir) fn for_script_root(
        syntax_root: &'a crate::ast::ASTNode,
        forest: &'a VerifiedSemanticOwnerForestV1,
        projection: &'a VerifiedSourceProjectionV1,
    ) -> Result<Self, CanonicalLoweringErrorV1> {
        let script = forest
            .semantic_owner(forest.root())
            .and_then(|product| product.as_script())
            .ok_or_else(|| CanonicalLoweringErrorV1::SourceUnitResolution {
                detail: "verified_forest_root_script_missing".to_string(),
            })?;
        let source = FunctionSourceViewV1::for_script_root(syntax_root, forest, projection);
        Self::from_root_parts(source, script.core(), forest, Some(script.body_shape()))
    }

    fn from_root_parts(
        source: Result<FunctionSourceViewV1<'a>, super::source_projection::SourceNavigationErrorV1>,
        core: &'a VerifiedResolvedOwnerCoreV1,
        forest: &'a VerifiedSemanticOwnerForestV1,
        body_shape: Option<&'a VerifiedResolvedBodyShapeInventoryV1>,
    ) -> Result<Self, CanonicalLoweringErrorV1> {
        let source = source.map_err(|error| CanonicalLoweringErrorV1::SourceNavigation {
            detail: error.to_string(),
        })?;
        Ok(Self {
            owner: source.owner(),
            local_new_targets: None,
            plugin_calls: None,
            source,
            core,
            forest,
            body_shape,
            callable_index: None,
            normal_result: None,
            normal_integer_branches: None,
            counted_direct_object: None,
        })
    }

    pub(crate) fn from_exact_parts_with_callable_index(
        syntax_root: &'a crate::ast::ASTNode,
        forest: &'a VerifiedSemanticOwnerForestV1,
        projection: &'a VerifiedSourceProjectionV1,
        callable_index: &'a VerifiedCallableIndexV1,
    ) -> Result<Self, CanonicalLoweringErrorV1> {
        let mut input = Self::from_exact_parts_without_callable(syntax_root, forest, projection)?;
        input.callable_index = Some(callable_index);
        Ok(input)
    }

    /// Project a retained semantic owner without re-resolving syntax or lending
    /// the enclosing callable's index to a nested function.
    pub(in crate::mir) fn for_owner(
        self,
        owner: FunctionOwnerIdV1,
        shape: &'a VerifiedResolvedBodyShapeInventoryV1,
    ) -> Result<Self, CanonicalLoweringErrorV1> {
        let function = self.forest.owner(owner).ok_or_else(||
            CanonicalLoweringErrorV1::SourceUnitResolution { detail: "resolved_input_owner_missing".into() })?;
        if shape.owner() != owner || shape.body_root() != &function.root_profile().body_root() {
            return Err(CanonicalLoweringErrorV1::SourceUnitResolution {
                detail: "resolved_input_owner_shape_mismatch".into(),
            });
        }
        let source = self.source.for_owner(owner).map_err(|error|
            CanonicalLoweringErrorV1::SourceNavigation { detail: error.to_string() })?;
        Ok(Self {
            owner, source, core: function.core(), forest: self.forest, body_shape: Some(shape),
            local_new_targets: self.local_new_targets.filter(|_| owner == self.owner),
            plugin_calls: self.plugin_calls.filter(|_| owner == self.owner),
            callable_index: if owner == self.owner { self.callable_index } else { None },
            normal_result: if owner == self.owner { self.normal_result } else { None },
            normal_integer_branches: if owner == self.owner { self.normal_integer_branches } else { None },
            counted_direct_object: self.counted_direct_object,
        })
    }

    pub(in crate::mir) fn with_counted_direct_object(
        mut self, object: Option<hakorune_mir_defs::CanonicalObjectIdV1>,
    ) -> Self {
        self.counted_direct_object = object;
        self
    }

    pub(in crate::mir) fn counted_direct_object(self) -> Option<hakorune_mir_defs::CanonicalObjectIdV1> {
        self.counted_direct_object
    }

    pub(in crate::mir) fn with_local_new_targets(
        mut self,
        targets: Option<&'a crate::mir::plugin_source_calls::NewSourceTargetsV1>,
    ) -> Self {
        self.local_new_targets = targets;
        self
    }

    pub(in crate::mir) fn local_new_target(
        self,
        site: &crate::mir::resolved_semantics::SourceExprSiteV1,
    ) -> Option<&'a crate::mir::plugin_source_calls::NewSourceTargetV1> {
        self.local_new_targets?.get(site)
    }

    pub(in crate::mir) fn with_plugin_calls(
        mut self,
        calls: Option<&'a crate::mir::plugin_source_calls::PluginSourceCallsV1>,
    ) -> Self {
        self.plugin_calls = calls;
        self
    }

    pub(in crate::mir) fn has_plugin_calls(self) -> bool {
        self.plugin_calls.is_some()
    }

    pub(in crate::mir) fn plugin_call(
        self,
        site: &crate::mir::resolved_semantics::SourceExprSiteV1,
    ) -> Option<&'a crate::mir::plugin_source_calls::PluginSourceCallV1> {
        self.plugin_calls?.get(site)
    }

    pub(crate) const fn owner(self) -> FunctionOwnerIdV1 {
        self.owner
    }

    pub(crate) const fn source(self) -> FunctionSourceViewV1<'a> {
        self.source
    }

    pub(crate) const fn core(self) -> &'a VerifiedResolvedOwnerCoreV1 {
        self.core
    }

    /// The core is the forest's own product for this owner, declared
    /// function or Script alike.
    pub(crate) fn core_is_forest_owner(self) -> bool {
        self.forest
            .semantic_owner(self.owner)
            .is_some_and(|owner| std::ptr::eq(owner.core(), self.core))
    }

    pub(crate) const fn forest(self) -> &'a VerifiedSemanticOwnerForestV1 {
        self.forest
    }

    pub(crate) const fn body_shape(
        self,
    ) -> Option<&'a VerifiedResolvedBodyShapeInventoryV1> {
        self.body_shape
    }

    pub(crate) fn reaches_source_site_v1(self, site: &crate::mir::resolved_semantics::SourceNodeSiteV1) -> bool {
        self.body_shape().is_none_or(|shape| shape.reaches_source_site_v1(site))
    }

    pub(in crate::mir) fn with_body_shape(
        mut self,
        body_shape: &'a VerifiedResolvedBodyShapeInventoryV1,
    ) -> Self {
        self.body_shape = Some(body_shape);
        self
    }

    pub(in crate::mir) fn with_normal_result(
        mut self,
        result: Option<&'a crate::mir::callable_result_representation::NormalCarrierResultPlanV1>,
        integer_branches: Option<
            &'a crate::mir::callable_result_representation::NormalIntegerBranchesV1,
        >,
    ) -> Self {
        self.normal_result = result;
        self.normal_integer_branches = integer_branches;
        self
    }

    pub(in crate::mir) fn normal_integer_comparisons_at_v1(
        self,
        statement: &crate::mir::resolved_semantics::SourceStmtSiteV1,
    ) -> &'a [crate::mir::callable_result_representation::NormalIntegerComparisonV1] {
        self.normal_integer_branches
            .and_then(|facts| facts.get(statement))
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub(in crate::mir) fn planned_carrier_return_v1(
        self, site: &crate::mir::resolved_semantics::SourceStmtSiteV1,
    ) -> Option<crate::mir::callable_result_representation::NormalReturnValueV1> {
        self.normal_result?.at(site)
    }

    /// The annotation names the Return destination's contract. It supplies no
    /// proof of the source expression or its physical value.
    pub(crate) fn declares_i64_result_v1(self) -> bool {
        use crate::mir::exact_trivial_scalar_abi::ExactTrivialScalarAbiV1;
        crate::mir::resolved_semantics::CallableFunctionSyntaxViewV1::from_function_ast(
            self.source().root(),
        )
        .and_then(|syntax| {
            syntax.header().return_type_name().and_then(ExactTrivialScalarAbiV1::classify)
        }) == Some(ExactTrivialScalarAbiV1::I64)
    }

    pub(crate) fn has_unannotated_result_v1(self) -> bool {
        crate::mir::resolved_semantics::CallableFunctionSyntaxViewV1::from_function_ast(
            self.source().root(),
        )
        .is_some_and(|syntax| syntax.header().return_type_name().is_none())
    }

    pub(crate) const fn callable_index(self) -> Option<&'a VerifiedCallableIndexV1> {
        self.callable_index
    }

}
