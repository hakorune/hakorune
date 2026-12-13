//! Typed source loan for the canonical object-return handoff observer.
//! Carries the same immutable witnesses; no acquired Home or transfer is issued.
use super::*;
use crate::mir::normal_callable_semantic_package::LexicalInstanceCallSourceTargetV1;
use crate::mir::resolved_semantics::OwnedExprSiteV1;
use std::rc::Rc;

#[derive(Debug, Clone)]
pub(crate) struct ObjectReturnCallQualificationV1 {
    value: OwnedExprSiteV1,
    call: OwnedExprSiteV1,
    key: CanonicalSameModuleCallableKeyV1,
    class: OrdinaryNewResultClassV1,
    witnesses: Box<[Rc<ResultOriginWitnessV1>]>,
}
impl ObjectReturnCallQualificationV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn matches_call_v1(
        &self,
        site: &OwnedExprSiteV1,
        key: &CanonicalSameModuleCallableKeyV1,
    ) -> bool {
        self.call() == site && self.key() == key
    }

    pub(in crate::mir::normal_callable_semantic_package) fn matches_call_sources_v1(
        rows: &[Self],
        site: &OwnedExprSiteV1,
        key: &CanonicalSameModuleCallableKeyV1,
    ) -> bool {
        !rows.is_empty() && rows.iter().all(|loan| loan.matches_call_v1(site, key))
    }

    pub(crate) fn value(&self) -> &OwnedExprSiteV1 {
        &self.value
    }
    pub(crate) fn call(&self) -> &OwnedExprSiteV1 {
        &self.call
    }
    pub(crate) fn key(&self) -> &CanonicalSameModuleCallableKeyV1 {
        &self.key
    }
    pub(crate) fn class(&self) -> &OrdinaryNewResultClassV1 {
        &self.class
    }
    pub(crate) fn witnesses(&self) -> &[Rc<ResultOriginWitnessV1>] {
        &self.witnesses
    }
}
impl PartialEq for ObjectReturnCallQualificationV1 {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
            && self.matches_call_v1(other.call(), other.key())
            && self.class == other.class
            && self.witnesses.len() == other.witnesses.len()
            && self
                .witnesses
                .iter()
                .zip(other.witnesses.iter())
                .all(|(a, b)| Rc::ptr_eq(a, b))
    }
}
impl Eq for ObjectReturnCallQualificationV1 {}

impl OrdinaryNewResultClassClaimsV1 {
    /// Recheck the solver qualification and its membership in the original target.
    pub(in crate::mir::normal_callable_semantic_package) fn matches_object_return_target_v1(
        &self,
        loan: &ObjectReturnCallQualificationV1,
        target: &LexicalInstanceCallSourceTargetV1,
    ) -> bool {
        loan.matches_call_v1(target.call_site(), target.target())
            && self.object_return_qualification(loan.value()).as_ref() == Some(loan)
            && target.object_return_sources().is_some_and(|rows| rows.contains(loan))
    }

    /// Shared source identity check, independent of Completion and execution.
    pub(in crate::mir::normal_callable_semantic_package) fn checked_original_source_roots_v1(
        &self,
        key: &CanonicalSameModuleCallableKeyV1,
        owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
    ) -> Result<Vec<&Rc<ResultOriginWitnessV1>>, &'static str> {
        let outcomes = self.outcomes(key).ok_or("callee-facts-missing")?;
        let mut sites = BTreeSet::new();
        for row in outcomes {
            if row.site().owner() != owner
                || !sites.insert(row.site().clone())
                || row.witnesses().is_empty()
                || row
                    .witnesses()
                    .iter()
                    .any(|witness| witness.site() != row.site())
            {
                return Err("callee-facts-identity");
            }
            let origins: BTreeSet<_> = row
                .witnesses()
                .iter()
                .map(|witness| witness.origin().clone())
                .collect();
            if &origins != row.alternatives() {
                return Err("callee-facts-alternatives");
            }
        }
        Ok(outcomes.iter().flat_map(|row| row.witnesses()).collect())
    }

    /// Membership alone is insufficient: every original root is covered once,
    /// in source order, by the same caller-to-callee edge.
    pub(in crate::mir::normal_callable_semantic_package) fn check_original_call_root_coverage_v1(
        &self,
        loan: &ObjectReturnCallQualificationV1,
        roots: &[&Rc<ResultOriginWitnessV1>],
    ) -> Result<(), &'static str> {
        if loan.witnesses().len() != roots.len() {
            return Err("callee-witness-coverage");
        }
        for (caller, callee) in loan.witnesses().iter().zip(roots) {
            let ResultWitnessStepV1::Call {
                site,
                key,
                callee: child,
                substitution,
            } = caller.step()
            else {
                return Err("callee-witness-role");
            };
            if caller.site() != loan.value()
                || site != loan.call()
                || key != loan.key()
                || substitution.is_some()
                || !Rc::ptr_eq(child, callee)
                || caller.origin() != callee.origin()
            {
                return Err("callee-witness-identity");
            }
        }
        Ok(())
    }

    /// A retained source obligation selects the existing verified terminal walk.
    pub(in crate::mir::normal_callable_semantic_package) fn has_object_call_return(
        &self,
        owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
    ) -> bool {
        self.source_rows()
            .flat_map(|(_, exits)| exits.iter())
            .any(|exit| {
                exit.site().owner() == owner
                    && self.object_return_qualification(exit.site()).is_some()
            })
    }

    /// Retain exact callee call-return dependencies before caller observation.
    /// Primitive leaf returns need no dependency; none issues result execution.
    pub(in crate::mir::normal_callable_semantic_package) fn object_return_dependencies(
        &self,
        key: &CanonicalSameModuleCallableKeyV1,
        owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
    ) -> Option<Box<[ObjectReturnCallQualificationV1]>> {
        let class = self.get(key)?;
        if !matches!(
            class,
            OrdinaryNewResultClassV1::Object(_) | OrdinaryNewResultClassV1::NullableObject(_)
        ) {
            return None;
        }
        let exits = self.outcomes(key)?;
        if exits.is_empty() {
            return None;
        }
        let mut dependencies = Vec::new();
        for exit in exits {
            if exit.site().owner() != owner || exit.witnesses().is_empty() {
                return None;
            }
            if exit
                .witnesses()
                .iter()
                .any(|witness| matches!(witness.step(), ResultWitnessStepV1::Call { .. }))
            {
                let loan = self.object_return_qualification(exit.site())?;
                if loan.class().class() != class.class() {
                    return None;
                }
                dependencies.push(loan);
            } else if !exit.witnesses().iter().all(|witness| {
                witness.site() == exit.site()
                    && match (witness.step(), witness.origin()) {
                        (ResultWitnessStepV1::NullLiteral, ResultValueOriginV1::Null) => true,
                        (
                            ResultWitnessStepV1::FreshConstruction,
                            ResultValueOriginV1::Fresh(name),
                        ) => Some(name.as_ref()) == class.class(),
                        (ResultWitnessStepV1::LocalConstruction(source), ResultValueOriginV1::Fresh(name)) =>
                            source.binding.owner() == witness.site().owner()
                                && source.acquisition.owner() == witness.site().owner()
                                && source.construction.class() == name.as_ref()
                                && Some(name.as_ref()) == class.class(),
                        _ => false,
                    }
            }) {
                return None;
            }
        }
        (!dependencies.is_empty()).then(|| dependencies.into_boxed_slice())
    }

    /// All original return values associated with one acquisition. No single
    /// terminal value stands in for another return of the same received local.
    pub(in crate::mir::normal_callable_semantic_package) fn qualifications_for_call(
        &self,
        call: &OwnedExprSiteV1,
        key: &CanonicalSameModuleCallableKeyV1,
    ) -> Box<[ObjectReturnCallQualificationV1]> {
        self.qualifications_at_call(call)
            .into_vec()
            .into_iter()
            .filter(|loan| loan.key() == key)
            .collect()
    }

    /// Original immutable loans select a demand even when its target is missing.
    /// This projection neither solves a result nor issues source authority.
    pub(in crate::mir::normal_callable_semantic_package) fn qualifications_at_call(
        &self,
        call: &OwnedExprSiteV1,
    ) -> Box<[ObjectReturnCallQualificationV1]> {
        let mut loans: Vec<_> = self
            .source_rows()
            .flat_map(|(_, exits)| exits.iter())
            .filter_map(|exit| self.object_return_qualification(exit.site()))
            .filter(|loan| loan.call() == call)
            .collect();
        loans.sort_by(|a, b| a.value().cmp(b.value()));
        loans.into_boxed_slice()
    }

    /// Only the existing solver product can lend this source qualification.
    /// The terminal observer must still seal arguments/live receiver and the
    /// completed-index owner must verify exact callee lifecycle obligations.
    pub(crate) fn object_return_qualification(
        &self,
        value: &OwnedExprSiteV1,
    ) -> Option<ObjectReturnCallQualificationV1> {
        let mut rows = self
            .source_rows()
            .flat_map(|(_, exits)| exits.iter())
            .filter(|row| row.site() == value);
        let row = rows.next()?;
        if rows.next().is_some() {
            return None;
        }
        let first = row.witnesses().first()?;
        let ResultWitnessStepV1::Call {
            site: call, key, ..
        } = first.step()
        else {
            return None;
        };
        if call.owner() != value.owner() {
            return None;
        }
        let class = self.get(key)?;
        if !matches!(
            class,
            OrdinaryNewResultClassV1::Object(_) | OrdinaryNewResultClassV1::NullableObject(_)
        ) {
            return None;
        }
        let callee_exits = self.outcomes(key)?;
        for witness in row.witnesses() {
            let ResultWitnessStepV1::Call {
                site,
                key: target,
                callee,
                substitution,
            } = witness.step()
            else {
                return None;
            };
            if witness.site() != value
                || site != call
                || target != key
                || substitution.is_some()
                || !callee_exits
                    .iter()
                    .flat_map(|exit| exit.witnesses())
                    .any(|candidate| Rc::ptr_eq(candidate, callee))
            {
                return None;
            }
            match witness.origin() {
                ResultValueOriginV1::Null => {}
                ResultValueOriginV1::Fresh(name) if Some(name.as_ref()) == class.class() => {}
                _ => return None,
            }
        }
        Some(ObjectReturnCallQualificationV1 {
            value: value.clone(),
            call: call.clone(),
            key: key.clone(),
            class: class.clone(),
            witnesses: row.witnesses().iter().map(Rc::clone).collect(),
        })
    }
}

#[cfg(test)]
#[path = "object_return_loan_tests.rs"]
mod tests;
