use crate::ast::ASTNode;
use crate::mir::CanonicalSourceBytesDigestV1;
use crate::runner::modes::common_util::resolve::MergedSourceLineageV1;
use hakorune_frontend_parser::parser::GrammarProfile;

use super::super::callable_contract_syntax::CallableContractSourceDispositionV1;
use super::super::callable_parameter_source::{
    borrow_callable_declaration_syntax_v1, with_parser_composite_source_loan_from_normal_authority,
    with_parser_normal_program_source_loan, ParserCallableDeclarationSyntaxLoanV1,
    ParserCallableParameterSourceCatalogV1, ParserCallableParameterSourceDispositionV1,
    ParserCallableSyntaxLoanErrorV1, ParserCompositeSourceLoanRejectV1,
    ParserCompositeSourceLoanV1, ParserNormalProgramSourceAuthorityDispositionV1,
    ParserNormalProgramSourceLoanRejectV1, ParserNormalProgramSourceLoanV1,
    ParserNormalRootExecutionSourceDispositionV1,
};
use super::super::callable_source_anchor::{
    DirectCallableDeclarationKindV1, PreparedCallableSourceV1,
};
use super::super::initial_callable_program_source::{
    declaration_at, InitialCallableFinalSlotV1, VerifiedInitialCallableProgramSourceV1,
};
use super::super::source_path::SourceProgramCallablePathV1;
use super::normal_root_execution_preservation::{
    ParserNormalRootExecutionPreservationIssuerV1, ParserNormalRootExecutionPreservationV1,
};
use super::ordinary_new_source::ParserOrdinaryBoxSourceCoverageV1;
use super::semantic_syntax_loan::{
    build_final_callable_semantic_syntax_loan_v1, FinalCallableSemanticSyntaxLoanErrorV1,
    FinalCallableSemanticSyntaxLoanV1,
};
use super::source_admission::ParserSourceAdmissionWitnessV1;
use super::transform::FinalCallableProgramSourceRejectV1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NormalCallableParserCompatibilityV1 {
    InterfaceBox,
    RecordBox,
    MixedProgram,
    TopLevelBuildGate,
    NoBoxDeclarations,
    NonProgram,
    UnsupportedCallableSource,
}

/// AST-free source identity carried beside one parser-issued callable source.
///
/// The parser product owns semantic coverage; this projection only preserves
/// the already-sealed read/parse identity for a later source-plan consumer.
/// It cannot be reconstructed from an AST, path, or Builder invocation.
#[derive(Debug)]
pub(crate) struct NormalParserSourceLineageV1 {
    source_identity: Box<str>,
    source_digest: CanonicalSourceBytesDigestV1,
    grammar_profile: GrammarProfile,
    utf8_len: usize,
    read_count: u8,
    parse_count: u8,
    merged_source_lineage: Option<MergedSourceLineageV1>,
    parser_invocation: Option<super::super::callable_parameter_source::ParserInvocationWitnessV1>,
    source_admission_witness: Option<ParserSourceAdmissionWitnessV1>,
    _seal: NormalParserSourceLineageSealV1,
}

#[derive(Debug)]
pub(crate) struct NormalParserSourceLineageSealV1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NormalParserSourceLineageErrorV1 {
    InvalidReadParseReceipt,
    EmptySourceIdentity,
    ParserInvocationMissing,
}

impl NormalParserSourceLineageV1 {
    pub(crate) fn issue(
        source_identity: impl Into<Box<str>>,
        source_digest: CanonicalSourceBytesDigestV1,
        grammar_profile: GrammarProfile,
        utf8_len: usize,
        read_count: u8,
        parse_count: u8,
    ) -> Result<Self, NormalParserSourceLineageErrorV1> {
        let source_identity = source_identity.into();
        if source_identity.is_empty() {
            return Err(NormalParserSourceLineageErrorV1::EmptySourceIdentity);
        }
        if read_count != 1 || parse_count != 1 {
            return Err(NormalParserSourceLineageErrorV1::InvalidReadParseReceipt);
        }
        Ok(Self {
            source_identity,
            source_digest,
            grammar_profile,
            utf8_len,
            read_count,
            parse_count,
            merged_source_lineage: None,
            parser_invocation: None,
            source_admission_witness: None,
            _seal: NormalParserSourceLineageSealV1,
        })
    }

    pub(crate) fn with_merged_source_lineage(mut self, lineage: MergedSourceLineageV1) -> Self {
        debug_assert!(self.merged_source_lineage.is_none());
        self.merged_source_lineage = Some(lineage);
        self
    }

    pub(crate) fn co_seal_parser_invocation(
        mut self,
        invocation: super::super::callable_parameter_source::ParserInvocationWitnessV1,
    ) -> Self {
        debug_assert!(self.parser_invocation.is_none());
        self.parser_invocation = Some(invocation);
        self
    }

    pub(crate) fn with_source_admission_witness(
        mut self,
        witness: ParserSourceAdmissionWitnessV1,
    ) -> Self {
        debug_assert!(self.source_admission_witness.is_none());
        self.source_admission_witness = Some(witness);
        self
    }

    pub(crate) fn source_identity(&self) -> &str {
        &self.source_identity
    }

    pub(crate) const fn source_digest(&self) -> CanonicalSourceBytesDigestV1 {
        self.source_digest
    }

    pub(crate) const fn grammar_profile(&self) -> GrammarProfile {
        self.grammar_profile
    }

    pub(crate) const fn utf8_len(&self) -> usize {
        self.utf8_len
    }

    pub(crate) const fn receipt_counts(&self) -> (u8, u8) {
        (self.read_count, self.parse_count)
    }

    pub(crate) fn merged_source_lineage(&self) -> Option<&MergedSourceLineageV1> {
        self.merged_source_lineage.as_ref()
    }

    pub(crate) fn parser_invocation_witness(
        &self,
    ) -> Option<&super::super::callable_parameter_source::ParserInvocationWitnessV1> {
        self.parser_invocation.as_ref()
    }

    pub(crate) fn source_admission_witness(&self) -> Option<&ParserSourceAdmissionWitnessV1> {
        self.source_admission_witness.as_ref()
    }
}

#[derive(Debug)]
pub(crate) enum ParsedNormalCallableProgramV1 {
    SourceBacked(PreparedNormalCallableProgramSourceV1),
    Compatibility {
        ast: ASTNode,
        cohort: NormalCallableParserCompatibilityV1,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::parser) enum NormalCallableParameterSourceRejectV1 {
    ForeignParser,
    MissingDirectMethod,
    DuplicateDirectMethod,
    UnexpectedDirectMethod,
    SyntaxMismatch,
    ConstructorSourceMissing,
    CompositeSourceCompatibilityLoss,
    MainAppEntryCompatibilityLoss,
}

#[derive(Debug)]
pub(crate) struct PreparedNormalCallableProgramSourceV1 {
    initial: VerifiedInitialCallableProgramSourceV1,
    parameter_source: ParserCallableParameterSourceDispositionV1,
    source_authority: ParserNormalProgramSourceAuthorityDispositionV1,
    normal_root_execution: ParserNormalRootExecutionSourceDispositionV1,
    ordinary_box_coverage: ParserOrdinaryBoxSourceCoverageV1,
}

/// Parser-owned boundary for the one final transform of a source-backed
/// callable program.
///
/// The session keeps the prepared source product attached while the macro
/// layer computes the transformed AST.  The final-source issuer is reachable
/// only through this session, so an unrelated AST cannot be paired with a
/// free-standing source product by a production caller.
#[derive(Debug)]
pub(crate) struct ParserNormalCallableTransformSessionV1 {
    initial: PreparedNormalCallableProgramSourceV1,
}

impl PreparedNormalCallableProgramSourceV1 {
    pub(in crate::parser) fn issue(
        initial: VerifiedInitialCallableProgramSourceV1,
        parameter_source: ParserCallableParameterSourceDispositionV1,
        source_authority: ParserNormalProgramSourceAuthorityDispositionV1,
        normal_root_execution: ParserNormalRootExecutionSourceDispositionV1,
        ordinary_box_coverage: ParserOrdinaryBoxSourceCoverageV1,
    ) -> Result<Self, NormalCallableParameterSourceRejectV1> {
        let candidate = Self {
            initial,
            parameter_source,
            source_authority,
            normal_root_execution,
            ordinary_box_coverage,
        };
        let error = if let ParserCallableParameterSourceDispositionV1::Complete(catalog) =
            &candidate.parameter_source
        {
            match validate_direct_parameter_coverage(candidate.initial.callable_rows(), catalog) {
                Err(error) => Some(error),
                Ok(()) => borrow_callable_declaration_syntax_v1(candidate.initial.ast(), catalog)
                    .err()
                    .map(|_| NormalCallableParameterSourceRejectV1::SyntaxMismatch),
            }
        } else {
            None
        }
        .or_else(|| {
            candidate
                .initial
                .constructor_source_is_missing()
                .then_some(NormalCallableParameterSourceRejectV1::ConstructorSourceMissing)
        });
        match error {
            Some(error) => {
                candidate.discard_at_named_transform_reject_terminal();
                Err(error)
            }
            None => Ok(candidate),
        }
    }

    pub(crate) fn ast(&self) -> &ASTNode {
        self.initial.ast()
    }

    pub(crate) fn begin_transform(self) -> ParserNormalCallableTransformSessionV1 {
        ParserNormalCallableTransformSessionV1 { initial: self }
    }

    pub(crate) fn discard_at_named_transform_reject_terminal(self) {
        let Self {
            initial,
            parameter_source,
            source_authority,
            normal_root_execution,
            ordinary_box_coverage,
        } = self;
        ParserNormalRootExecutionPreservationIssuerV1::discard_at_named_transform_reject_terminal(
            normal_root_execution,
        );
        drop((
            initial,
            parameter_source,
            source_authority,
            ordinary_box_coverage,
        ));
    }

    pub(crate) fn composite_source_is_ready(&self) -> bool {
        self.source_authority.composite_source_is_ready()
    }

    pub(super) fn into_transform_input(
        self,
    ) -> super::transform::PreparedNormalCallableTransformInputV1 {
        let (ast, sources, slots, callable_contract_sources, constructor_source) =
            self.initial.into_transform_parts();
        super::transform::PreparedNormalCallableTransformInputV1::issue(
            ast,
            sources,
            slots,
            callable_contract_sources,
            self.parameter_source,
            self.source_authority,
            constructor_source.expect("constructor source checked at issue"),
            self.normal_root_execution,
            self.ordinary_box_coverage,
        )
    }
}

impl ParserNormalCallableTransformSessionV1 {
    /// Finish an unchanged source-backed transform without accepting a raw AST.
    pub(crate) fn finish_exact(
        self,
    ) -> Result<VerifiedFinalCallableProgramSourceV1, FinalCallableProgramSourceRejectV1> {
        super::transform::issue_exact_callable_program_source_v1(self.initial)
    }

    /// Test-only transform hook for the parser preservation rejection matrix.
    #[cfg(test)]
    pub(super) fn finish_test_transform(
        self,
        transform: impl FnOnce(&ASTNode) -> ASTNode,
    ) -> Result<VerifiedFinalCallableProgramSourceV1, FinalCallableProgramSourceRejectV1> {
        let transformed = transform(self.initial.ast());
        super::transform::issue_test_callable_program_source_v1(self.initial, transformed)
    }
}

#[derive(Debug)]
pub(crate) struct VerifiedFinalCallableProgramSourceV1 {
    ast: ASTNode,
    sources: Box<[PreparedCallableSourceV1]>,
    slots: Box<[InitialCallableFinalSlotV1]>,
    callable_contract_sources: Box<[CallableContractSourceDispositionV1]>,
    parameter_source: ParserCallableParameterSourceDispositionV1,
    source_authority: ParserNormalProgramSourceAuthorityDispositionV1,
    constructor_source: super::super::constructor_source_catalog::ParserConstructorSourceCatalogV1,
    normal_root_execution: ParserNormalRootExecutionPreservationV1,
    ordinary_box_coverage: ParserOrdinaryBoxSourceCoverageV1,
    source_lineage: Option<NormalParserSourceLineageV1>,
    _lineage: ExactCallablePreservingTransformReceiptV1,
}

#[derive(Debug)]
struct ExactCallablePreservingTransformReceiptV1;

impl VerifiedFinalCallableProgramSourceV1 {
    pub(super) fn issue(
        ast: ASTNode,
        sources: Box<[PreparedCallableSourceV1]>,
        slots: Box<[InitialCallableFinalSlotV1]>,
        callable_contract_sources: Box<[CallableContractSourceDispositionV1]>,
        parameter_source: ParserCallableParameterSourceDispositionV1,
        source_authority: ParserNormalProgramSourceAuthorityDispositionV1,
        constructor_source: super::super::constructor_source_catalog::ParserConstructorSourceCatalogV1,
        normal_root_execution: ParserNormalRootExecutionPreservationV1,
        ordinary_box_coverage: ParserOrdinaryBoxSourceCoverageV1,
    ) -> Self {
        Self {
            ast,
            sources,
            slots,
            callable_contract_sources,
            parameter_source,
            source_authority,
            constructor_source,
            normal_root_execution,
            ordinary_box_coverage,
            source_lineage: None,
            _lineage: ExactCallablePreservingTransformReceiptV1,
        }
    }

    pub(crate) fn with_source_lineage(
        mut self,
        source_lineage: NormalParserSourceLineageV1,
    ) -> Self {
        debug_assert!(self.source_lineage.is_none());
        self.source_lineage = Some(source_lineage);
        self
    }

    pub(crate) fn source_lineage(&self) -> Option<&NormalParserSourceLineageV1> {
        self.source_lineage.as_ref()
    }

    pub(crate) fn parser_invocation_witness(
        &self,
    ) -> Option<&super::super::callable_parameter_source::ParserInvocationWitnessV1> {
        self.source_authority.invocation_witness()
    }

    pub(crate) fn ast(&self) -> &ASTNode {
        &self.ast
    }

    pub(crate) fn composite_source_is_ready(&self) -> bool {
        self.source_authority.composite_source_is_ready()
    }

    pub(crate) fn normal_root_execution(&self) -> &ParserNormalRootExecutionPreservationV1 {
        &self.normal_root_execution
    }

    pub(crate) fn ordinary_box_coverage(&self) -> &ParserOrdinaryBoxSourceCoverageV1 {
        &self.ordinary_box_coverage
    }

    pub(crate) fn discard_at_named_root_execution_terminal(self) {
        let Self {
            ast,
            sources,
            slots,
            callable_contract_sources,
            parameter_source,
            source_authority,
            constructor_source,
            normal_root_execution,
            ordinary_box_coverage,
            source_lineage,
            _lineage,
        } = self;
        normal_root_execution.discard_at_named_terminal();
        drop((
            ast,
            sources,
            slots,
            callable_contract_sources,
            parameter_source,
            source_authority,
            constructor_source,
            ordinary_box_coverage,
            source_lineage,
            _lineage,
        ));
    }

    /// Lend the parser-issued composite source at the final source owner.
    /// The higher-ranked callback keeps both the AST view and token view
    /// inside the named admission boundary.
    pub(crate) fn with_composite_source_loan<R>(
        &self,
        callback: impl for<'source> FnOnce(ParserCompositeSourceLoanV1<'source>) -> R,
    ) -> Result<R, ParserCompositeSourceLoanRejectV1> {
        with_parser_composite_source_loan_from_normal_authority(
            &self.source_authority,
            &self.ast,
            callback,
        )
    }

    pub(crate) fn with_normal_program_source_loan<R>(
        &self,
        callback: impl for<'source> FnOnce(ParserNormalProgramSourceLoanV1<'source>) -> R,
    ) -> Result<R, ParserNormalProgramSourceLoanRejectV1> {
        with_parser_normal_program_source_loan(
            &self.source_authority, &self.ast, &self.ordinary_box_coverage, callback)
    }

    pub(in crate::parser) fn callable_count(&self) -> usize {
        debug_assert_eq!(self.sources.len(), self.slots.len());
        self.sources.len()
    }

    /// Lend exact direct-method parameter syntax without allowing AST-backed
    /// declaration references to escape. Selected member-gate programs retain
    /// their callable anchors but deliberately return `Ok(None)` until their
    /// own exact parameter-source issuer exists.
    pub(crate) fn with_callable_parameter_syntax<R>(
        &self,
        callback: impl for<'source> FnOnce(
            &'source ParserCallableParameterSourceCatalogV1,
            ParserCallableDeclarationSyntaxLoanV1<'source>,
        ) -> R,
    ) -> Result<Option<R>, ParserCallableSyntaxLoanErrorV1> {
        let ParserCallableParameterSourceDispositionV1::Complete(catalog) = &self.parameter_source
        else {
            return Ok(None);
        };
        let loan = borrow_callable_declaration_syntax_v1(&self.ast, catalog)?;
        Ok(Some(callback(catalog, loan)))
    }

    /// Read the declaration from the immutable final slot used at batch issue.
    pub(crate) fn callable_declaration(&self, batch_slot: u32) -> Option<&ASTNode> {
        self.slots
            .get(usize::try_from(batch_slot).ok()?)
            .map(|&slot| declaration_at(&self.ast, slot))
    }

    /// Lend every final callable plus the exact parameter-source subset.
    ///
    /// Complete callable membership comes from the co-sealed anchors/slots.
    /// Parameter rows are only an exact partial projection and never define
    /// batch cardinality. The higher-ranked callback prevents AST references
    /// from escaping this final source owner.
    pub(crate) fn with_callable_semantic_syntax<R>(
        &self,
        callback: impl for<'source> FnOnce(FinalCallableSemanticSyntaxLoanV1<'source>) -> R,
    ) -> Result<R, FinalCallableSemanticSyntaxLoanErrorV1> {
        let loan = build_final_callable_semantic_syntax_loan_v1(
            &self.ast,
            &self.sources,
            &self.slots,
            &self.callable_contract_sources,
            &self.parameter_source,
        )?;
        Ok(callback(loan))
    }

    pub(crate) fn with_constructor_semantic_syntax<R>(
        &self,
        callback: impl for<'source> FnOnce(
            super::super::constructor_source_catalog::FinalConstructorSemanticSyntaxLoanV1<'source>,
        ) -> R,
    ) -> Result<
        R,
        super::super::constructor_source_catalog::FinalConstructorSemanticSyntaxLoanErrorV1,
    > {
        let loan = self
            .constructor_source
            .syntax_loan(&self.ast, &self.ordinary_box_coverage)?;
        Ok(callback(loan))
    }

    /// The caller supplies an opaque row, never a name/ordinal reconstruction.
    /// The AST borrow cannot escape this source owner, including no-Birth boxes.
    pub(crate) fn with_ordinary_box_syntax<R>(
        &self,
        row: &super::ParserOrdinaryBoxSourceRowV1,
        callback: impl for<'source> FnOnce(&'source ASTNode) -> R,
    ) -> Result<R, super::FinalCallableProgramSourceRejectV1> {
        let declaration = self
            .ordinary_box_coverage
            .declaration(row, &self.ast)
            .ok_or(super::FinalCallableProgramSourceRejectV1::OrdinaryBoxSourceChanged)?;
        Ok(callback(declaration))
    }
}

fn validate_direct_parameter_coverage(
    sources: &[PreparedCallableSourceV1],
    catalog: &ParserCallableParameterSourceCatalogV1,
) -> Result<(), NormalCallableParameterSourceRejectV1> {
    if sources
        .iter()
        .any(|source| !catalog.same_parser_brand(source.parser_brand()))
    {
        return Err(NormalCallableParameterSourceRejectV1::ForeignParser);
    }

    let expected = sources
        .iter()
        .filter_map(PreparedCallableSourceV1::direct)
        .filter(|source| {
            matches!(
                source.path(),
                SourceProgramCallablePathV1::BoxMethod { gate_path, .. }
                    if gate_path.is_empty()
            )
        })
        .collect::<Vec<_>>();
    if expected.len() != catalog.declarations().len() {
        return Err(if expected.len() > catalog.declarations().len() {
            NormalCallableParameterSourceRejectV1::MissingDirectMethod
        } else {
            NormalCallableParameterSourceRejectV1::UnexpectedDirectMethod
        });
    }

    for declaration in catalog.declarations() {
        let mut matches = expected
            .iter()
            .copied()
            .filter(|source| direct_source_matches_parameter_declaration(source, declaration));
        if matches.next().is_none() {
            return Err(NormalCallableParameterSourceRejectV1::UnexpectedDirectMethod);
        }
        if matches.next().is_some() {
            return Err(NormalCallableParameterSourceRejectV1::DuplicateDirectMethod);
        }
    }
    Ok(())
}

pub(super) fn direct_source_matches_parameter_declaration(
    source: &super::super::callable_source_anchor::PreparedDirectCallableSourceV1,
    declaration: &super::super::callable_parameter_source::ParserCallableParameterDeclarationSourceV1,
) -> bool {
    let SourceProgramCallablePathV1::BoxMethod {
        declaration: source_box,
        gate_path,
        member_ordinal,
    } = source.path();
    if !gate_path.is_empty()
        || source_box.compatibility_box_path() != declaration.source_site().box_site().path()
        || *member_ordinal != declaration.source_member_ordinal()
    {
        return false;
    }
    matches!(
        (source.kind(), declaration.kind()),
        (
            DirectCallableDeclarationKindV1::StaticBoxMethod,
            super::super::callable_parameter_source::ParserCallableDeclarationKindV1::StaticBoxMethod
        ) | (
            DirectCallableDeclarationKindV1::InstanceBoxMethod,
            super::super::callable_parameter_source::ParserCallableDeclarationKindV1::InstanceBoxMethod
        )
    )
}
