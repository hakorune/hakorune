//! Structural use closure inside the ordinary lexical-call owner.
//!
//! This draft is not ABI authority. Argument rows remain unresolved until
//! the same package issuer joins their exact selected target/formal and
//! verifies all incoming edges and live actuals. No carrier is installed here.

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::mir::callable_parameter_contract::CallableParameterContractKindV1;
use crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1;
use crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1;
use crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractDeclarationV1;
use crate::mir::normal_callable_semantic_package::VerifiedInstanceConstructorSemanticBatchV1;
use crate::mir::normal_callable_semantic_package::ordinary_new_coseal::{field_write_claim, result_class_claim};
use crate::mir::resolved_semantics::{
    BindingKindV1, BindingRefV1, FunctionOwnerIdV1, OwnedExprSiteV1, ResolvedAssignmentTargetV1,
    ResolvedLexicalRefV1, SourceBindingSiteV1, SourceExprSiteV1, SourceNodeSiteV1,
};

#[path = "ordinary_new_borrowed_formal_use_array_element.rs"]
mod array_element;
pub(super) use array_element::GuardedFormalFieldIndexV1;
use crate::mir::normal_callable_semantic_package::CanonicalArrayFieldReadSourceV1;

#[path = "ordinary_new_borrowed_formal_use_field_read.rs"]
mod field_read;

#[path = "ordinary_new_borrowed_formal_use_source_effects.rs"]
mod source_effects;
pub(super) use source_effects::BorrowedFormalSourceUseContextV1;

#[path = "ordinary_new_borrowed_formal_use_new_argument.rs"]
mod new_argument;

#[path = "ordinary_new_borrowed_formal_use_call_operand.rs"]
mod call_operand;
#[path = "ordinary_new_borrowed_formal_use_operands.rs"]
mod operands;
use call_operand::IntegerCallOperandSourceV1;
pub(super) use call_operand::StaticOperandContextV1;
pub(super) use operands::{compare_operand_kind, null_compare_operand_kind, null_compare_operand_within_v1};

#[path = "ordinary_new_borrowed_guarded_actual.rs"]
mod guarded_actual;
pub(in crate::mir) use guarded_actual::CheckedIntegerGuardV1;
pub(super) use guarded_actual::{BorrowedGuardedActualV1, CheckedIntegerOperandReachV1};

#[path = "ordinary_new_borrowed_mul_source.rs"]
mod mul_source;
pub(in crate::mir) use mul_source::{BorrowedMulSideV1, BorrowedMulSourceV1};

use operands::{
    loop_condition_operand_kind_v1,
    add_operand_kind, normal_integer_operand,
    use_dominated_by_if,
};

#[derive(Debug, PartialEq, Eq)]
pub(in crate::mir::normal_callable_semantic_package) enum BorrowedFormalUseDraftErrorV1 {
    SourceIdentity,
    Rebound(BindingRefV1),
    AliasDeclaration(BindingRefV1),
    AnnotatedAlias(BindingRefV1),
    Captured(BindingRefV1),
    UnsupportedUse(OwnedExprSiteV1),
    AmbiguousUse(OwnedExprSiteV1),
}

/// Immutable original operands lent by the existing checked-compare classifier.
/// No ValueId, physical coordinate, or transport authority is issued here.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::mir::normal_callable_semantic_package) struct BorrowedCompareSourceV1 {
    operator: crate::mir::resolved_semantics::ResolvedBinaryOperatorV1,
    left: OwnedExprSiteV1,
    right: OwnedExprSiteV1,
    integer_literal: Option<(OwnedExprSiteV1, i64)>,
    integer_call: Option<IntegerCallOperandSourceV1>,
    envelope:
        &'static crate::mir::dynamic_operator_contract::VerifiedDynamicOperatorExecutionEnvelopeV1,
}

impl BorrowedCompareSourceV1 {
    /// Original source-only call child; this is not a physical result value.
    pub(in crate::mir::normal_callable_semantic_package) fn integer_call_source(
        &self,
    ) -> Option<&Rc<crate::mir::normal_callable_semantic_package::qualified_static_call_claim::incoming_source::StaticIncomingSourceV1>>{
        self.integer_call
            .as_ref()
            .map(IntegerCallOperandSourceV1::original)
    }

    pub(in crate::mir::normal_callable_semantic_package) fn comparison_parts(
        &self,
    ) -> (
        crate::mir::resolved_semantics::ResolvedBinaryOperatorV1,
        &OwnedExprSiteV1,
        &OwnedExprSiteV1,
        &'static crate::mir::dynamic_operator_contract::VerifiedDynamicOperatorExecutionEnvelopeV1,
    ) {
        (self.operator, &self.left, &self.right, self.envelope)
    }

    pub(in crate::mir::normal_callable_semantic_package) fn integer_literal(
        &self,
    ) -> Option<(&OwnedExprSiteV1, i64)> {
        self.integer_literal
            .as_ref()
            .map(|(site, value)| (site, *value))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum BorrowedFormalUseDraftKindV1 {
    /// Exact returned-New child borrow; no numeric guard or field permission.
    ConstructionChildArgument {
        relations: Box<[Rc<result_class_claim::SourceConstructionChildRelationV1>]>,
    },
    BorrowedFormalReturn {
        exit: crate::mir::resolved_semantics::SourceStmtSiteV1,
        source: Box<result_class_claim::BorrowedFormalReturnSourceLoanV1>,
    },
    FieldWriteReceiver {
        source: field_write_claim::OriginalFieldWriteSourceLoanV1,
        // Original guard requirement; only Home branch reach proves non-null.
        guard: SourceNodeSiteV1,
    },
    FieldWriteValue {
        source: field_write_claim::OriginalFieldWriteSourceLoanV1,
        reach: guarded_actual::CheckedIntegerOperandReachV1,
    },
    Copy {
        destination: BindingRefV1,
    },
    /// Exact argument position only. This is not a selected forwarding edge.
    UnresolvedArgument {
        call: OwnedExprSiteV1,
        ordinal: u32,
    },
    /// Original actual of one source-bound Dynamic invocation. This is a
    /// synchronous use, not a statically selected callee's forwarding edge.
    DynamicInvocationArgument {
        call: OwnedExprSiteV1,
        ordinal: u32,
    },
    DynamicComparisonOperand { binary: OwnedExprSiteV1 },
    /// Exact direct receiver use of a lexical borrowed formal. Object class
    /// and input compatibility remain obligations of the source input join.
    InstanceMethodReceiver {
        call: OwnedExprSiteV1,
    },
    /// Exact relational operand in a resolver-indexed loop condition. This
    /// records use shape only; the input cohort must still ground its class.
    LoopConditionOperand {
        loop_site: crate::mir::resolved_semantics::SourceStmtSiteV1,
        binary: OwnedExprSiteV1,
    },
    /// A checked-compare operand use admitted under the existing operation
    /// owner's `Greater(NormalInteger, NormalInteger)` view envelope. The
    /// binary site pins the sole admitted operand use; the view stays lent
    /// to this binding/ValueId only.
    CompareOperand {
        binary: OwnedExprSiteV1,
        source: Rc<BorrowedCompareSourceV1>,
    },
    /// An ordered `+` operand use dominated by an admitted checked compare
    /// of the same formal, under the operation owner's
    /// `Add(NormalInteger, NormalInteger)` envelope. The lent view carries
    /// no borrowed identity into the fresh-integer result.
    AddOperand {
        binary: OwnedExprSiteV1,
    },
    /// Exact ordered Mul product, including each operand's original guard.
    /// This does not use the legacy Add count-only admission.
    MulOperand {
        binary: OwnedExprSiteV1,
        source: Rc<BorrowedMulSourceV1>,
        side: BorrowedMulSideV1,
    },
    /// Exact value Return after the SAME checked Compare in one sequence.
    /// This source use neither changes the tagged carrier nor activates entry.
    IntegerReturn {
        exit: crate::mir::resolved_semantics::SourceStmtSiteV1,
        guard: Rc<guarded_actual::CheckedIntegerGuardV1>,
    },
    /// The value argument of a `.set(index, value)` element write on a
    /// proven `me.<ArrayBox>` receiver, dominated by an admitted checked
    /// compare of the same formal. The call site pins the sole admitted
    /// operand use; the receiver and index never carry the lent view.
    ArrayElementValue {
        call: OwnedExprSiteV1,
    },
    /// Deferred exact formal-field index and checked value; class stays with Home.
    ArrayElementFieldIndexValue {
        call: OwnedExprSiteV1,
        index: Rc<array_element::GuardedFormalFieldIndexV1>,
        receiver: Rc<CanonicalArrayFieldReadSourceV1>,
        reach: guarded_actual::CheckedIntegerOperandReachV1,
    },
    /// One argument position of a `new <Child>(...)` construction dominated
    /// by an admitted checked compare of the same formal. The (new site,
    /// ordinal) pair pins the sole admitted argument use; the transport
    /// spells the tagged actual only for this exact ordinal.
    NewArgument {
        site: OwnedExprSiteV1,
        ordinal: u32,
    },
    /// A `==` operand of an admitted null equality: the binary is a direct
    /// `if` condition and the sibling is the exact `null` literal, under
    /// the operation owner's `Equal(Dynamic, Null)` envelope. The lent
    /// view is read-only and non-suspending; the false successor supplies
    /// non-null only — never Integer, class or liveness.
    NullCompareOperand {
        binary: OwnedExprSiteV1,
    },
    /// The receiver of a `formal.field` read dominated by an admitted null
    /// compare of the same formal — the surviving successor is the only
    /// path where the borrowed object is live. The FieldAccess site pins
    /// the sole admitted read; class and field declaration belong to the
    /// issuer's sealed object view, never to this draft.
    FieldReadOperand {
        site: OwnedExprSiteV1,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::mir::normal_callable_semantic_package) struct BorrowedFormalUseDraftRowV1 {
    pub(super) site: OwnedExprSiteV1,
    pub(super) binding: BindingRefV1,
    pub(super) formal: BindingRefV1,
    pub(super) kind: BorrowedFormalUseDraftKindV1,
}

#[derive(Debug)]
pub(in crate::mir::normal_callable_semantic_package) struct BorrowedFormalUsesDraftV1 {
    /// Includes ignored formals and each direct Copy's actual binding.
    pub(super) origins: BTreeMap<BindingRefV1, BindingRefV1>,
    pub(super) uses: Box<[BorrowedFormalUseDraftRowV1]>,
}

impl BorrowedFormalUsesDraftV1 {
    pub(super) fn unresolved_argument_uses_v1<'a>(
        &'a self,
        call: &'a OwnedExprSiteV1,
    ) -> impl Iterator<Item = (u32, &'a BorrowedFormalUseDraftRowV1)> + 'a {
        self.uses.iter().filter_map(move |row| match &row.kind {
            BorrowedFormalUseDraftKindV1::UnresolvedArgument { call: original, ordinal }
                if original == call => Some((*ordinal, row)),
            _ => None,
        })
    }

    pub(super) fn has_forward_argument_v1(&self, call: &OwnedExprSiteV1) -> bool {
        self.unresolved_argument_uses_v1(call).any(|(_, row)| {
            row.site.owner() == call.owner() && self.origins.get(&row.binding) == Some(&row.formal)
        })
    }

    pub(super) fn corroborates_forward_argument_v1(
        &self, call: &OwnedExprSiteV1, ordinal: u32, site: &SourceExprSiteV1,
        binding: BindingRefV1, root: BindingRefV1,
    ) -> Option<Result<&BorrowedFormalUseDraftRowV1, ()>> {
        let mut uses = self.uses.iter().filter(|row| row.site.site() == site);
        let row = uses.next()?;
        let exact = uses.next().is_none()
            && [binding.owner(), root.owner(), row.site.owner()].iter().all(|owner| *owner == call.owner())
            && row.binding == binding && row.formal == root
            && self.origins.get(&binding) == Some(&root)
            && matches!(&row.kind, BorrowedFormalUseDraftKindV1::UnresolvedArgument {
                call: original, ordinal: index,
            } if original == call && *index == ordinal);
        Some(exact.then_some(row).ok_or(()))
    }

    /// Read the original source row and replay its SAME guard/exit/value
    /// correspondence. This is source proof, never entry or ABI permission.
    pub(super) fn integer_return_at(
        &self,
        input: ResolvedFunctionLoweringInputV1<'_>,
        value: &OwnedExprSiteV1,
    ) -> Result<Option<&BorrowedFormalUseDraftRowV1>, BorrowedFormalUseDraftErrorV1> {
        if value.owner() != input.owner() {
            return Err(BorrowedFormalUseDraftErrorV1::SourceIdentity);
        }
        let mut rows = self.uses.iter().filter(|row| &row.site == value);
        let Some(row) = rows.next() else {
            return Ok(None);
        };
        if rows.next().is_some() {
            return Err(BorrowedFormalUseDraftErrorV1::AmbiguousUse(value.clone()));
        }
        let BorrowedFormalUseDraftKindV1::IntegerReturn { guard, .. } = &row.kind else {
            return Ok(None);
        };
        if self.origins.get(&row.binding) != Some(&row.formal)
            || guard
                .return_kind(input, row.formal, row.binding, value.site())
                .as_ref()
                != Some(&row.kind)
        {
            return Err(BorrowedFormalUseDraftErrorV1::SourceIdentity);
        }
        Ok(Some(row))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum BorrowedForwardJoinDraftErrorV1 {
    MissingCall(OwnedExprSiteV1),
    CallIdentity(OwnedExprSiteV1),
    MissingCallee(OwnedExprSiteV1),
    FormalIdentity(OwnedExprSiteV1),
}

#[derive(Debug)]
pub(super) struct BorrowedForwardUseDraftRowV1 {
    pub(super) site: OwnedExprSiteV1,
    pub(super) binding: BindingRefV1,
    pub(super) source_formal: BindingRefV1,
    pub(super) call: OwnedExprSiteV1,
    pub(super) target: hakorune_mir_defs::CanonicalSameModuleCallableKeyV1,
    pub(super) ordinal: u32,
    pub(super) callee_formal: BindingRefV1,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum BorrowedIncomingDraftErrorV1 {
    SourceIdentity,
    BatchLoan,
    UnresolvedCaller(OwnedExprSiteV1),
    OutsideOrdinaryScope(OwnedExprSiteV1),
    ArgumentTypeMismatch {
        call: OwnedExprSiteV1,
        ordinal: u32,
        target: hakorune_mir_defs::CanonicalSameModuleCallableKeyV1,
        expected: Box<str>,
        location: [usize; 2],
    },
    CallIdentity(OwnedExprSiteV1),
    NoIncoming(FunctionOwnerIdV1),
}

#[derive(Debug, Clone)]
pub(in crate::mir::normal_callable_semantic_package) struct BorrowedIncomingCallDraftV1 {
    pub(super) source: BorrowedIncomingSourceV1,
    pub(super) call: OwnedExprSiteV1,
    pub(super) callee: FunctionOwnerIdV1,
    pub(super) arguments: Box<[(u32, SourceExprSiteV1, BindingRefV1)]>,
    pub(super) contract: crate::mir::normal_callable_semantic_package::model::CallableParameterDeclarationLoanV1,
}

impl BorrowedIncomingCallDraftV1 {
    pub(super) fn original_contract_v1(
        &self,
        catalog: &OwnedCallableParameterContractsV1,
        missing: &str,
        mismatch: &str,
        formal_drift: &str,
    ) -> Result<&OwnedCallableParameterContractDeclarationV1, String> {
        let declaration = self.contract.require_from_v1(
            catalog, || super::freeze(missing), || super::freeze(mismatch), || super::freeze(formal_drift),
        )?;
        if self.callee != declaration.owner
            || self.source.callee_owner() != self.callee
            || self.source.target_batch_slot() != declaration.batch_slot
            || self.source.call_site() != &self.call
        {
            return Err(super::freeze(mismatch));
        }
        Ok(declaration)
    }

    pub(super) fn accepts_fresh_take_source_v1(
        &self,
        ordinal: u32,
        construction: &crate::mir::resolved_semantics::ResolvedNewExpressionSourceV1,
        contracts: &OwnedCallableParameterContractsV1,
    ) -> bool {
        self.source.argument_sites().get(ordinal as usize) == Some(construction.site())
            && self.contract.require_from_v1(contracts, || (), || (), || ()).is_ok_and(|contract|
                contract.parameters.get(ordinal as usize)
                    .is_some_and(|parameter| parameter.takes_fresh_construction_v1(construction)))
    }

    pub(super) fn corroborates_borrowed_formals_v1(
        &self,
        contract: &OwnedCallableParameterContractDeclarationV1,
    ) -> bool {
        contract.parameters.iter()
            .zip(self.source.argument_sites())
            .filter(|(formal, _)| contract.borrows_ordinary_input_v1(formal))
            .map(|(formal, site)| (formal.ordinal, site, formal.binding))
            .eq(self.arguments.iter().map(|(ordinal, site, binding)| (*ordinal, site, *binding)))
    }
}

#[path = "ordinary_new_borrowed_call_source.rs"]
mod call_source;
pub(super) use call_source::{borrow_call_sources_v1, BorrowedIncomingCallLoanV1};
#[path = "ordinary_new_borrowed_incoming_source.rs"]
mod incoming_source;
pub(super) use incoming_source::BorrowedIncomingSourceV1;

#[path = "ordinary_new_borrowed_formal_incoming.rs"]
mod incoming;
pub(in crate::mir::normal_callable_semantic_package) use incoming::exact_bool_value_return_site_v1;
#[cfg(test)]
pub(super) use incoming::inventory_borrowed_incoming_calls_v1;
pub(super) use incoming::{
    inventory_borrowed_incoming_with_stored_dispatch_v1, BorrowedIncomingInventoryV1, SourceIncomingRefusalsV1,
    StaticIncomingContextV1,
};

/// Existing direct-test adapter uses the same whole-batch scan.
#[cfg(test)]
pub(super) fn draft_borrowed_incoming_calls_v1(
    batch: &crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticBatchV1,
    selected: &super::VerifiedSelectedCallableBatchMapV1,
    drafts: &BTreeMap<FunctionOwnerIdV1, BorrowedFormalUsesDraftV1>,
    contracts: &OwnedCallableParameterContractsV1,
    calls: &BTreeMap<OwnedExprSiteV1, &super::LexicalInstanceCallSourceTargetV1>,
    ordinary_callers: &std::collections::BTreeSet<FunctionOwnerIdV1>,
) -> Result<Box<[BorrowedIncomingCallDraftV1]>, BorrowedIncomingDraftErrorV1> {
    inventory_borrowed_incoming_calls_v1(
        batch,
        selected,
        drafts,
        contracts,
        calls,
        ordinary_callers,
        None,
    )?
    .project(&drafts.keys().copied().collect())
}

#[path = "ordinary_new_borrowed_formal_forward_join.rs"]
mod forward_join;
pub(super) use forward_join::join_borrowed_forward_uses_v1;

#[derive(Debug)]
pub(super) struct BorrowedFormalSourceProductV1 {
    pub(super) original: Rc<OriginalFormalUseSourceV1>,
    pub(super) draft: Result<BorrowedFormalUsesDraftV1, BorrowedFormalUseDraftErrorV1>,
    pub(super) guarded_actuals: BTreeMap<(OwnedExprSiteV1, u32), BorrowedGuardedActualV1>,
}

/// Direct adapters borrow the same source product, never a second use scan.
#[cfg(test)]
pub(super) fn draft_borrowed_formal_uses_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    contract: &OwnedCallableParameterContractDeclarationV1,
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    receiver: Option<(BindingRefV1, &crate::parser::ParserOrdinaryBoxSourceRowV1)>,
) -> Result<BorrowedFormalUsesDraftV1, BorrowedFormalUseDraftErrorV1> {
    draft_borrowed_formal_source_product_v1(input, contract, constructors, receiver, None)?.draft
}

#[cfg(test)]
pub(super) fn draft_borrowed_formal_source_product_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    contract: &OwnedCallableParameterContractDeclarationV1,
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    receiver: Option<(BindingRefV1, &crate::parser::ParserOrdinaryBoxSourceRowV1)>,
    static_operands: Option<&StaticOperandContextV1<'_>>,
) -> Result<BorrowedFormalSourceProductV1, BorrowedFormalUseDraftErrorV1> {
    draft_borrowed_formal_source_product_with_origins_v1(
        input, contract, constructors, receiver, static_operands, None,
    )
}

#[path = "ordinary_new_borrowed_formal_use_original.rs"]
mod original_uses;
pub(super) use original_uses::{OriginalFormalUseSourceV1, OriginalFormalReadLoanV1};

#[cfg(test)]
pub(super) fn draft_borrowed_formal_source_product_with_origins_v1(
    input: ResolvedFunctionLoweringInputV1<'_>, contract: &OwnedCallableParameterContractDeclarationV1,
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    receiver: Option<(BindingRefV1, &crate::parser::ParserOrdinaryBoxSourceRowV1)>,
    static_operands: Option<&StaticOperandContextV1<'_>>,
    source_uses: Option<&BorrowedFormalSourceUseContextV1<'_>>,
) -> Result<BorrowedFormalSourceProductV1, BorrowedFormalUseDraftErrorV1> {
    let original = OriginalFormalUseSourceV1::issue(input, contract)?;
    classify_original_formal_uses_v1(input, contract, constructors, receiver, static_operands, source_uses, original)
}

pub(super) fn classify_original_formal_uses_v1(
    input: ResolvedFunctionLoweringInputV1<'_>, contract: &OwnedCallableParameterContractDeclarationV1,
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    receiver: Option<(BindingRefV1, &crate::parser::ParserOrdinaryBoxSourceRowV1)>,
    static_operands: Option<&StaticOperandContextV1<'_>>,
    source_uses: Option<&BorrowedFormalSourceUseContextV1<'_>>,
    original: Rc<OriginalFormalUseSourceV1>,
) -> Result<BorrowedFormalSourceProductV1, BorrowedFormalUseDraftErrorV1> {
    match classify_borrowed_formal_source_product_v1(input, contract, constructors, receiver, static_operands, source_uses, Rc::clone(&original)) {
        Ok(product) => Ok(product),
        Err(BorrowedFormalUseDraftErrorV1::SourceIdentity) => Err(BorrowedFormalUseDraftErrorV1::SourceIdentity),
        Err(error) => Ok(BorrowedFormalSourceProductV1 { original, draft: Err(error), guarded_actuals: BTreeMap::new() }),
    }
}

fn instance_method_receiver_kind_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    origins: &BTreeMap<BindingRefV1, BindingRefV1>,
    site: &SourceExprSiteV1,
) -> Result<Option<BorrowedFormalUseDraftKindV1>, BorrowedFormalUseDraftErrorV1> {
    use crate::mir::resolved_semantics::ResolvedMethodCallReceiverSourceV1 as Receiver;
    let Some(call) = input.function().method_receiver_at(site).map_err(|()| {
        BorrowedFormalUseDraftErrorV1::AmbiguousUse(OwnedExprSiteV1::new(input.owner(), site.clone()))
    })? else {
        return Ok(None);
    };
    let Receiver::Lexical(ResolvedLexicalRefV1::Local(binding)) = call.receiver() else {
        return Ok(None);
    };
    if !origins.contains_key(&binding) {
        return Ok(None);
    }
    Ok(Some(BorrowedFormalUseDraftKindV1::InstanceMethodReceiver {
        call: OwnedExprSiteV1::new(input.owner(), call.site().clone()),
    }))
}

fn classify_borrowed_formal_source_product_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    contract: &OwnedCallableParameterContractDeclarationV1,
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    receiver: Option<(BindingRefV1, &crate::parser::ParserOrdinaryBoxSourceRowV1)>,
    static_operands: Option<&StaticOperandContextV1<'_>>,
    source_uses: Option<&BorrowedFormalSourceUseContextV1<'_>>,
    original: Rc<OriginalFormalUseSourceV1>,
) -> Result<BorrowedFormalSourceProductV1, BorrowedFormalUseDraftErrorV1> {
    let function = input.function();
    let mut origins = original.roots().clone();

    // Discover direct aliases to a fixed point, independent of declaration
    // iteration order. Each pass adds a finite sealed binding or terminates.
    let mut copies = BTreeMap::<SourceExprSiteV1, BindingRefV1>::new();
    loop {
        let before = origins.len();
        for initializer in original.initializers() {
            let Some(site) = initializer.initializer_site() else {
                continue;
            };
            let Some(ResolvedLexicalRefV1::Local(source)) = function.variable_ref(site) else {
                continue;
            };
            let Some(formal) = origins.get(&source).copied() else {
                continue;
            };
            let destination = initializer.binding();
            if destination.owner() != input.owner()
                || function.declaration_binding(initializer.declaration_site()) != Some(destination)
                || !matches!(
                    function.binding(destination).map(|row| row.kind()),
                    Some(BindingKindV1::Local { .. })
                )
                || original.initializers()
                    .filter(|row| row.binding() == destination)
                    .count()
                    != 1
            {
                return Err(BorrowedFormalUseDraftErrorV1::AliasDeclaration(destination));
            }
            if initializer.declared_type_name().is_some() {
                return Err(BorrowedFormalUseDraftErrorV1::AnnotatedAlias(destination));
            }
            if let Some(previous) = origins.insert(destination, formal) {
                if previous != formal {
                    return Err(BorrowedFormalUseDraftErrorV1::AliasDeclaration(destination));
                }
            }
            if let Some(previous) = copies.insert(site.clone(), destination) {
                if previous != destination {
                    return Err(BorrowedFormalUseDraftErrorV1::AmbiguousUse(
                        OwnedExprSiteV1::new(input.owner(), site.clone()),
                    ));
                }
            }
        }
        if origins.len() == before {
            break;
        }
    }

    for (_, target) in original.assignments() {
        if let ResolvedAssignmentTargetV1::BindingRebind(binding) = target {
            if origins.contains_key(binding) {
                return Err(BorrowedFormalUseDraftErrorV1::Rebound(*binding));
            }
        }
    }
    for (_, binding, _) in original.captures() {
        if origins.contains_key(binding) {
            return Err(BorrowedFormalUseDraftErrorV1::Captured(*binding));
        }
    }

    let numeric_origins: BTreeMap<_, _> = origins
        .iter()
        .filter(|(_, root)| {
            contract.parameters.iter().any(|formal| {
                formal.binding == **root
                    && formal.kind == CallableParameterContractKindV1::OpaqueHandle
            })
        })
        .map(|(binding, root)| (*binding, *root))
        .collect();

    // Admitted checked compares dominate the lent view's later uses; record
    // each compare's owning `if` statement per formal before the use loop so
    // a dominated `+` can prove its guard regardless of visit order. The
    // same pass records each admitted null compare's `if` — the surviving
    // successor is the only path where a `formal.field` read may carry a
    // live borrowed object.
    let mut compare_guards: BTreeMap<BindingRefV1, Vec<SourceNodeSiteV1>> = BTreeMap::new();
    let mut null_guards: BTreeMap<BindingRefV1, Vec<SourceNodeSiteV1>> = BTreeMap::new();
    let mut checked_compares = BTreeMap::new();
    let mut integer_guards: BTreeMap<BindingRefV1, Vec<Rc<guarded_actual::CheckedIntegerGuardV1>>> =
        BTreeMap::new();
    let mut source_reads = Vec::new();
    for (site, reference) in original.reads() {
        let ResolvedLexicalRefV1::Local(binding) = reference else {
            continue;
        };
        let Some(formal) = origins.get(binding).copied() else {
            continue;
        };
        let copy = copies.get(site).copied();
        let argument = if copy.is_none() {
            function.method_argument_at(site).map_err(|()| BorrowedFormalUseDraftErrorV1::SourceIdentity)?
        } else {
            None
        };
        source_reads.push((site, binding, formal, copy, argument));
        if copy.is_some() || argument.is_some() {
            continue;
        }
        if let Some(kind @ BorrowedFormalUseDraftKindV1::CompareOperand { .. }) =
            compare_operand_kind(
                input,
                &numeric_origins,
                constructors,
                receiver,
                site,
                static_operands,
            )?
        {
            let BorrowedFormalUseDraftKindV1::CompareOperand { binary, source } = &kind else {
                unreachable!()
            };
            integer_guards.entry(formal).or_default().push(Rc::new(
                guarded_actual::CheckedIntegerGuardV1::from_compare(
                    input,
                    formal,
                    binary,
                    source.clone(),
                )?,
            ));
            let guard = function
                .with_if_region_for_condition(binary.site(), |row| row.site().node().clone())
                .map_err(|_| BorrowedFormalUseDraftErrorV1::SourceIdentity)?;
            compare_guards.entry(formal).or_default().push(guard);
            checked_compares.insert(site.clone(), kind);
        }
        if let Some(BorrowedFormalUseDraftKindV1::NullCompareOperand { binary }) =
            null_compare_operand_kind(input, site)?
        {
            let guard = function
                .with_if_region_for_condition(binary.site(), |row| row.site().node().clone())
                .map_err(|_| BorrowedFormalUseDraftErrorV1::SourceIdentity)?;
            null_guards.entry(formal).or_default().push(guard);
        }
    }

    let mul_sources =
        mul_source::collect_mul_sources(input, &numeric_origins, &integer_guards, static_operands)?;
    let mut uses = Vec::new();
    let mut unsupported = None;
    let mut guarded_actuals = BTreeMap::new();
    for (site, binding, formal, copy, argument) in source_reads {
        let owned = OwnedExprSiteV1::new(input.owner(), site.clone());
        let mut kind = copy.map(|destination| BorrowedFormalUseDraftKindV1::Copy { destination });
        // Copies used to skip the guard pass. Check any conflicting actual
        // here at the same point in the order of use diagnostics.
        let argument = if copy.is_some() {
            function.method_argument_at(site).map_err(|()| BorrowedFormalUseDraftErrorV1::SourceIdentity)?
        } else {
            argument
        };
        if let Some((call, argument)) = argument {
            let call_site = call.site();
            if kind.is_some() {
                return Err(BorrowedFormalUseDraftErrorV1::AmbiguousUse(owned));
            }
            if let Some(fact) = integer_guards.get(&formal).and_then(|guards| {
                guards.iter().find_map(|guard| {
                    BorrowedGuardedActualV1::from_call(
                        input,
                        guard.clone(),
                        call_site,
                        argument.ordinal(),
                        *binding,
                        site,
                    )
                })
            }) {
                if guarded_actuals
                    .insert((fact.call().clone(), argument.ordinal()), fact)
                    .is_some()
                {
                    return Err(BorrowedFormalUseDraftErrorV1::AmbiguousUse(owned));
                }
            }
            kind = if argument.ordinal() == 1 && numeric_origins.contains_key(binding) {
                array_element::array_element_value_kind(
                    input,
                    &numeric_origins,
                    constructors,
                    receiver,
                    formal,
                    &compare_guards,
                    call,
                    site,
                    &origins, &null_guards, &integer_guards, *binding, source_uses,
                )?
            } else {
                None
            };
            if kind.is_none() {
                if argument.entry_read() != Some((*binding, Some(formal))) {
                    return Err(BorrowedFormalUseDraftErrorV1::SourceIdentity);
                }
                kind = Some(BorrowedFormalUseDraftKindV1::UnresolvedArgument {
                    call: OwnedExprSiteV1::new(input.owner(), call_site.clone()),
                    ordinal: argument.ordinal(),
                });
            }
        }
        if kind.is_none() {
            kind = new_argument::construction_child_argument_kind_v1(input, contract, source_uses, formal, *binding, site)?;
        }
        if kind.is_none() {
            kind = instance_method_receiver_kind_v1(input, &origins, site)?;
        }
        if kind.is_none() {
            kind = loop_condition_operand_kind_v1(input, site)?;
        }
        if kind.is_none() && numeric_origins.contains_key(binding) {
            kind = new_argument::new_argument_kind(input, formal, &compare_guards, site)?;
        }
        if kind.is_none() && numeric_origins.contains_key(binding) {
            kind = checked_compares.remove(site);
        }
        if kind.is_none() && numeric_origins.contains_key(binding) {
            kind = add_operand_kind(
                input,
                &numeric_origins,
                constructors,
                receiver,
                formal,
                &compare_guards,
                site,
            )?;
        }
        if kind.is_none() && numeric_origins.contains_key(binding) {
            kind = mul_source::mul_operand_kind(&mul_sources, *binding, formal, site)?;
        }
        if kind.is_none() && numeric_origins.contains_key(binding) {
            kind = integer_guards.get(&formal).and_then(|guards| {
                guards
                    .iter()
                    .find_map(|guard| guard.return_kind(input, formal, *binding, site))
            });
        }
        if kind.is_none() {
            kind = source_effects::source_effect_kind_v1(
                input, contract, source_uses, formal, *binding, site, &null_guards, &integer_guards,
            )?;
        }
        if kind.is_none() {
            kind = null_compare_operand_kind(input, site)?;
        }
        if kind.is_none() {
            kind = field_read::field_read_operand_kind(input, formal, &null_guards, site)?;
        }
        if kind.is_none() && numeric_origins.contains_key(binding) {
            kind = source_effects::dynamic_comparison_use_v1(input, site, source_uses);
        }
        let Some(kind) = kind else {
            unsupported.get_or_insert(BorrowedFormalUseDraftErrorV1::UnsupportedUse(owned));
            continue;
        };
        uses.push(BorrowedFormalUseDraftRowV1 {
            kind: source_effects::require_declared_read_use_v1(source_uses, formal, &owned, kind)?,
            site: owned,
            binding: *binding,
            formal,
        });
    }
    let draft = match unsupported {
        Some(error) => Err(error),
        None => Ok(BorrowedFormalUsesDraftV1 {
            origins,
            uses: uses.into_boxed_slice(),
        }),
    };
    Ok(BorrowedFormalSourceProductV1 {
        original,
        draft,
        guarded_actuals,
    })
}

#[cfg(test)]
#[path = "ordinary_new_borrowed_formal_use_tests.rs"]
mod tests;
