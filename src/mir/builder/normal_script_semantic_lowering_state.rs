//! Request-local BindingRef-to-ValueId materialization ledger.

use std::collections::{BTreeMap, BTreeSet};

use crate::mir::builder::stmts::variable_stmt::OutboxBindingValueV1;
use crate::mir::resolved_semantics::{BindingRefV1, SourceNodeSiteV1};
use crate::mir::ValueId;

use super::normal_script_direct_static_join_handoff::VerifiedScriptDirectStaticJoinRowV1;
use super::normal_script_direct_static_recipe::VerifiedScriptDirectStaticRecipeV1;
use super::normal_script_direct_static_result_publication_owner::VerifiedScriptDirectStaticResultPublicationOwnerV1;
use super::normal_script_semantic_lowering_input::{
    ScriptDirectStaticClaimInputV1, VerifiedScriptSemanticLoweringInputV1,
};
use super::normal_script_semantic_lowering_projection::VerifiedScriptLoweringProjectionV1;
use super::normal_script_source_continuation::VerifiedScriptSourceContinuationV1;

#[derive(Debug)]
pub(super) struct ScriptSemanticLoweringState {
    projection: VerifiedScriptLoweringProjectionV1,
    continuation: VerifiedScriptSourceContinuationV1,
    _direct_static_products: ScriptDirectStaticLoweringProductsV1,
    direct_static_claim_ledger: direct_static_claim_ledger::ScriptDirectStaticClaimLedgerV1,
    variable_values: BTreeMap<BindingRefV1, ValueId>,
    /// The Script root's own fault frame: never selected, so the root may
    /// hold no FaultFrameEnter.
    root_frame: super::function_fault_frame::FunctionFaultFrameV1,
    root_progress: ScriptRootBindingProgressV1,
    materialized_outboxes: BTreeSet<SourceNodeSiteV1>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScriptRootBindingProgressV1 {
    Unbound,
    Bound,
    Finished,
}

#[derive(Debug)]
enum ScriptDirectStaticLoweringProductsV1 {
    CompleteNoDirect,
    Direct {
        _publication_owner: VerifiedScriptDirectStaticResultPublicationOwnerV1,
        _recipe: VerifiedScriptDirectStaticRecipeV1,
    },
}

impl ScriptSemanticLoweringState {
    pub(super) fn new(input: VerifiedScriptSemanticLoweringInputV1) -> Result<Self, String> {
        let (projection, continuation, direct_static_claim_input) = input.into_parts();
        continuation.refuse_gap()?;
        continuation.refuse_array_lifecycle()?;
        let (direct_static_products, direct_static_claim_ledger) = match direct_static_claim_input {
            ScriptDirectStaticClaimInputV1::CompleteNoDirectStaticClaims(witness) => (
                ScriptDirectStaticLoweringProductsV1::CompleteNoDirect,
                direct_static_claim_ledger::ScriptDirectStaticClaimLedgerV1::complete_no_direct(
                    witness,
                ),
            ),
            ScriptDirectStaticClaimInputV1::DirectStaticClaims(products) => {
                let (bundle, publication_owner, recipe, handoff, proof) = products.into_parts();
                let ledger =
                    direct_static_claim_ledger::ScriptDirectStaticClaimLedgerV1::issue_direct(
                        bundle, handoff, proof,
                    )
                    .map_err(|error| {
                        format!("[freeze:contract][script-direct-static/claim-ledger] {error:?}")
                    })?;
                (
                    ScriptDirectStaticLoweringProductsV1::Direct {
                        _publication_owner: publication_owner,
                        _recipe: recipe,
                    },
                    ledger,
                )
            }
        };
        Ok(Self {
            projection,
            continuation,
            _direct_static_products: direct_static_products,
            direct_static_claim_ledger,
            variable_values: BTreeMap::new(),
            root_frame: super::function_fault_frame::FunctionFaultFrameV1::borrowed(),
            root_progress: ScriptRootBindingProgressV1::Unbound,
            materialized_outboxes: BTreeSet::new(),
        })
    }

    fn projection(&self) -> &VerifiedScriptLoweringProjectionV1 {
        &self.projection
    }

    pub(super) fn variable_binding(&self, site: &SourceNodeSiteV1) -> Option<BindingRefV1> {
        self.projection().variable_binding_at(site)
    }

    pub(super) fn assignment_binding(&self, site: &SourceNodeSiteV1) -> Option<BindingRefV1> {
        self.projection().assignment_binding_at(site)
    }

    pub(super) fn local_relation(
        &self,
        site: &SourceNodeSiteV1,
    ) -> Option<&crate::mir::resolved_semantics::ResolvedInitializerRelationV1> {
        self.projection().local_relation_at(site)
    }

    /// A Script local reaching lowering: a typed-array local is refused.
    pub(super) fn check_array_local(
        &self,
        relation: &crate::mir::resolved_semantics::ResolvedInitializerRelationV1,
    ) -> Result<(), String> {
        self.continuation.check_array_local(relation)
    }

    pub(super) fn nowait_binding(&self, site: &SourceNodeSiteV1) -> Option<BindingRefV1> {
        self.projection().nowait_binding_at(site)
    }

    pub(super) fn outbox_binding_count(&self, site: &SourceNodeSiteV1) -> Result<usize, String> {
        self.projection()
            .outbox_bindings_at(site)
            .map(|bindings| bindings.len())
            .ok_or_else(|| "[freeze:contract][script-lexical/outbox-binding]".to_owned())
    }

    pub(super) fn value(&self, binding: BindingRefV1) -> Option<ValueId> {
        self.variable_values.get(&binding).copied()
    }

    pub(super) fn record_literal_explicit_field_count(
        &self,
        site: &SourceNodeSiteV1,
    ) -> Option<u32> {
        self.projection()
            .record_literal_explicit_field_count_at(site)
    }

    pub(super) fn enum_variant_demand(
        &self,
        site: &SourceNodeSiteV1,
    ) -> Option<&crate::mir::resolved_semantics::EnumVariantAdmissionV1> {
        self.projection().enum_variant_demand_at(site)
    }



    pub(super) fn explicit_extern_symbol(&self, site: &SourceNodeSiteV1) -> Option<&str> {
        self.projection().explicit_extern_symbol_at(site)
    }

    pub(super) fn take_direct_static_claim(
        &mut self,
        site: &crate::mir::resolved_semantics::SourceExprSiteV1,
    ) -> Result<direct_static_claim_ledger::ScriptDirectStaticClaimTakeV1, String> {
        self.direct_static_claim_ledger
            .take(site)
            .map_err(|error| format!("[freeze:contract][script-direct-static/claim] {error:?}"))
    }

    pub(super) fn validate_direct_static_claim(
        &self,
        site: &crate::mir::resolved_semantics::SourceExprSiteV1,
        validate: impl FnOnce(&VerifiedScriptDirectStaticJoinRowV1) -> Result<(), String>,
    ) -> Result<(), String> {
        let row = self
            .direct_static_claim_ledger
            .peek(site)
            .map_err(|error| {
                format!("[freeze:contract][script-direct-static/claim-peek] {error:?}")
            })?;
        let Some(row) = row else {
            return Err(
                "[freeze:contract][script-direct-static/claim-site-not-covered]".to_owned(),
            );
        };
        validate(row)
    }

    pub(super) fn complete_direct_static_claim(
        &mut self,
        claimed: direct_static_claim_ledger::ScriptDirectStaticClaimedRowV1,
    ) -> Result<(), direct_static_claim_ledger::ScriptDirectStaticClaimLedgerIssueV1> {
        self.direct_static_claim_ledger.complete(claimed)
    }

    pub(super) fn finish_source_claims(&mut self) -> Result<(), String> {
        self.direct_static_claim_ledger.finish().map_err(|error| {
            format!("[freeze:contract][script-direct-static/claim-finish] {error:?}")
        })
    }

    /// The first finishing consumer binds the Script root once: source claims
    /// are finished and the root holds no fault frame.
    pub(in crate::mir::builder) fn bind_script_root(&mut self, root: &crate::mir::MirFunction) -> Result<(), String> {
        self.finish_source_claims()?;
        if self.root_progress != ScriptRootBindingProgressV1::Unbound {
            return Err(root_fault("duplicate-root-bind"));
        }
        self.root_frame.validate(root)?;
        self.root_progress = ScriptRootBindingProgressV1::Bound;
        Ok(())
    }

    /// The finished root is checked again after the bound one.
    pub(in crate::mir::builder) fn validate_finished_script_root(
        &mut self,
        root: &crate::mir::MirFunction,
    ) -> Result<(), String> {
        self.finish_source_claims()?;
        if self.root_progress == ScriptRootBindingProgressV1::Unbound {
            return Err(root_fault("root-unbound"));
        }
        self.root_frame.validate(root)?;
        self.root_progress = ScriptRootBindingProgressV1::Finished;
        Ok(())
    }

    /// The root handoff requires a finished root.
    pub(in crate::mir::builder) fn require_finished_script_root(&self) -> Result<(), String> {
        if self.root_progress != ScriptRootBindingProgressV1::Finished {
            return Err(root_fault("artifact-before-finishing"));
        }
        Ok(())
    }

    pub(super) fn record(&mut self, binding: BindingRefV1, value: ValueId) -> Result<(), String> {
        if self.variable_values.insert(binding, value).is_some() {
            return Err("[freeze:contract][script-lexical/duplicate-value]".to_owned());
        }
        Ok(())
    }

    pub(super) fn rebind(&mut self, binding: BindingRefV1, value: ValueId) -> Result<(), String> {
        let Some(slot) = self.variable_values.get_mut(&binding) else {
            return Err(
                "[freeze:contract][script-lexical/rebind-before-materialization]".to_owned(),
            );
        };
        *slot = value;
        Ok(())
    }

    pub(super) fn record_outbox_receipt(
        &mut self,
        site: &SourceNodeSiteV1,
        emitted: &[OutboxBindingValueV1],
    ) -> Result<(), String> {
        if self.materialized_outboxes.contains(site) {
            return Err("[freeze:contract][script-lexical/outbox-duplicate]".to_owned());
        }
        let materialized = {
            let bindings = self
                .projection()
                .outbox_bindings_at(site)
                .ok_or_else(|| "[freeze:contract][script-lexical/outbox-binding]".to_owned())?;
            if bindings.len() != emitted.len() {
                return Err("[freeze:contract][script-lexical/outbox-cardinality]".to_owned());
            }
            for (ordinal, (binding, row)) in bindings.iter().zip(emitted).enumerate() {
                if row.ordinal() != ordinal as u32 || self.variable_values.contains_key(binding) {
                    return Err("[freeze:contract][script-lexical/outbox-receipt]".to_owned());
                }
            }
            bindings
                .iter()
                .zip(emitted)
                .map(|(binding, row)| (*binding, row.value()))
                .collect::<Vec<_>>()
        };
        for (binding, value) in materialized {
            self.variable_values.insert(binding, value);
        }
        self.materialized_outboxes.insert(site.clone());
        Ok(())
    }
}

#[path = "normal_script_binding_materialization.rs"]
mod binding_materialization;
#[path = "normal_script/direct_static/semantic/normal_script_direct_static_claim_ledger.rs"]
mod direct_static_claim_ledger;

pub(in crate::mir::builder) use direct_static_claim_ledger::{
    ScriptDirectStaticClaimLedgerIssueV1, ScriptDirectStaticClaimTakeV1,
    ScriptDirectStaticClaimedRowV1, ScriptDirectStaticRequiredArgumentProofConsumeIssueV1,
};

fn root_fault(reason: &str) -> String {
    format!("[freeze:contract][script-array/emission/{reason}]")
}
