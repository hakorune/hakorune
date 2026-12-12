//! Source-bound Dynamic member target admission.
//!
//! This module owns message/source identity only. It does not issue a result
//! class, effect envelope, Home ABI, provider, Recipe item, or MIR value.

use std::collections::BTreeSet;

use crate::mir::builder::{CanonicalSameModuleCallableKeyV1, VerifiedSourceBackedDynamicCallableV1};
#[cfg(test)]
use crate::mir::builder::{
    issue_catalog_callable_owner_link_v1, issue_source_backed_dynamic_callable_v1,
    CatalogCallableOwnerLinkIssueV1, VerifiedCatalogCallableOwnerLinkV1,
    VerifiedNormalCallableSemanticSourceV1,
};
use crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1;
use crate::mir::resolved_semantics::{
    BindingRefV1, FunctionOwnerIdV1, ResolvedLexicalRefV1, ResolvedMethodCallReceiverSourceV1,
    SourceExprSiteV1,
};

#[cfg(test)]
use super::{VerifiedSourceCallTargetCatalogV1, VerifiedSourceCallTargetV1};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::mir) enum DynamicMemberSourceUnresolvedV1 {
    DynamicOriginEvidenceUnavailable(Box<str>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::mir) enum DynamicMemberSourceRejectV1 {
    ForeignCatalogCallable(CanonicalSameModuleCallableKeyV1),
    CallerOwnerMismatch {
        expected: FunctionOwnerIdV1,
        actual: FunctionOwnerIdV1,
    },
    ReceiverBindingOwnerMismatch(BindingRefV1),
    ArgumentResultRelationMismatch(SourceExprSiteV1),
    DuplicateOrCollidingTarget {
        caller: CanonicalSameModuleCallableKeyV1,
        site: SourceExprSiteV1,
    },
    DuplicateSourceTarget {
        owner: FunctionOwnerIdV1,
        site: SourceExprSiteV1,
    },
    #[cfg(test)]
    CatalogCallableOwnerLink(CatalogCallableOwnerLinkIssueV1),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::mir) enum DynamicMemberSourceIssueV1 {
    Unresolved(DynamicMemberSourceUnresolvedV1),
    Rejected(DynamicMemberSourceRejectV1),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DynamicMemberDispatchKeyV1 {
    selector: Box<str>,
    arity: u32,
}

impl DynamicMemberDispatchKeyV1 {
    pub(crate) fn selector(&self) -> &str {
        &self.selector
    }

    pub(crate) const fn arity(&self) -> u32 {
        self.arity
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DynamicMemberArgumentSourceV1 {
    ordinal: u32,
    site: SourceExprSiteV1,
}

impl DynamicMemberArgumentSourceV1 {
    pub(crate) const fn ordinal(&self) -> u32 {
        self.ordinal
    }

    pub(crate) const fn site(&self) -> &SourceExprSiteV1 {
        &self.site
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ReceiverOriginV1 {
    Formal(BindingRefV1),
    Carrier(std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1>),
}

/// Exact Dynamic member message/source relation for one call site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VerifiedSourceBoundDynamicMemberCallV1 {
    owner: FunctionOwnerIdV1,
    call_site: SourceExprSiteV1,
    receiver_site: SourceExprSiteV1,
    receiver_binding: BindingRefV1,
    receiver_origin: ReceiverOriginV1,
    arguments: Box<[DynamicMemberArgumentSourceV1]>,
    result_site: SourceExprSiteV1,
    dispatch: DynamicMemberDispatchKeyV1,
}

impl VerifiedSourceBoundDynamicMemberCallV1 {
    pub(crate) const fn owner(&self) -> FunctionOwnerIdV1 {
        self.owner
    }

    pub(crate) const fn call_site(&self) -> &SourceExprSiteV1 {
        &self.call_site
    }

    pub(crate) const fn receiver_site(&self) -> &SourceExprSiteV1 {
        &self.receiver_site
    }

    pub(crate) const fn receiver_binding(&self) -> BindingRefV1 {
        self.receiver_binding
    }

    pub(crate) fn dynamic_origin(&self) -> Option<BindingRefV1> {
        match &self.receiver_origin {
            ReceiverOriginV1::Formal(binding) => Some(*binding),
            ReceiverOriginV1::Carrier(_) => None,
        }
    }

    pub(crate) fn carrier_receiver_v1(&self) -> Option<&crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1> {
        match &self.receiver_origin {
            ReceiverOriginV1::Carrier(frame) => Some(frame.as_ref()),
            ReceiverOriginV1::Formal(_) => None,
        }
    }

    /// Use the prefix's existing proof of the original reaching read and live
    /// Home. Recheck its binding against this exact call's receiver.
    pub(crate) fn from_carrier_read_v1(
        input: ResolvedFunctionLoweringInputV1<'_>,
        site: &SourceExprSiteV1,
        read: &crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1,
    ) -> Option<Self> {
        let call = input.function().method_call_source_v1(site)?;
        use crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1 as Reference;
        let binding = read.binding();
        let exact_read = match read {
            Reference::DynamicInvocationResult(frame) => frame.is_dynamic_value() && frame.source().owner() == input.owner(),
            Reference::LoopDynamic(read) => read.read() == call.receiver_site(),
            _ => false,
        };
        if call.owner() != input.owner()
            || !exact_read
            || call.result_site() != call.site()
            || call.arguments().len() != call.arity() as usize
            || call.receiver() != ResolvedMethodCallReceiverSourceV1::Lexical(ResolvedLexicalRefV1::Local(binding))
            || input.function().variable_ref(call.receiver_site()) != Some(ResolvedLexicalRefV1::Local(binding))
        {
            return None;
        }
        Some(Self::from_original(
            input.owner(), call, binding, ReceiverOriginV1::Carrier(std::rc::Rc::new(read.clone())),
        ))
    }

    fn from_original(
        owner: FunctionOwnerIdV1,
        call: &crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1,
        receiver_binding: BindingRefV1,
        receiver_origin: ReceiverOriginV1,
    ) -> Self {
        Self {
            owner,
            call_site: call.site().clone(),
            receiver_site: call.receiver_site().clone(),
            receiver_binding,
            receiver_origin,
            arguments: call.arguments().iter().map(|row| DynamicMemberArgumentSourceV1 {
                ordinal: row.ordinal(),
                site: row.site().clone(),
            }).collect(),
            result_site: call.result_site().clone(),
            dispatch: DynamicMemberDispatchKeyV1 {
                selector: call.selector().into(),
                arity: call.arity(),
            },
        }
    }

    pub(crate) fn arguments(&self) -> &[DynamicMemberArgumentSourceV1] {
        &self.arguments
    }

    pub(crate) const fn result_site(&self) -> &SourceExprSiteV1 {
        &self.result_site
    }

    pub(crate) const fn dispatch(&self) -> &DynamicMemberDispatchKeyV1 {
        &self.dispatch
    }
}

/// Issue owned route-neutral Dynamic call relations from one resolved owner.
///
/// The returned rows carry no callable-catalog key or borrow. A later catalog
/// adapter may add placement, while the canonical Recipe co-seal consumes the
/// same source relations directly.
pub(in crate::mir) fn issue_source_bound_dynamic_member_calls_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    dynamic: &VerifiedSourceBackedDynamicCallableV1,
) -> Result<Box<[VerifiedSourceBoundDynamicMemberCallV1]>, DynamicMemberSourceIssueV1> {
    let owner = input.owner();
    if dynamic.owner() != owner {
        return Err(owner_mismatch(owner, dynamic.owner()));
    }
    let ledger = input
        .forest()
        .callable_source_ledger(owner)
        .map_err(|error| {
            DynamicMemberSourceIssueV1::Unresolved(
                DynamicMemberSourceUnresolvedV1::DynamicOriginEvidenceUnavailable(
                    format!("{error:?}").into(),
                ),
            )
        })?;

    let mut calls = ledger
        .method_calls()
        .map(|(_, call)| call)
        .collect::<Vec<_>>();
    calls.sort_by(|left, right| left.site().cmp(right.site()));

    let mut seen = BTreeSet::new();
    let mut rows = Vec::new();
    for call in calls {
        if call.owner() != owner {
            return Err(owner_mismatch(owner, call.owner()));
        }
        if call.result_site() != call.site()
            || call.arguments().len() != call.arity() as usize
            || call
                .arguments()
                .iter()
                .enumerate()
                .any(|(ordinal, row)| row.ordinal() as usize != ordinal)
        {
            return Err(DynamicMemberSourceIssueV1::Rejected(
                DynamicMemberSourceRejectV1::ArgumentResultRelationMismatch(call.site().clone()),
            ));
        }
        let ResolvedMethodCallReceiverSourceV1::Lexical(ResolvedLexicalRefV1::Local(
            receiver_binding,
        )) = call.receiver()
        else {
            continue;
        };
        if receiver_binding.owner() != owner {
            return Err(DynamicMemberSourceIssueV1::Rejected(
                DynamicMemberSourceRejectV1::ReceiverBindingOwnerMismatch(receiver_binding),
            ));
        }
        let Some(dynamic_origin) = dynamic.origin_for_binding(receiver_binding) else {
            continue;
        };
        if !seen.insert(call.site().clone()) {
            return Err(DynamicMemberSourceIssueV1::Rejected(
                DynamicMemberSourceRejectV1::DuplicateSourceTarget {
                    owner,
                    site: call.site().clone(),
                },
            ));
        }
        rows.push(VerifiedSourceBoundDynamicMemberCallV1::from_original(
            owner, call, receiver_binding, ReceiverOriginV1::Formal(dynamic_origin),
        ));
    }
    Ok(rows.into_boxed_slice())
}

#[cfg(test)]
impl<'catalog> VerifiedSourceCallTargetCatalogV1<'catalog> {
    /// Extends the catalog from every cataloged callable in one
    /// complete semantic-source batch. Top-level functions are deliberately
    /// outside the same-module callable catalog and remain untouched.
    pub(in crate::mir) fn extend_complete_dynamic_sources(
        mut self,
        source: &VerifiedNormalCallableSemanticSourceV1<'_>,
    ) -> Result<Self, DynamicMemberSourceIssueV1> {
        for key in source.keys() {
            let loan = source.loan(key).map_err(|error| {
                DynamicMemberSourceIssueV1::Unresolved(
                    DynamicMemberSourceUnresolvedV1::DynamicOriginEvidenceUnavailable(error.into()),
                )
            })?;
            let link = match issue_catalog_callable_owner_link_v1(loan, self.declarations) {
                Ok(link) => link,
                Err(CatalogCallableOwnerLinkIssueV1::CatalogedCallableRequired) => continue,
                Err(error) => {
                    return Err(DynamicMemberSourceIssueV1::Rejected(
                        DynamicMemberSourceRejectV1::CatalogCallableOwnerLink(error),
                    ))
                }
            };
            self = self.extend_dynamic_members(link)?;
        }
        Ok(self)
    }

    /// Atomically extends the one route-neutral catalog with Dynamic rows.
    ///
    /// The caller identity comes only from `link`; selector, arity, receiver,
    /// argument order, and result site come only from the resolver-owned call
    /// rows. Any failure drops this unpublished catalog value.
    pub(in crate::mir) fn extend_dynamic_members(
        mut self,
        link: VerifiedCatalogCallableOwnerLinkV1<'_>,
    ) -> Result<Self, DynamicMemberSourceIssueV1> {
        let (caller, source) = link.into_parts();
        if self.declarations.declaration(&caller).is_none() {
            return Err(DynamicMemberSourceIssueV1::Rejected(
                DynamicMemberSourceRejectV1::ForeignCatalogCallable(caller),
            ));
        }
        let input = source.input();
        let dynamic = issue_source_backed_dynamic_callable_v1(input).map_err(|error| {
            DynamicMemberSourceIssueV1::Unresolved(
                DynamicMemberSourceUnresolvedV1::DynamicOriginEvidenceUnavailable(error.into()),
            )
        })?;
        for target in issue_source_bound_dynamic_member_calls_v1(input, &dynamic)? {
            let row_key = (caller.clone(), target.call_site().clone());
            if self.rows.contains_key(&row_key) {
                return Err(DynamicMemberSourceIssueV1::Rejected(
                    DynamicMemberSourceRejectV1::DuplicateOrCollidingTarget {
                        caller,
                        site: target.call_site().clone(),
                    },
                ));
            }
            self.rows
                .insert(row_key, VerifiedSourceCallTargetV1::DynamicMember(target));
        }
        Ok(self)
    }
}

fn owner_mismatch(
    expected: FunctionOwnerIdV1,
    actual: FunctionOwnerIdV1,
) -> DynamicMemberSourceIssueV1 {
    DynamicMemberSourceIssueV1::Rejected(DynamicMemberSourceRejectV1::CallerOwnerMismatch {
        expected,
        actual,
    })
}
