//! Resolver-owned source form for one assignment statement.
//!
//! Target/value paths are intentionally not enough to identify the semantic
//! operation: plain and compound assignments share those paths.  This row is
//! emitted during the same shadow traversal as the body-shape inventory.

use super::body_shape::{ShadowBodyShapeDraftV0, VerifiedResolvedBodyShapeInventoryV1};
use super::source_site::{SourceExprSiteV1, SourceStmtSiteV1};
use super::source_site::{SourcePathSegmentV1, SourcePathV1};
use super::{
    BindingKindV1, BindingOriginV1, BindingRefV1, ResolvedAssignmentTargetV1, ResolvedInitializerRelationV1,
    SourceBindingSiteV1, VerifiedResolvedFunctionV1,
};
use crate::ast::ASTNode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ResolvedAssignmentFormV1 {
    Plain,
    Compound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedAssignmentSourceV1 {
    statement_site: SourceStmtSiteV1,
    target_site: SourceExprSiteV1,
    value_site: SourceExprSiteV1,
    form: ResolvedAssignmentFormV1,
}

impl ResolvedAssignmentSourceV1 {
    pub(crate) const fn statement_site(&self) -> &SourceStmtSiteV1 {
        &self.statement_site
    }

    pub(crate) const fn target_site(&self) -> &SourceExprSiteV1 {
        &self.target_site
    }

    pub(crate) const fn value_site(&self) -> &SourceExprSiteV1 {
        &self.value_site
    }

    pub(crate) const fn form(&self) -> ResolvedAssignmentFormV1 {
        self.form
    }
}

/// The same lexical result destination for a declaration or a plain assignment.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ResolvedLocalWriteV1<'a> {
    pub(crate) binding: BindingRefV1,
    pub(crate) declaration: &'a SourceBindingSiteV1,
    pub(crate) value: &'a SourceExprSiteV1,
    pub(crate) replacement: Option<&'a ResolvedAssignmentSourceV1>,
}

impl<'a> ResolvedLocalWriteV1<'a> {
    pub(crate) fn from_initializer(row: &'a ResolvedInitializerRelationV1) -> Option<Self> {
        Some(Self {
            binding: row.binding(),
            declaration: row.declaration_site(),
            value: row.initializer_site()?,
            replacement: None,
        })
    }

    pub(crate) fn is_direct_root(self) -> bool {
        matches!(
            self.value.node().segments(),
            [SourcePathSegmentV1::Body(_), SourcePathSegmentV1::Initializer(_)]
                | [SourcePathSegmentV1::Body(_), SourcePathSegmentV1::Value]
        )
    }
}

impl VerifiedResolvedFunctionV1 {
    pub(crate) fn local_assignment_write<'a>(
        &'a self,
        assignment: &'a ResolvedAssignmentSourceV1,
    ) -> Option<ResolvedLocalWriteV1<'a>> {
        if assignment.form() != ResolvedAssignmentFormV1::Plain {
            return None;
        }
        let ResolvedAssignmentTargetV1::BindingRebind(binding) =
            self.assignment_target(assignment.target_site())?
        else {
            return None;
        };
        let record = self.binding(*binding)?;
        let BindingOriginV1::Source(declaration @ SourceBindingSiteV1::Local { .. }) =
            record.origin()
        else {
            return None;
        };
        if !matches!(record.kind(), BindingKindV1::Local { .. })
            || self.declaration_binding(declaration) != Some(*binding)
        {
            return None;
        }
        Some(ResolvedLocalWriteV1 {
            binding: *binding,
            declaration,
            value: assignment.value_site(),
            replacement: Some(assignment),
        })
    }

    pub(crate) fn local_result_read<'a>(
        &'a self,
        read: &SourceExprSiteV1,
        binding: BindingRefV1,
    ) -> Option<&'a SourceExprSiteV1> {
        use super::source_value_flow::SourceValueOriginV1;
        let flow = self.expression_source().value_flow()?;
        let SourceValueOriginV1::Expression(site) = flow.origin(flow.read(read, binding)?)? else {
            return None;
        };
        Some(site)
    }

    pub(crate) fn local_value_writes<'a>(
        &'a self,
        shape: Option<&'a VerifiedResolvedBodyShapeInventoryV1>,
    ) -> impl Iterator<Item = ResolvedLocalWriteV1<'a>> + 'a {
        let initializers = self.expression_source().initializers().filter_map(ResolvedLocalWriteV1::from_initializer);
        initializers.chain(shape.into_iter().flat_map(|shape| {
            shape
                .assignment_sources()
                .iter()
                .filter_map(|row| self.local_assignment_write(row))
        }))
    }
}

fn issue_assignment_source_v1(
    statement_site: SourceStmtSiteV1,
    target_site: SourceExprSiteV1,
    value_site: SourceExprSiteV1,
    form: ResolvedAssignmentFormV1,
) -> ResolvedAssignmentSourceV1 {
    ResolvedAssignmentSourceV1 {
        statement_site,
        target_site,
        value_site,
        form,
    }
}

pub(super) fn record_shadow_assignment_source(
    body_shape: &mut ShadowBodyShapeDraftV0,
    statement: &ASTNode,
    site: SourceStmtSiteV1,
) {
    let Some((target_segment, value_segment, form)) = (match statement {
        ASTNode::Assignment { .. } => Some((
            SourcePathSegmentV1::Target,
            SourcePathSegmentV1::Value,
            ResolvedAssignmentFormV1::Plain,
        )),
        ASTNode::CompoundAssignment { .. } => Some((
            SourcePathSegmentV1::Target,
            SourcePathSegmentV1::Value,
            ResolvedAssignmentFormV1::Compound,
        )),
        _ => None,
    }) else {
        return;
    };
    let source = SourcePathV1::from_node(site.node());
    body_shape.assignment_sources.insert(
        site.clone(),
        issue_assignment_source_v1(
            site,
            source.child(target_segment).expr(),
            source.child(value_segment).expr(),
            form,
        ),
    );
}
