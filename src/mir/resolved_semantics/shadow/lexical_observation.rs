use std::collections::{BTreeMap, BTreeSet};

use crate::mir::resolved_semantics::{
    SourceBindingSiteV1, SourceExprSiteV1, SourceNodeSiteV1, SourcePathSegmentV1,
};

use super::ids::{ShadowBindingOrdinalV0, ShadowScopeIdV0};
use super::product::{
    ShadowAssignmentTargetV0, ShadowBindingRecordV0, ShadowLexicalRefV0, ShadowScopeRecordV0,
};

/// Original lexical decisions from the same traversal as the complete call inventory.
/// Declaration sites are local to one caller and carry no execution or cleanup rights.
#[derive(Debug)]
pub(in crate::mir) struct CallableLexicalObservationV1 {
    declarations: BTreeSet<SourceBindingSiteV1>,
    reads: BTreeMap<SourceExprSiteV1, SourceBindingSiteV1>,
    assignments: BTreeMap<SourceExprSiteV1, SourceBindingSiteV1>,
    scopes: BTreeMap<SourceNodeSiteV1, Vec<SourceBindingSiteV1>>,
}

impl CallableLexicalObservationV1 {
    pub(super) fn from_resolution(
        bindings: &BTreeMap<ShadowBindingOrdinalV0, ShadowBindingRecordV0>,
        declarations: BTreeMap<SourceBindingSiteV1, ShadowBindingOrdinalV0>,
        reads: BTreeMap<SourceExprSiteV1, ShadowLexicalRefV0>,
        assignments: BTreeMap<SourceExprSiteV1, ShadowAssignmentTargetV0>,
        scopes: BTreeMap<ShadowScopeIdV0, ShadowScopeRecordV0>,
    ) -> Option<Self> {
        // Keep the result proof's original cohort and use exact binding sites
        // throughout any callable whose body includes a lexical Program.
        let has_program_block = scopes.values().any(|scope| {
            scope.origin.as_ref().is_some_and(|site| {
                site.segments().last() == Some(&SourcePathSegmentV1::ProgramBodyRoot)
            })
        });
        if !has_program_block {
            return None;
        }

        let origin = |binding| bindings.get(&binding).map(|row| row.origin.clone());
        Some(Self {
            declarations: declarations.into_keys().collect(),
            reads: reads
                .into_iter()
                .filter_map(|(site, target)| {
                    let ShadowLexicalRefV0::Local(binding) = target else {
                        return None;
                    };
                    origin(binding).map(|binding| (site, binding))
                })
                .collect(),
            assignments: assignments
                .into_iter()
                .filter_map(|(site, target)| {
                    let ShadowAssignmentTargetV0::BindingRebind(binding) = target else {
                        return None;
                    };
                    origin(binding).map(|binding| (site, binding))
                })
                .collect(),
            scopes: scopes
                .into_values()
                .filter_map(|scope| {
                    let site = scope.origin?;
                    let declarations = scope
                        .declarations
                        .iter()
                        .copied()
                        .map(origin)
                        .collect::<Option<Vec<_>>>()?;
                    Some((site, declarations))
                })
                .collect(),
        })
    }

    pub(in crate::mir) fn declares(&self, site: &SourceBindingSiteV1) -> bool {
        self.declarations.contains(site)
    }

    pub(in crate::mir) fn read(&self, site: &SourceExprSiteV1) -> Option<&SourceBindingSiteV1> {
        self.reads.get(site)
    }

    pub(in crate::mir) fn assignment(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<&SourceBindingSiteV1> {
        self.assignments.get(site)
    }

    pub(in crate::mir) fn scope_bindings(
        &self,
        site: &SourceNodeSiteV1,
    ) -> Option<&[SourceBindingSiteV1]> {
        self.scopes.get(site).map(Vec::as_slice)
    }
}
