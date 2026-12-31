//! Package-owned, move-only direct-call disposition for one exact owner.
//!
//! The loan carries only products already issued by the resolver session.  It
//! never resolves a source name and it never reconstructs a target from a raw
//! symbol.  A raw consumer may take one owned row for one owner/site and must
//! leave no row behind before the package closes.

use std::collections::BTreeMap;

use crate::mir::instruction::InvokeCallResultKind;
use crate::mir::resolved_semantics::{FunctionOwnerIdV1, OwnedExprSiteV1, SourceExprSiteV1};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DirectCallLoanErrorV1 {
    OwnerMismatch,
    SiteMissing,
    SiteAlreadyTaken,
    ResidualRows,
}

#[derive(Debug)]
pub(crate) struct DirectCallDispositionRowV1 {
    argument_sites: Box<[SourceExprSiteV1]>,
    taken_site: Option<OwnedExprSiteV1>,
    observed_arguments: Option<Box<[(u32, SourceExprSiteV1, crate::mir::ValueId)]>>,
    argument_projections: Option<Box<[super::LexicalCallArgumentProjectionV1]>>,
    emission: static_execution::StaticExecutionEmissionV1,
    result: InvokeCallResultKind,
}

/// The materialization facade of one row; the Static source keeps its authority.
pub(crate) struct LifecycleCallEmissionRefV1<'a>(&'a static_execution::StaticExecutionEmissionV1);
impl LifecycleCallEmissionRefV1<'_> {
    pub(in crate::mir) fn materialize_call(&self, dst: Option<crate::mir::ValueId>, args: Vec<crate::mir::ValueId>)
        -> Result<crate::mir::definitions::MirCall, String> {
        self.0.materialize_call(dst, args)
    }
}
#[path = "direct_call_static_execution.rs"]
mod static_execution;

#[path = "direct_call_lifecycle.rs"]
pub(in crate::mir::normal_callable_semantic_package) mod lifecycle;

impl DirectCallDispositionRowV1 {
    pub(in crate::mir) fn static_source_v1(&self) -> &std::rc::Rc<super::StaticIncomingSourceV1> {
        self.emission.source()
    }
    pub(in crate::mir) fn retain_static_publication_v1(&mut self, publication: crate::mir::callable_result_representation::StaticCallResultPublicationTakeV1) -> Result<(), String> {
        self.emission.retain_publication(publication)
    }
    pub(in crate::mir) fn validate_static_source_v1(&self, ledger: &super::OrdinaryNewClaimLedgerV1) -> Result<(), String> {
        let source = self.static_source_v1();
        ledger.verify_original_static_source_v1(source)?;
        if self.taken_site() != Some(source.call_site()) || self.argument_sites() != source.argument_sites() {
            return Err("[freeze:contract][static-execution/source-drift]".into());
        }
        self.emission.validate()?;
        self.emission.validate_publication()?;
        ledger.verify_original_static_execution_signature_v1(source, self.emission.signatures())
    }
    pub(in crate::mir) fn taken_site(&self) -> Option<&OwnedExprSiteV1> { self.taken_site.as_ref() }
    pub(in crate::mir) fn observed_arguments(&self) -> Option<&[(u32, SourceExprSiteV1, crate::mir::ValueId)]> {
        self.observed_arguments.as_deref()
    }
    pub(in crate::mir) fn argument_projections_v1(&self) -> Option<&[super::LexicalCallArgumentProjectionV1]> {
        self.argument_projections.as_deref()
    }
    pub(in crate::mir) fn retain_argument_projections_v1(&mut self, projections: Vec<super::LexicalCallArgumentProjectionV1>) -> Result<(), String> {
        if self.argument_projections.is_some() || self.observed_arguments.is_none() || projections.len() != self.argument_sites.len() {
            return Err("[freeze:contract][direct-call/argument-projection-cardinality]".into());
        }
        self.argument_projections = Some(projections.into_boxed_slice());
        Ok(())
    }
    pub(in crate::mir) fn retain_argument_descent(
        &mut self, observations: Vec<(u32, SourceExprSiteV1, crate::mir::ValueId)>,
    ) -> Result<(), String> {
        if self.observed_arguments.is_some() || self.taken_site.is_none()
            || observations.len() != self.argument_sites.len()
            || observations.iter().enumerate().any(|(index, (ordinal, site, _))|
                *ordinal as usize != index || self.argument_sites.get(index) != Some(site)) {
            return Err("[freeze:contract][direct-call/argument-descent-drift]".into());
        }
        self.observed_arguments = Some(observations.into_boxed_slice());
        Ok(())
    }

    pub(in crate::mir) fn callee_owner_v1(&self) -> FunctionOwnerIdV1 {
        self.emission.source().callee_owner()
    }
    pub(in crate::mir) fn published_key_v1(&self) -> &hakorune_mir_defs::CanonicalSameModuleCallableKeyV1 {
        self.emission.source().target()
    }
    pub(crate) fn lifecycle_emission(&self) -> LifecycleCallEmissionRefV1<'_> {
        LifecycleCallEmissionRefV1(&self.emission)
    }

    pub(crate) fn result(&self) -> InvokeCallResultKind {
        self.result
    }

    pub(crate) fn argument_sites(&self) -> &[SourceExprSiteV1] {
        &self.argument_sites
    }

}

use crate::mir::normal_callable_semantic_package::ordinary_new_coseal::CallSlotV1;
type DirectCallDispositionSlotV1 = CallSlotV1<std::convert::Infallible, DirectCallDispositionRowV1>;

/// A private affine inventory for one exact callable owner.
#[must_use]
#[derive(Debug)]
pub(crate) struct DirectCallDispositionLoanV1 {
    owner: FunctionOwnerIdV1,
    rows: BTreeMap<OwnedExprSiteV1, DirectCallDispositionSlotV1>,
}

impl DirectCallDispositionLoanV1 {
    pub(in crate::mir) fn take_optional_static_execution_v1(
        &mut self, owner: FunctionOwnerIdV1, site: SourceExprSiteV1,
    ) -> Result<Option<DirectCallDispositionRowV1>, DirectCallLoanErrorV1> {
        if owner != self.owner { return Err(DirectCallLoanErrorV1::OwnerMismatch); }
        let key = OwnedExprSiteV1::new(owner, site.clone());
        match self.rows.get(&key) {
            Some(DirectCallDispositionSlotV1::Ready(_)) => self.take_once(owner, site).map(Some),
            Some(DirectCallDispositionSlotV1::Taken) => Err(DirectCallLoanErrorV1::SiteAlreadyTaken),
            _ => Ok(None),
        }
    }
    pub(crate) fn take_once(
        &mut self,
        owner: FunctionOwnerIdV1,
        site: SourceExprSiteV1,
    ) -> Result<DirectCallDispositionRowV1, DirectCallLoanErrorV1> {
        if owner != self.owner {
            return Err(DirectCallLoanErrorV1::OwnerMismatch);
        }
        let key = OwnedExprSiteV1::new(owner, site);
        let slot = self
            .rows
            .get_mut(&key)
            .ok_or(DirectCallLoanErrorV1::SiteMissing)?;
        match std::mem::replace(slot, DirectCallDispositionSlotV1::Taken) {
            DirectCallDispositionSlotV1::Ready(mut row) => {
                row.taken_site = Some(key);
                Ok(row)
            },
            DirectCallDispositionSlotV1::Taken => Err(DirectCallLoanErrorV1::SiteAlreadyTaken),
        }
    }

    pub(crate) fn finish_empty(self) -> Result<(), DirectCallLoanErrorV1> {
        if self
            .rows
            .values()
            .any(|slot| matches!(slot, DirectCallDispositionSlotV1::Ready(_)))
        {
            return Err(DirectCallLoanErrorV1::ResidualRows);
        }
        Ok(())
    }
}

/// The per-owner direct-call inventory carried by one installed package.
///
/// Every loan keeps its own exact owner; the collection only routes a raw
/// consumer to the loan that owner already holds and never resolves targets.
#[must_use]
#[derive(Debug)]
pub(crate) struct DirectCallDispositionLoansV1 {
    loans: BTreeMap<FunctionOwnerIdV1, DirectCallDispositionLoanV1>,
}

impl DirectCallDispositionLoansV1 {
    pub(in crate::mir) fn has_static_execution_for_owner_v1(&self, owner: FunctionOwnerIdV1) -> bool {
        self.loans.get(&owner).is_some_and(|loan| loan.rows.values().any(|slot| matches!(slot,
            DirectCallDispositionSlotV1::Ready(_))))
    }

    pub(crate) fn get(&self, owner: FunctionOwnerIdV1) -> Option<&DirectCallDispositionLoanV1> {
        self.loans.get(&owner)
    }

    pub(crate) fn get_mut(
        &mut self,
        owner: FunctionOwnerIdV1,
    ) -> Option<&mut DirectCallDispositionLoanV1> {
        self.loans.get_mut(&owner)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &DirectCallDispositionLoanV1> {
        self.loans.values()
    }

    pub(crate) fn finish_empty(self) -> Result<(), DirectCallLoanErrorV1> {
        self.loans
            .into_values()
            .try_for_each(DirectCallDispositionLoanV1::finish_empty)
    }
}
