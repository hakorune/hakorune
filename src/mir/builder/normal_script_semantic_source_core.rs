//! Stable Script semantic source authority shared by every receipt family.

use crate::ast::ASTNode;
use crate::mir::compiler::source_projection::VerifiedSourceProjectionV1;
use crate::mir::resolved_semantics::{SemanticOwnerRootProfileV1, VerifiedSemanticOwnerForestV1};

/// The stable shared owner products. Receipt families may not add authority
/// here: they only authorize exact lowering descendants around this core.
#[derive(Debug)]
pub(super) struct ScriptSemanticSourceCoreV1<'source> {
    source: &'source ASTNode,
    forest: VerifiedSemanticOwnerForestV1,
    projection: VerifiedSourceProjectionV1,
    runtime_source_indices: Box<[usize]>,
}

#[derive(Debug)]
pub(super) struct ScriptSemanticSourcePreEffectCorePartsV1 {
    pub(super) forest: VerifiedSemanticOwnerForestV1,
    pub(super) projection: VerifiedSourceProjectionV1,
    pub(super) runtime_source_indices: Box<[usize]>,
}

impl ScriptSemanticSourcePreEffectCorePartsV1 {
    pub(super) fn forest(&self) -> &VerifiedSemanticOwnerForestV1 {
        &self.forest
    }
}

impl<'source> ScriptSemanticSourceCoreV1<'source> {
    pub(super) fn seal(
        source: &'source ASTNode,
        forest: VerifiedSemanticOwnerForestV1,
        runtime_source_indices: Box<[usize]>,
    ) -> Result<Self, String> {
        let projection = VerifiedSourceProjectionV1::seal_with_root_profile(
            source,
            &forest,
            SemanticOwnerRootProfileV1::Script,
        )
        .map_err(|error| format!("[mir/script-semantic/projection] {error}"))?;
        Ok(Self {
            source,
            forest,
            projection,
            runtime_source_indices,
        })
    }

    pub(super) fn source(&self) -> &'source ASTNode {
        self.source
    }

    pub(super) fn forest(&self) -> &VerifiedSemanticOwnerForestV1 {
        &self.forest
    }

    pub(super) fn bind_pre_effect_parts(
        source: &'source ASTNode,
        parts: ScriptSemanticSourcePreEffectCorePartsV1,
    ) -> Self {
        Self {
            source,
            forest: parts.forest,
            projection: parts.projection,
            runtime_source_indices: parts.runtime_source_indices,
        }
    }

    pub(super) fn into_pre_effect_parts(self) -> ScriptSemanticSourcePreEffectCorePartsV1 {
        ScriptSemanticSourcePreEffectCorePartsV1 {
            forest: self.forest,
            projection: self.projection,
            runtime_source_indices: self.runtime_source_indices,
        }
    }

    pub(super) fn projection(&self) -> &VerifiedSourceProjectionV1 {
        &self.projection
    }

    pub(super) fn runtime_source_indices(&self) -> &[usize] {
        &self.runtime_source_indices
    }

    /// The Script root as an owner input over this core's forest and projection.
    /// The addition law and the observations read it; the Script root
    /// lowering does not yet.
    pub(super) fn root_input(
        &self,
    ) -> Result<
        crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'_>,
        crate::mir::compiler::CanonicalLoweringErrorV1,
    > {
        crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1::for_script_root(
            self.source,
            &self.forest,
            &self.projection,
        )
    }
}

impl ScriptSemanticSourceCoreV1<'_> {
    /// Each Array local's holder, from the append-only groups App Main uses.
    pub(super) fn array_holders_v1(
        &self,
        ordinary: &crate::parser::ParserOrdinaryBoxSourceCoverageV1,
        brands: &crate::analysis::brand_program_declaration_catalog::VerifiedBrandProgramDeclarationCatalogV1,
    ) -> Result<Vec<crate::mir::resolved_semantics::NamedArrayHolderSourceLoanV1>, String> {
        let missing = |reason: &str| format!("[freeze:contract][mir/script-semantic/{reason}]");
        let input = self.root_input().map_err(|_| missing("root-input"))?;
        let shape = input.body_shape().ok_or_else(|| missing("body-shape"))?;
        let reads = crate::mir::resolved_semantics::OwnerSourceReadsV1::from_forest(input.forest(), input.owner())
            .ok_or_else(|| missing("source-proof"))?;
        Ok(crate::mir::resolved_semantics::NamedArrayAppendOnlySourceV1::issue_local_groups_v1(
            &reads, shape, ordinary, brands, &|_| true, &|_| None, &|_| None,
            crate::mir::resolved_semantics::CallableValueResultSourcesV1 {
                builtin_map_shape: Some(shape),
                ..Default::default()
            },
        ))
    }

    /// The Home walk of the Script root, with no declaration context: a
    /// Script has no parameter, field or selected callee to answer for, only
    /// the holders of its own Arrays.
    pub(super) fn home_walk_v1(
        &self,
        holders: &[crate::mir::resolved_semantics::NamedArrayHolderSourceLoanV1],
    ) -> Result<Result<crate::mir::resolved_control_flow::VerifiedFunctionCompletionV1, String>, String> {
        use crate::mir::resolved_control_flow::FunctionCompletionVerificationErrorV1 as Refusal;
        use crate::mir::resolved_semantics::home_new_prefix::{
            BorrowedCallActualRequestV1, BorrowedCallArgumentsV1, LocalFieldReadDemandV1,
            LocalFieldReadRequestV1,
        };
        let refuse = |reason: &str| format!("[freeze:contract][script-root/completion-{reason}]");
        let input = self.root_input().map_err(|_| refuse("input"))?;
        crate::mir::resolved_control_flow::verify_function_completion_with_new_homes_and_argument_observations_v1::<String>(
            input, None, &Default::default(), std::iter::empty(), None, None,
            &mut |_, _| Ok(false), &mut |_| Ok(false), &mut |_| Ok(None), &Default::default(),
            // A Script has no declared field: an empty batch is answered, any
            // field read is not.
            &mut |requests: &[LocalFieldReadRequestV1], _: LocalFieldReadDemandV1| {
                Ok(requests.is_empty().then(Vec::new))
            },
            &mut |site, request| Ok(match request {
                BorrowedCallActualRequestV1::NamedArrayHolderInitializer(binding) => holders
                    .iter()
                    .find(|holder| holder.binding() == binding && &holder.construction() == site)
                    .cloned()
                    .map(BorrowedCallArgumentsV1::NamedArrayHolderSource),
                BorrowedCallActualRequestV1::NamedArrayAppendStatement { binding, source }
                    if source.issued_append_v1(binding, site) =>
                {
                    Some(BorrowedCallArgumentsV1::NamedArrayHolderSource(source.clone()))
                }
                _ => None,
            }),
            &mut |_, _| Ok(false), &mut |_| Ok(None), &mut |_| Ok(None),
        )?
        .map(|(completion, ..)| Ok(completion))
        .or_else(|error| {
            let message = format!("{}: {error:?}", refuse("unverified"));
            match error {
                // Source shapes the walk has not moved: the caller decides.
                Refusal::NonTerminalReturn { .. }
                | Refusal::UnsupportedExitCardinality(_)
                | Refusal::UnsupportedExitSite(_) => Ok(Err(message)),
                _ => Err(message),
            }
        })
    }

    #[cfg(test)]
    pub(super) fn root_completion(
        &self,
        ordinary: &crate::parser::ParserOrdinaryBoxSourceCoverageV1,
        brands: &crate::analysis::brand_program_declaration_catalog::VerifiedBrandProgramDeclarationCatalogV1,
    ) -> Result<crate::mir::resolved_control_flow::VerifiedFunctionCompletionV1, String> {
        self.home_walk_v1(&self.array_holders_v1(ordinary, brands)?)?
    }
}

#[cfg(test)]
#[path = "normal_script_semantic_source_core_tests.rs"]
mod tests;
