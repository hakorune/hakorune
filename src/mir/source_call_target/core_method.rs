//! Source-bound CoreMethod relations for selected callable method calls.
//!
//! Exact call sites and the sole Loop membership come from the consumed
//! typed-input product. CoreMethod targets come from one existing target
//! issuer session. This module only co-seals those authorities; it does not
//! select by name, issue Recipe keys, or observe MIR/physical identity.

use std::collections::BTreeMap;

use crate::mir::builder::CanonicalSameModuleCallableKeyV1;
use crate::mir::core_method_op::CoreMethodOp;
use crate::mir::core_method_result_kind::{
    issue_core_method_manifest_row_ref_v2, lookup_core_method_result_row_v2,
    CoreMethodManifestRowRefV2, CORE_METHOD_MANIFEST_BRAND_V2,
};
use crate::mir::resolved_semantics::{
    CallableSemanticSourceLedgerView, CoreMethodInstanceTargetIssuerV1,
    CoreMethodInstanceTargetRejectV1, ResolvedLexicalRefV1, ResolvedLoopPlacementV1,
    ResolvedLoopRegionLookupErrorV1, ResolvedMethodCallReceiverSourceV1,
    ResolverCoreMethodCallableContractIssuerV1, ResolverCoreMethodCallableContractRejectV1,
    SourceExprSiteV1, VerifiedResolvedMethodCallSourceV1,
    VerifiedResolverCoreMethodCallableContractV1,
};

/// One route-neutral source-bound CoreMethod row.  The contract already owns
/// the resolver call, loop placement and generated target; this wrapper only
/// records its catalog arm.
#[derive(Debug)]
pub(crate) struct VerifiedSourceBoundCoreMethodCallV1 {
    contract: VerifiedResolverCoreMethodCallableContractV1,
}

impl VerifiedSourceBoundCoreMethodCallV1 {
    pub(crate) fn new(contract: VerifiedResolverCoreMethodCallableContractV1) -> Self {
        Self { contract }
    }

    pub(crate) fn contract(&self) -> &VerifiedResolverCoreMethodCallableContractV1 {
        &self.contract
    }

}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum SourceBoundCoreMethodTargetIssueV1 {
    LoopLookup(ResolvedLoopRegionLookupErrorV1),
    LoopMembership(ResolvedLoopRegionLookupErrorV1),
    Target(CoreMethodInstanceTargetRejectV1),
    Contract(ResolverCoreMethodCallableContractRejectV1),
    DuplicateSite(SourceExprSiteV1),
    CatalogCollision(SourceExprSiteV1),
    ForeignCaller(CanonicalSameModuleCallableKeyV1),
    NamedArray(crate::mir::resolved_semantics::NamedArrayRequirementIssueV1),
    NamedArrayResidence(crate::mir::resolved_semantics::NamedArrayFieldResidenceIssueV1),
}


/// Dynamic source targets own their exact call sites. Do not also issue a
/// String Core target for the same call, even when a destination context could
/// otherwise make it look like a Text producer.
pub(crate) fn issue_source_bound_core_method_calls_with_dynamic_sources_v1(
    ledger: &CallableSemanticSourceLedgerView<'_>,
    dynamic_sources: &[crate::mir::source_call_target::VerifiedSourceBoundDynamicMemberCallV1],
) -> Result<
    Box<[(SourceExprSiteV1, VerifiedSourceBoundCoreMethodCallV1)]>,
    SourceBoundCoreMethodTargetIssueV1,
> {
    let mut rows = BTreeMap::new();
    let loop_sites = ledger.loop_sites().cloned().collect::<Vec<_>>();
    for (site, call) in ledger.method_calls() {
        if dynamic_sources.iter().any(|source| {
            source.owner() == ledger.owner() && source.call_site() == site
        }) {
            continue;
        }
        let Some(manifest_row) =
            lookup_core_method_result_row_v2("StringBox", call.selector(), call.arity())
        else {
            continue;
        };
        let call_arity = call.arity();
        let allowed = allowed_placements(manifest_row.op, call_arity);
        if allowed.is_empty() {
            continue;
        }
        // `indexOf/1` is catalog-unique on StringBox but the runtime router
        // also accepts `ArrayBox.indexOf/1`; arming it without evidence
        // would mint `StringIndexOf` on any lexical receiver. The bounded
        // arm therefore requires receiver- and needle-text evidence minted
        // from the same ledger rows — no selector-only issuance.
        if manifest_row.op == CoreMethodOp::StringIndexOf
            && !index_of_has_text_evidence(ledger, call, &rows)
        {
            continue;
        }
        if manifest_row.op == CoreMethodOp::StringSubstring
            && !receiver_has_text_evidence(ledger, call, &rows)
        {
            continue;
        }
        let candidates = loop_sites
            .iter()
            .filter_map(|loop_site| {
                Some((loop_site, ledger.resolved_loop_placement(loop_site, site)))
            })
            .map(|(loop_site, placement)| {
                placement
                    .map(|placement| (loop_site, placement))
                    .map_err(SourceBoundCoreMethodTargetIssueV1::LoopLookup)
            })
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter_map(|(loop_site, placement)| {
                placement
                    .filter(|placement| {
                        allowed.contains(placement)
                            // `length/0` is ambiguous across box receivers;
                            // a body-position site is armed only when the
                            // receiver's initializer carries text evidence
                            // (`TextToCaller` or a literal), the same
                            // bounded proof `indexOf` uses. Condition
                            // placement keeps its existing admission.
                            && !(manifest_row.op == CoreMethodOp::StringLen
                                && *placement == ResolvedLoopPlacementV1::Body
                                && !receiver_has_text_evidence(ledger, call, &rows))
                    })
                    .map(|placement| (loop_site, placement))
            })
            .collect::<Vec<_>>();
        let Some((loop_site, placement)) = nearest_loop(candidates)? else {
            continue;
        };
        let membership = ledger
            .resolved_loop_source(loop_site)
            .map_err(SourceBoundCoreMethodTargetIssueV1::LoopMembership)?;
        let manifest_row = issue_manifest_row(manifest_row.op, call_arity).ok_or(
            SourceBoundCoreMethodTargetIssueV1::Target(
                CoreMethodInstanceTargetRejectV1::UnsupportedOperation {
                    op: manifest_row.op,
                    arity: call_arity,
                },
            ),
        )?;
        let mut issuer =
            CoreMethodInstanceTargetIssuerV1::string_box_text(CORE_METHOD_MANIFEST_BRAND_V2)
                .map_err(SourceBoundCoreMethodTargetIssueV1::Target)?;
        let target = issuer
            .issue(manifest_row)
            .map_err(SourceBoundCoreMethodTargetIssueV1::Target)?;
        let contract = match ResolverCoreMethodCallableContractIssuerV1::issue(
            ledger,
            call,
            &membership,
            placement,
            target,
        ) {
            Ok(contract) => contract,
            Err(ResolverCoreMethodCallableContractRejectV1::UnsupportedReceiver) => {
                // This bounded LoopCond arm only owns lexical local receivers.
                // Qualified/current-owner/other receivers remain unarmed for
                // their existing owner; they are not a package-wide error.
                continue;
            }
            Err(error) => return Err(SourceBoundCoreMethodTargetIssueV1::Contract(error)),
        };
        let site = site.clone();
        if rows
            .insert(
                site.clone(),
                VerifiedSourceBoundCoreMethodCallV1::new(contract),
            )
            .is_some()
        {
            return Err(SourceBoundCoreMethodTargetIssueV1::DuplicateSite(site));
        }
    }
    Ok(rows.into_iter().collect())
}

fn issue_manifest_row(op: CoreMethodOp, arity: u32) -> Option<CoreMethodManifestRowRefV2> {
    issue_core_method_manifest_row_ref_v2(op, arity)
}

/// Bounded text evidence for `StringIndexOf/1` — receiver and needle
/// must each resolve to a string literal or a `TextToCaller` contract
/// minted at the exact initializer site. Parameters carry no
/// initializer relation, so parameter receivers stay unarmed; a
/// non-text local (e.g. `local a = new ArrayBox()`) fails the same
/// check and the runtime router's `ArrayBox.indexOf` row never leaks
/// into this arm.
fn index_of_has_text_evidence(
    ledger: &CallableSemanticSourceLedgerView<'_>,
    call: &VerifiedResolvedMethodCallSourceV1,
    rows: &BTreeMap<SourceExprSiteV1, VerifiedSourceBoundCoreMethodCallV1>,
) -> bool {
    if !receiver_has_text_evidence(ledger, call, rows) {
        return false;
    }
    let [needle] = call.arguments() else {
        return false;
    };
    ledger
        .value_source_at(needle.site(), &|site| {
            rows.get(site).map(|row| row.contract())
        }, Default::default())
        .is_some_and(|source| source.is_text())
}

/// Bounded receiver text evidence shared by the gated placements: the
/// receiver must be a caller-owned local binding with exactly one
/// initializer, no rebind, and a text-producing initializer site (string
/// literal or a `TextToCaller` contract minted in the same issuance).
/// Parameters carry no initializer relation, so parameter receivers stay
/// unarmed; a non-text local (e.g. `local a = new ArrayBox()`) fails the
/// same check and the runtime router's `ArrayBox` rows never leak in.
fn receiver_has_text_evidence(
    ledger: &CallableSemanticSourceLedgerView<'_>,
    call: &VerifiedResolvedMethodCallSourceV1,
    rows: &BTreeMap<SourceExprSiteV1, VerifiedSourceBoundCoreMethodCallV1>,
) -> bool {
    let ResolvedMethodCallReceiverSourceV1::Lexical(ResolvedLexicalRefV1::Local(binding)) =
        call.receiver()
    else {
        return false;
    };
    ledger.variable_ref(call.receiver_site()) == Some(ResolvedLexicalRefV1::Local(binding))
        && ledger
            .value_source_at(call.receiver_site(), &|site| {
                rows.get(site).map(|row| row.contract())
            }, Default::default())
            .is_some_and(|source| source.is_text())
}

/// Bounded Loop placements admitted for one (op, arity) row. A member of
/// this set is exact vocabulary — the issued contract records the site's
/// actual resolved placement; an op absent here stays unarmed.
fn allowed_placements(op: CoreMethodOp, arity: u32) -> &'static [ResolvedLoopPlacementV1] {
    match (op, arity) {
        (CoreMethodOp::StringLen, 0) => &[
            ResolvedLoopPlacementV1::Condition,
            ResolvedLoopPlacementV1::Body,
        ],
        (CoreMethodOp::StringSubstring, 2) => &[
            ResolvedLoopPlacementV1::Body,
            ResolvedLoopPlacementV1::Condition,
        ],
        (CoreMethodOp::StringIndexOf, 1) => &[ResolvedLoopPlacementV1::Body],
        _ => &[],
    }
}

pub(super) fn nearest_loop<'a, T>(
    candidates: Vec<(&'a crate::mir::resolved_semantics::SourceStmtSiteV1, T)>,
) -> Result<
    Option<(&'a crate::mir::resolved_semantics::SourceStmtSiteV1, T)>,
    SourceBoundCoreMethodTargetIssueV1,
> {
    let Some(max_depth) = candidates
        .iter()
        .map(|(site, _)| site.node().segments().len())
        .max()
    else {
        return Ok(None);
    };
    let candidate_count = candidates.len();
    let mut nearest = candidates
        .into_iter()
        .filter(|(site, _)| site.node().segments().len() == max_depth);
    let Some(first) = nearest.next() else {
        return Ok(None);
    };
    if nearest.next().is_some() {
        return Err(SourceBoundCoreMethodTargetIssueV1::LoopLookup(
            ResolvedLoopRegionLookupErrorV1::NoUniqueLoopSite {
                actual: candidate_count,
            },
        ));
    }
    Ok(Some(first))
}
