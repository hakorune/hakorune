use std::sync::Arc;

use crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1;
use crate::mir::compiler::source_projection::VerifiedSourceProjectionV1;
use crate::mir::resolved_semantics::{
    DeclaredInstanceCallEffectSourceDispositionV1, DeclaredInstanceCallSourceDispositionV1,
    FunctionOriginV1, FunctionOwnerIdV1, VerifiedResolvedBlockExpressionExpectationV1,
    VerifiedResolvedBodyShapeInventoryV1, VerifiedResolvedFunctionV1,
    VerifiedSemanticOwnerForestV1,
};
use crate::mir::CanonicalLoweringErrorV1;
use crate::parser::{
    CallableDeclarationIdentityV1, CallableMethodSourceObservationV1,
    ParserNormalProgramSourceLoanRejectV1, ParserNormalProgramSourceLoanV1,
};
use crate::parser::{FinalCallableSemanticSyntaxLoanErrorV1, VerifiedFinalCallableProgramSourceV1};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResolvedCallableDeclarationModeV1 {
    StaticBoxMethod,
    InstanceBoxMethod,
}

/// Declaration-only read support resolved once against its own function arena.
/// Return compatibility and executable borrow permissions are downstream proofs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResolvedCallableBorrowedResultSupportV1 {
    Receiver { binding: crate::mir::resolved_semantics::BindingRefV1 },
    Formal { binding: crate::mir::resolved_semantics::BindingRefV1, ordinal: u32 },
}

#[derive(Debug)]
pub(crate) struct ResolvedCallableBorrowedResultDeclarationV1 {
    pub(super) owner: FunctionOwnerIdV1,
    pub(super) declared_type: Box<str>,
    pub(super) support: ResolvedCallableBorrowedResultSupportV1,
}
impl ResolvedCallableBorrowedResultDeclarationV1 {
    pub(crate) fn same_source(a: Option<&Arc<Self>>, b: Option<&Arc<Self>>) -> bool {
        match (a, b) { (None, None) => true, (Some(a), Some(b)) => Arc::ptr_eq(a, b), _ => false }
    }
    pub(crate) const fn owner(&self) -> FunctionOwnerIdV1 { self.owner }
    pub(crate) fn declared_type(&self) -> &str { &self.declared_type }
    pub(crate) const fn support(&self) -> ResolvedCallableBorrowedResultSupportV1 { self.support }
}

#[derive(Debug)]
pub(super) struct VerifiedResolvedCallableSemanticRowV1 {
    pub(super) batch_slot: u32,
    pub(super) identity: CallableDeclarationIdentityV1,
    pub(super) mode: ResolvedCallableDeclarationModeV1,
    pub(super) parameter_count: u32,
    pub(super) owner: FunctionOwnerIdV1,
    pub(super) function_origin: FunctionOriginV1,
    pub(super) forest: VerifiedSemanticOwnerForestV1,
    pub(super) body_shape: Arc<VerifiedResolvedBodyShapeInventoryV1>,
    // Original non-root shapes; the root's existing Arc remains its sole owner.
    pub(super) nested_body_shapes: std::collections::BTreeMap<FunctionOwnerIdV1, VerifiedResolvedBodyShapeInventoryV1>,
    pub(super) block_expr_expectation: VerifiedResolvedBlockExpressionExpectationV1,
    pub(super) projection: VerifiedSourceProjectionV1,
    pub(super) method_source_observation: Option<CallableMethodSourceObservationV1>,
    pub(super) borrowed_result: Option<Arc<ResolvedCallableBorrowedResultDeclarationV1>>,
    pub(super) receiver_transfer: crate::parser::callable_parameter_source::ParserTransferKindV1,
    pub(super) declared_result_type: Option<crate::ast::TypeReferenceV1>,
    /// The declared result names exactly one box of the source (name resolution, never spelling).
    pub(super) declared_result_box: Option<(Box<str>, bool)>,
}

#[derive(Debug)]
pub(crate) struct VerifiedResolvedCallableSemanticBatchV1 {
    pub(super) source: VerifiedFinalCallableProgramSourceV1,
    pub(super) rows: Box<[VerifiedResolvedCallableSemanticRowV1]>,
    /// One resolver-issued source-unit index may be lent to eligible selected
    /// roots. The optional slot preserves the existing App Main direct-call
    /// loan without copying the index into a second field. Nested owners never
    /// receive this product.
    pub(super) callable_index: Option<crate::mir::resolved_semantics::VerifiedCallableIndexV1>,
    pub(super) main_callable_slot: Option<u32>,
    pub(super) has_app_main_free_static_candidate: bool,
    /// Resolver-owned source relation for exact root `me.method(...)` calls.
    /// This is facts-only; target, receiver ValueId, effects, and ABI remain
    /// downstream responsibilities.
    pub(super) declared_instance_call_source: DeclaredInstanceCallSourceDispositionV1,
    /// Resolver-owned semantic effect facts for the exact relation. This is
    /// separate from target, receiver, ABI, and physical publication.
    pub(super) declared_instance_call_effect_source: DeclaredInstanceCallEffectSourceDispositionV1,
}

/// Selected-callable identity transport for downstream scoped loans.
///
/// This is a copied opaque identity view, not a lookup key or semantic
/// authority.  It carries no AST, batch slot, or resolver allocation handle;
/// the batch row remains the sole issuer.
#[derive(Debug, Clone)]
pub(crate) struct VerifiedResolvedCallableSourceIdentityV1 {
    identity: CallableDeclarationIdentityV1,
    mode: ResolvedCallableDeclarationModeV1,
    owner: FunctionOwnerIdV1,
    _function_origin: FunctionOriginV1,
    method_source_observation: Option<CallableMethodSourceObservationV1>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct VerifiedResolvedCallableSemanticDeclarationRefV1<'batch> {
    row: &'batch VerifiedResolvedCallableSemanticRowV1,
}

#[derive(Debug)]
pub(crate) struct VerifiedResolvedCallableSemanticBatchRefV1<'batch> {
    rows: Box<[VerifiedResolvedCallableSemanticRowRefV1<'batch>]>,
}

/// More than one batch declaration shares one function owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AmbiguousDeclarationOwnerV1;

#[derive(Debug)]
pub(crate) struct VerifiedResolvedCallableSemanticRowRefV1<'batch> {
    semantic: &'batch VerifiedResolvedCallableSemanticRowV1,
    function: &'batch VerifiedResolvedFunctionV1,
    body_shape: &'batch Arc<VerifiedResolvedBodyShapeInventoryV1>,
    parameters: Option<Box<[VerifiedResolvedCallableParameterSourceRefV1<'batch>]>>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct VerifiedResolvedCallableParameterSourceRefV1<'batch> {
    ordinal: u32,
    name: &'batch str,
    declared_type_name: Option<&'batch str>,
    transfer: crate::parser::callable_parameter_source::ParserParameterTransferSyntaxV1,
    type_reference: Option<&'batch crate::ast::TypeReferenceV1>,
}

impl VerifiedResolvedCallableSemanticBatchV1 {
    pub(crate) fn source_ast(&self) -> &crate::ast::ASTNode {
        self.source.ast()
    }

    pub(crate) fn declared_instance_call_source(&self) -> &DeclaredInstanceCallSourceDispositionV1 {
        &self.declared_instance_call_source
    }

    pub(crate) fn declared_instance_call_effect_source(
        &self,
    ) -> &DeclaredInstanceCallEffectSourceDispositionV1 {
        &self.declared_instance_call_effect_source
    }

    pub(crate) fn ordinary_box_coverage(
        &self,
    ) -> &crate::parser::ParserOrdinaryBoxSourceCoverageV1 {
        self.source.ordinary_box_coverage()
    }

    /// Borrow the parser-owned whole-Program source authority together with
    /// the batch-owned AST. The HRTB keeps the paired source/AST cursor inside
    /// the caller that owns the next source-bound admission.
    pub(crate) fn with_normal_program_source_loan<R>(
        &self,
        callback: impl for<'source> FnOnce(ParserNormalProgramSourceLoanV1<'source>) -> R,
    ) -> Result<R, ParserNormalProgramSourceLoanRejectV1> {
        self.source.with_normal_program_source_loan(callback)
    }

    pub(crate) fn with_ordinary_box_syntax<R>(
        &self,
        row: &crate::parser::ParserOrdinaryBoxSourceRowV1,
        callback: impl for<'source> FnOnce(&'source crate::ast::ASTNode) -> R,
    ) -> Result<R, crate::parser::FinalCallableProgramSourceRejectV1> {
        self.source.with_ordinary_box_syntax(row, callback)
    }

    /// Borrow the batch-owned BlockExpr expectation without reconstructing a
    /// count or opening another resolver traversal.
    pub(crate) fn block_expr_expectation(
        &self,
        batch_slot: u32,
    ) -> Result<
        &VerifiedResolvedBlockExpressionExpectationV1,
        ResolvedCallableSemanticBatchLoanErrorV1,
    > {
        let index = usize::try_from(batch_slot)
            .map_err(|_| ResolvedCallableSemanticBatchLoanErrorV1::MissingSourceRow)?;
        self.rows
            .get(index)
            .filter(|row| row.batch_slot == batch_slot)
            .map(|row| &row.block_expr_expectation)
            .ok_or(ResolvedCallableSemanticBatchLoanErrorV1::MissingSourceRow)
    }

    /// The original Main import check was scoped by the presence of an exact
    /// header anywhere in the batch. File mode retains that scope independently
    /// of whether it can issue the bare FreeStatic index.
    pub(crate) fn has_app_main_free_static_candidate(&self) -> bool {
        self.has_app_main_free_static_candidate
    }

    pub(crate) fn main_callable_index(
        &self,
    ) -> Option<(
        u32,
        &crate::mir::resolved_semantics::VerifiedCallableIndexV1,
    )> {
        self.main_callable_slot.zip(self.callable_index.as_ref())
    }

    /// Borrow the resolver-issued source-unit index shared by eligible
    /// selected roots. No row can mint or replace this product.
    pub(crate) fn callable_index(
        &self,
    ) -> Option<&crate::mir::resolved_semantics::VerifiedCallableIndexV1> {
        self.callable_index.as_ref()
    }

    pub(crate) fn declarations(
        &self,
    ) -> impl ExactSizeIterator<Item = VerifiedResolvedCallableSemanticDeclarationRefV1<'_>> {
        self.rows
            .iter()
            .map(|row| VerifiedResolvedCallableSemanticDeclarationRefV1 { row })
    }

    /// The one declaration owned by `owner`: `Ok(None)` when absent, `Err`
    /// when the owner is declared more than once.
    pub(crate) fn unique_declaration_for_owner(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> Result<Option<VerifiedResolvedCallableSemanticDeclarationRefV1<'_>>, AmbiguousDeclarationOwnerV1> {
        let mut rows = self.declarations().filter(|row| row.owner() == owner);
        let first = rows.next();
        if rows.next().is_some() { Err(AmbiguousDeclarationOwnerV1) } else { Ok(first) }
    }

    pub(crate) fn with_lowering_input<R>(
        &self,
        batch_slot: u32,
        callback: impl for<'source> FnOnce(ResolvedFunctionLoweringInputV1<'source>) -> R,
    ) -> Result<R, ResolvedCallableSemanticBatchLoanErrorV1> {
        self.with_lowering_input_and_method_source(batch_slot, |input, _| callback(input))
    }

    /// Borrow any original function owner in this declaration's same forest.
    /// A nested source loan is not a selected callable or execution admission.
    pub(crate) fn with_owner_lowering_input<R>(
        &self,
        batch_slot: u32,
        owner: FunctionOwnerIdV1,
        callback: impl for<'source> FnOnce(ResolvedFunctionLoweringInputV1<'source>) -> R,
    ) -> Result<R, ResolvedCallableSemanticBatchLoanErrorV1> {
        self.with_lowering_input(batch_slot, |root| {
            if owner == root.owner() { return Ok(callback(root)); }
            let row = self.rows.get(batch_slot as usize)
                .filter(|row| row.batch_slot == batch_slot)
                .ok_or(ResolvedCallableSemanticBatchLoanErrorV1::MissingSourceRow)?;
            let shape = row.nested_body_shapes.get(&owner)
                .ok_or(ResolvedCallableSemanticBatchLoanErrorV1::OwnerMismatch)?;
            let input = root.for_owner(owner, shape).map_err(|error|
                ResolvedCallableSemanticBatchLoanErrorV1::LoweringInput { _error: error })?;
            Ok(callback(input))
        })?
    }

    pub(crate) fn with_lowering_input_and_source_identity<R>(
        &self,
        batch_slot: u32,
        callback: impl for<'source> FnOnce(
            ResolvedFunctionLoweringInputV1<'source>,
            VerifiedResolvedCallableSourceIdentityV1,
        ) -> R,
    ) -> Result<R, ResolvedCallableSemanticBatchLoanErrorV1> {
        let index = usize::try_from(batch_slot)
            .map_err(|_| ResolvedCallableSemanticBatchLoanErrorV1::MissingSourceRow)?;
        let semantic = self
            .rows
            .get(index)
            .filter(|row| row.batch_slot == batch_slot)
            .ok_or(ResolvedCallableSemanticBatchLoanErrorV1::MissingSourceRow)?;
        let identity = VerifiedResolvedCallableSourceIdentityV1 {
            identity: semantic.identity.clone(),
            mode: semantic.mode,
            owner: semantic.owner,
            _function_origin: semantic.function_origin,
            method_source_observation: semantic.method_source_observation.clone(),
        };
        self.with_lowering_input(batch_slot, |input| callback(input, identity))
    }

    pub(crate) fn with_lowering_input_and_method_source<R>(
        &self,
        batch_slot: u32,
        callback: impl for<'source> FnOnce(
            ResolvedFunctionLoweringInputV1<'source>,
            Option<CallableMethodSourceObservationV1>,
        ) -> R,
    ) -> Result<R, ResolvedCallableSemanticBatchLoanErrorV1> {
        let index = usize::try_from(batch_slot)
            .map_err(|_| ResolvedCallableSemanticBatchLoanErrorV1::MissingSourceRow)?;
        let semantic = self
            .rows
            .get(index)
            .filter(|row| row.batch_slot == batch_slot)
            .ok_or(ResolvedCallableSemanticBatchLoanErrorV1::MissingSourceRow)?;

        self.source
            .with_callable_semantic_syntax(|loan| {
                let syntax = loan
                    .rows()
                    .get(index)
                    .filter(|row| row.batch_slot() == batch_slot)
                    .ok_or(ResolvedCallableSemanticBatchLoanErrorV1::SourceCoverage)?;
                let input = self.lowering_input_from_syntax(semantic, syntax.declaration())?;
                Ok(callback(input, semantic.method_source_observation.clone()))
            })
            .map_err(
                |error| ResolvedCallableSemanticBatchLoanErrorV1::ParserSyntax { _error: error },
            )?
    }

    /// Walk the same lowering inputs with one parser loan. Each visited row
    /// keeps the individual input checks and callers can stop at the first veto.
    pub(crate) fn try_for_each_lowering_input<B>(
        &self,
        mut visit: impl for<'source> FnMut(u32, ResolvedFunctionLoweringInputV1<'source>) -> std::ops::ControlFlow<B>,
    ) -> Result<std::ops::ControlFlow<B>, ResolvedCallableSemanticBatchLoanErrorV1> {
        use std::ops::ControlFlow;
        self.source
            .with_callable_semantic_syntax(|loan| {
                for (index, semantic) in self.rows.iter().enumerate() {
                    if usize::try_from(semantic.batch_slot).ok() != Some(index) {
                        return Err(ResolvedCallableSemanticBatchLoanErrorV1::MissingSourceRow);
                    }
                    let syntax = loan.rows().get(index)
                        .filter(|row| row.batch_slot() == semantic.batch_slot)
                        .ok_or(ResolvedCallableSemanticBatchLoanErrorV1::SourceCoverage)?;
                    let input = self.lowering_input_from_syntax(semantic, syntax.declaration())?;
                    if let ControlFlow::Break(result) = visit(semantic.batch_slot, input) {
                        return Ok(ControlFlow::Break(result));
                    }
                }
                Ok(ControlFlow::Continue(()))
            })
            .map_err(|error| ResolvedCallableSemanticBatchLoanErrorV1::ParserSyntax { _error: error })?
    }

    fn lowering_input_from_syntax<'source>(
        &'source self,
        semantic: &'source VerifiedResolvedCallableSemanticRowV1,
        declaration: &'source crate::ast::ASTNode,
    ) -> Result<ResolvedFunctionLoweringInputV1<'source>, ResolvedCallableSemanticBatchLoanErrorV1> {
        let callable_index = self.callable_index.as_ref().filter(|index| {
            self.main_callable_slot == Some(semantic.batch_slot)
                || index.header_for_owner(semantic.owner).is_some()
        });
        let input = match callable_index {
            Some(index) => ResolvedFunctionLoweringInputV1::from_exact_parts_with_callable_index(
                declaration, &semantic.forest, &semantic.projection, index,
            ),
            None => ResolvedFunctionLoweringInputV1::from_exact_parts_without_callable(
                declaration, &semantic.forest, &semantic.projection,
            ),
        }
        .map_err(|error| ResolvedCallableSemanticBatchLoanErrorV1::LoweringInput { _error: error })?;
        if input.owner() != semantic.owner {
            return Err(ResolvedCallableSemanticBatchLoanErrorV1::OwnerMismatch);
        }
        Ok(input.with_body_shape(&semantic.body_shape))
    }

    pub(crate) fn with_declaration_semantics<R>(
        &self,
        callback: impl for<'source> FnOnce(VerifiedResolvedCallableSemanticBatchRefV1<'source>) -> R,
    ) -> Result<R, ResolvedCallableSemanticBatchLoanErrorV1> {
        self.source
            .with_callable_semantic_syntax(|loan| {
                if loan.rows().len() != self.rows.len() {
                    return Err(ResolvedCallableSemanticBatchLoanErrorV1::SourceCoverage);
                }
                let mut rows = Vec::with_capacity(self.rows.len());
                for (index, (syntax, semantic)) in
                    loan.rows().iter().zip(self.rows.iter()).enumerate()
                {
                    let batch_slot = u32::try_from(index)
                        .map_err(|_| ResolvedCallableSemanticBatchLoanErrorV1::SourceCoverage)?;
                    if syntax.batch_slot() != batch_slot
                        || semantic.batch_slot != batch_slot
                        || !syntax.identity().same_as(&semantic.identity)
                        || syntax.parameters().is_some_and(|parameters| {
                            parameters.len()
                                != usize::try_from(semantic.parameter_count).unwrap_or(usize::MAX)
                        })
                    {
                        return Err(ResolvedCallableSemanticBatchLoanErrorV1::SourceCoverage);
                    }
                    let function = semantic
                        .forest
                        .owner(semantic.owner)
                        .ok_or(ResolvedCallableSemanticBatchLoanErrorV1::OwnerMismatch)?;
                    if semantic.body_shape.owner() != semantic.owner {
                        return Err(ResolvedCallableSemanticBatchLoanErrorV1::OwnerMismatch);
                    }
                    if function.function_origin() != semantic.function_origin {
                        return Err(ResolvedCallableSemanticBatchLoanErrorV1::OwnerMismatch);
                    }
                    if semantic.block_expr_expectation.owner() != semantic.owner
                        || semantic.block_expr_expectation.function_origin()
                            != semantic.function_origin
                        || semantic.block_expr_expectation.body_root()
                            != *semantic.body_shape.body_root()
                    {
                        return Err(ResolvedCallableSemanticBatchLoanErrorV1::OwnerMismatch);
                    }
                    let parameters = syntax.parameters().map(|parameters| {
                        parameters
                            .iter()
                            .map(|parameter| VerifiedResolvedCallableParameterSourceRefV1 {
                                ordinal: parameter.ordinal(),
                                name: parameter.name(),
                                declared_type_name: parameter.declared_type_name(),
                                transfer: parameter.transfer(),
                                type_reference: parameter.type_reference(),
                            })
                            .collect::<Vec<_>>()
                            .into_boxed_slice()
                    });
                    rows.push(VerifiedResolvedCallableSemanticRowRefV1 {
                        semantic,
                        function,
                        body_shape: &semantic.body_shape,
                        parameters,
                    });
                }
                Ok(callback(VerifiedResolvedCallableSemanticBatchRefV1 {
                    rows: rows.into_boxed_slice(),
                }))
            })
            .map_err(
                |error| ResolvedCallableSemanticBatchLoanErrorV1::ParserSyntax { _error: error },
            )?
    }
}

impl VerifiedResolvedCallableSourceIdentityV1 {
    pub(crate) fn identity(&self) -> &CallableDeclarationIdentityV1 {
        &self.identity
    }

    pub(crate) const fn mode(&self) -> ResolvedCallableDeclarationModeV1 {
        self.mode
    }

    pub(crate) const fn owner(&self) -> FunctionOwnerIdV1 {
        self.owner
    }

    pub(crate) fn method_source_observation(&self) -> Option<&CallableMethodSourceObservationV1> {
        self.method_source_observation.as_ref()
    }
}

impl VerifiedResolvedCallableSemanticBatchRefV1<'_> {
    pub(crate) fn declarations(&self) -> &[VerifiedResolvedCallableSemanticRowRefV1<'_>] {
        &self.rows
    }
}

impl VerifiedResolvedCallableSemanticRowRefV1<'_> {
    pub(crate) fn declared_result_type(&self) -> Option<&crate::ast::TypeReferenceV1> { self.semantic.declared_result_type.as_ref() }

    pub(crate) fn receiver_transfer(&self) -> crate::parser::callable_parameter_source::ParserTransferKindV1 { self.semantic.receiver_transfer }
    pub(crate) fn identity(&self) -> &CallableDeclarationIdentityV1 {
        &self.semantic.identity
    }

    pub(crate) const fn batch_slot(&self) -> u32 {
        self.semantic.batch_slot
    }

    pub(crate) const fn mode(&self) -> ResolvedCallableDeclarationModeV1 {
        self.semantic.mode
    }

    pub(crate) const fn owner(&self) -> FunctionOwnerIdV1 {
        self.semantic.owner
    }

    pub(crate) const fn function_origin(&self) -> FunctionOriginV1 {
        self.semantic.function_origin
    }

    pub(crate) const fn function(&self) -> &VerifiedResolvedFunctionV1 {
        self.function
    }

    pub(crate) fn body_shape(&self) -> &VerifiedResolvedBodyShapeInventoryV1 {
        self.body_shape.as_ref()
    }

    pub(crate) fn parameters(&self) -> Option<&[VerifiedResolvedCallableParameterSourceRefV1<'_>]> {
        self.parameters.as_deref()
    }

    pub(crate) fn borrowed_result(&self) -> Option<&Arc<ResolvedCallableBorrowedResultDeclarationV1>> {
        self.semantic.borrowed_result.as_ref()
    }

    #[cfg(test)]
    pub(crate) fn with_source_ledger<R>(
        &self,
        callback: impl for<'source> FnOnce(
            crate::mir::resolved_semantics::CallableSemanticSourceLedgerView<'source>,
        ) -> R,
    ) -> Result<R, crate::mir::resolved_semantics::CallableSourceLedgerRejectV1> {
        self.semantic
            .forest
            .callable_source_ledger(self.owner())
            .map(callback)
    }
}

impl<'batch> VerifiedResolvedCallableParameterSourceRefV1<'batch> {
    pub(crate) const fn ordinal(self) -> u32 {
        self.ordinal
    }

    pub(crate) fn type_reference(self) -> Option<&'batch crate::ast::TypeReferenceV1> { self.type_reference }

    pub(crate) const fn transfer(self) -> crate::parser::callable_parameter_source::ParserParameterTransferSyntaxV1 {
        self.transfer
    }

    pub(crate) const fn declared_type_name(&self) -> Option<&str> {
        self.declared_type_name
    }

    pub(crate) const fn name(&self) -> &str {
        self.name
    }
}

impl VerifiedResolvedCallableSemanticDeclarationRefV1<'_> {
    /// O1: the box a declared result `: P` resolves to, when `P` names one declared box.
    pub(crate) fn declared_result_box(&self) -> Option<&str> {
        self.declared_object_result().map(|(class, _)| class.as_ref())
    }

    pub(crate) fn declared_object_result(&self) -> Option<&(Box<str>, bool)> {
        self.row.declared_result_box.as_ref()
    }

    pub(crate) fn borrowed_result(&self) -> Option<&Arc<ResolvedCallableBorrowedResultDeclarationV1>> {
        self.row.borrowed_result.as_ref()
    }

    pub(crate) fn identity(&self) -> &CallableDeclarationIdentityV1 {
        &self.row.identity
    }

    pub(crate) fn same_declaration_identity(
        self,
        identity: &CallableDeclarationIdentityV1,
    ) -> bool {
        self.row.identity.same_as(identity)
    }

    pub(crate) const fn batch_slot(self) -> u32 {
        self.row.batch_slot
    }

    pub(crate) const fn mode(self) -> ResolvedCallableDeclarationModeV1 {
        self.row.mode
    }

    pub(crate) const fn receiver_transfer(
        self,
    ) -> crate::parser::callable_parameter_source::ParserTransferKindV1 {
        self.row.receiver_transfer
    }

    pub(crate) const fn parameter_count(self) -> u32 {
        self.row.parameter_count
    }

    pub(crate) const fn owner(self) -> FunctionOwnerIdV1 {
        self.row.owner
    }

    pub(crate) const fn function_origin(self) -> FunctionOriginV1 {
        self.row.function_origin
    }

    pub(crate) fn body_shape(&self) -> &VerifiedResolvedBodyShapeInventoryV1 {
        &self.row.body_shape
    }

    /// The declared class of one named-construction source row, from the
    /// callable's own resolved-expression inventory via the callable
    /// source ledger — the sole issuer; a missing row returns `None`,
    /// never a fallback.
    pub(crate) fn construction_class(
        &self,
        site: &crate::mir::resolved_semantics::SourceExprSiteV1,
    ) -> Option<Box<str>> {
        self.row
            .forest
            .callable_source_ledger(self.row.owner)
            .ok()?
            .construction_source(site)
            .map(|row| row.class().into())
    }
}

#[derive(Debug)]
pub(crate) enum ResolvedCallableSemanticBatchLoanErrorV1 {
    ParserSyntax {
        _error: FinalCallableSemanticSyntaxLoanErrorV1,
    },
    MissingSourceRow,
    SourceCoverage,
    LoweringInput {
        _error: CanonicalLoweringErrorV1,
    },
    OwnerMismatch,
}
