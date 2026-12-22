//! Typed Script boundaries which retain their existing operational terminal.

use super::program_root_work_plan::ScriptTailV1;
use crate::ast::ASTNode;
use crate::mir::resolved_semantics::{
    BindingRefV1, ScriptDiagnosticBoundaryV1, ScriptRootRuntimeDispositionV1,
    ScriptRootSemanticDispositionV1, ScriptTransferredBoundaryV1, SourceBindingSiteV1,
    SourcePathSegmentV1, SourceStmtSiteV1, VerifiedResolvedScriptV1, VerifiedScriptRootDemandWindowV1,
};

#[derive(Debug)]
pub(super) struct ScriptBoundaryReceiptPackV1 {
    outbox_materializations: Box<[VerifiedScriptOutboxMaterializationV1]>,
    _static_const_completions: Box<[VerifiedScriptStaticConstCompletionV1]>,
    runtime_source_indices: Box<[usize]>,
    tail: ScriptTailV1,
}

#[derive(Debug)]
pub(super) struct VerifiedScriptStaticConstCompletionV1 {
    pub(super) _site: SourceStmtSiteV1,
}

#[derive(Debug)]
pub(super) struct VerifiedScriptOutboxMaterializationV1 {
    pub(super) site: SourceStmtSiteV1,
    pub(super) bindings: Box<[BindingRefV1]>,
}

impl ScriptBoundaryReceiptPackV1 {
    pub(super) fn seal(
        source: &ASTNode,
        product: &VerifiedResolvedScriptV1,
        window: &VerifiedScriptRootDemandWindowV1,
    ) -> Result<Self, String> {
        let ASTNode::Program { statements, .. } = source else {
            return Err("[mir/script-semantic/source-root] expected Program".to_owned());
        };
        let mut static_const_completions = Vec::new();
        let mut outbox_materializations = Vec::new();
        let mut runtime_source_indices = Vec::new();
        for entry in window.entries() {
            let source_statement_index = program_statement_index(entry.site())?;
            let Some(statement) = statements.get(source_statement_index) else {
                return Err(format!(
                    "[mir/script-semantic/window-coverage] source_statement_index={source_statement_index}"
                ));
            };
            match entry.semantic() {
                ScriptRootSemanticDispositionV1::Resolved(
                    crate::mir::resolved_semantics::ScriptRootResolvedDemandV1::LexicalCore,
                ) if matches!(statement, ASTNode::Outbox { .. }) => {
                    let ASTNode::Outbox { variables, .. } = statement else {
                        unreachable!("Outbox match stays exact");
                    };
                    let bindings = variables
                        .iter()
                        .enumerate()
                        .map(|(ordinal, _)| {
                            product
                                .declaration_binding(&SourceBindingSiteV1::Outbox {
                                    statement: entry.site().clone(),
                                    ordinal: ordinal as u32,
                                })
                                .ok_or_else(|| {
                                    "[mir/script-semantic/outbox-binding] missing exact binding"
                                        .to_owned()
                                })
                        })
                        .collect::<Result<Box<[_]>, _>>()?;
                    outbox_materializations.push(VerifiedScriptOutboxMaterializationV1 {
                        site: entry.site().clone(),
                        bindings,
                    });
                }
                ScriptRootSemanticDispositionV1::Transferred(
                    ScriptTransferredBoundaryV1::ProgramStaticMetadata,
                ) if matches!(statement, ASTNode::StaticConstTable { .. }) => {
                    static_const_completions.push(VerifiedScriptStaticConstCompletionV1 {
                        _site: entry.site().clone(),
                    });
                }
                ScriptRootSemanticDispositionV1::Transferred(
                    ScriptTransferredBoundaryV1::StaticCallableCatalogTransfer,
                ) if matches!(
                    statement,
                    ASTNode::BoxDeclaration {
                        name,
                        is_static: true,
                        is_sync: false,
                        ..
                    } if name != "Main"
                ) => {}
                ScriptRootSemanticDispositionV1::Transferred(
                    ScriptTransferredBoundaryV1::InstanceBoxSemanticOwner,
                ) if matches!(statement, ASTNode::BoxDeclaration { is_static: false, .. }) => {}
                ScriptRootSemanticDispositionV1::Transferred(
                    ScriptTransferredBoundaryV1::ProgramEnumDeclaration,
                ) if matches!(statement, ASTNode::EnumDeclaration { .. }) => {}
                ScriptRootSemanticDispositionV1::Transferred(
                    ScriptTransferredBoundaryV1::ProgramRecordDeclaration,
                ) if matches!(
                    statement,
                    ASTNode::BoxDeclaration {
                        is_record: true,
                        is_static: false,
                        is_sync: false,
                        ..
                    }
                ) => {}
                ScriptRootSemanticDispositionV1::Transparent(
                    crate::mir::resolved_semantics::ScriptTransparentBoundaryV1::UsingDirective,
                ) if matches!(statement, ASTNode::UsingStatement { .. }) => {}
                ScriptRootSemanticDispositionV1::Diagnostic(
                    ScriptDiagnosticBoundaryV1::ExistingSelectedUnsupported,
                ) if super::normal_script_program_item_admission::is_direct_selected_unsupported_statement_v1(statement) => {}
                ScriptRootSemanticDispositionV1::Diagnostic(
                    ScriptDiagnosticBoundaryV1::ExistingReceiverAbsent,
                ) if matches!(statement, ASTNode::Me { .. }) => {}
                ScriptRootSemanticDispositionV1::Diagnostic(
                    ScriptDiagnosticBoundaryV1::ExistingBareThisUnsupported,
                ) if matches!(statement, ASTNode::This { .. }) => {}
                ScriptRootSemanticDispositionV1::Diagnostic(
                    ScriptDiagnosticBoundaryV1::ExistingContextScopeUnsupported,
                ) if matches!(statement, ASTNode::ContextScope { .. }) => {}
                ScriptRootSemanticDispositionV1::Resolved(_)
                | ScriptRootSemanticDispositionV1::Deferred(_)
                | ScriptRootSemanticDispositionV1::Transferred(
                    ScriptTransferredBoundaryV1::TopLevelCallable,
                ) => {}
                _ => return Err("[mir/script-semantic/window-boundary] source mismatch".to_owned()),
            }
            if entry.runtime() == ScriptRootRuntimeDispositionV1::RetainedExistingTerminal {
                runtime_source_indices.push(source_statement_index);
            }
        }
        Ok(Self {
            outbox_materializations: outbox_materializations.into_boxed_slice(),
            _static_const_completions: static_const_completions.into_boxed_slice(),
            runtime_source_indices: runtime_source_indices.into_boxed_slice(),
            tail: ScriptTailV1::of_source(statements),
        })
    }

    pub(super) fn runtime_source_indices(&self) -> &[usize] {
        &self.runtime_source_indices
    }

    pub(super) fn tail(&self) -> ScriptTailV1 {
        self.tail
    }

    pub(super) fn outbox_materializations(&self) -> &[VerifiedScriptOutboxMaterializationV1] {
        &self.outbox_materializations
    }
}

pub(super) fn program_statement_index(site: &SourceStmtSiteV1) -> Result<usize, String> {
    match site.node().segments() {
        [SourcePathSegmentV1::ProgramBodyRoot, SourcePathSegmentV1::ProgramBody(index)] => {
            Ok(*index as usize)
        }
        _ => Err("[mir/script-semantic/window-site] expected ProgramBody ordinal".to_owned()),
    }
}
