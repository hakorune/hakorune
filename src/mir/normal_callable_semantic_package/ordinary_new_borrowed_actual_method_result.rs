//! Original caller and method-result join; no execution or result issuer.
use super::*;
use crate::mir::builder::CanonicalSameModuleCallableKeyV1;
use crate::mir::callable_result_representation::{
    CallableResultEvidenceV1, OwnedCallableResultCallSiteV1, VerifiedCallableResultRepresentationV1,
};
use crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1;
use crate::mir::normal_callable_semantic_package::{
    original_call_source::OriginalCallSourceCallerV1,
    qualified_static_call_claim::{
        incoming_source::StaticIncomingSourceV1, QualifiedStaticCallClaimIndexV1,
    },
};
use crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1;
use std::sync::Arc;

type FieldArrayAccessConsultV1<'a> = dyn Fn(
    ResolvedFunctionLoweringInputV1<'_>, &Arc<VerifiedResolvedMethodCallSourceV1>,
) -> Result<Option<Rc<crate::mir::normal_callable_semantic_package::CheckedFieldArrayAccessSourceV1>>, String> + 'a;

type ReadValueConsultV1<'a> = dyn Fn(
    ResolvedFunctionLoweringInputV1<'_>, &CanonicalSameModuleCallableKeyV1, &SourceExprSiteV1,
) -> Option<OriginalFormalActualSeedV1> + 'a;

pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call)
struct OriginalActualSourceContextV1
<'a> {
    claims: &'a QualifiedStaticCallClaimIndexV1,
    caller: CanonicalSameModuleCallableKeyV1,
    owner: FunctionOwnerIdV1,
    point_premise: bool,
    field_array_access: Option<&'a FieldArrayAccessConsultV1<'a>>,
    read_value: Option<&'a ReadValueConsultV1<'a>>,
}
impl<'a> OriginalActualSourceContextV1<'a> {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn for_point_premise(
        &self,
    ) -> Self {
        Self {
            claims: self.claims,
            caller: self.caller.clone(),
            owner: self.owner,
            point_premise: true,
            field_array_access: self.field_array_access,
            read_value: self.read_value,
        }
    }
    /// Check the SAME original Static incoming and callee before source Return expansion.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn require_static_result_input_v1(
        source: &Rc<StaticIncomingSourceV1>,
        input: ResolvedFunctionLoweringInputV1<'_>,
        slot: u32,
        batch: &VerifiedResolvedCallableSemanticBatchV1,
        selected: &VerifiedSelectedCallableBatchMapV1,
        contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
        inventory: &BorrowedIncomingInventoryV1,
        omitted: &BTreeMap<FunctionOwnerIdV1, CanonicalSameModuleCallableKeyV1>,
    ) -> Result<(), String> {
        let selected_slot = selected.batch_slot(
            &crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(source.target().clone()),
        );
        let original_omitted = omitted.get(&source.callee_owner()) == Some(source.target())
            && omitted
                .values()
                .filter(|key| *key == source.target())
                .count()
                == 1;
        let reject = || {
            format!(
                "{}: call={:?} target={:?} callee={:?} selected={selected_slot:?}",
                freeze("source-sum/caller-contract"),
                source.call_site(),
                source.target(),
                source.callee_owner()
            )
        };
        let mut incoming = inventory
            .source_rows_v1()
            .filter(|row| &row.call == source.call_site());
        let original = incoming.next().ok_or_else(reject)?;
        if incoming.next().is_some()
            || original.callee != source.callee_owner()
            || !matches!(&original.source, BorrowedIncomingSourceV1::Static(same) if Rc::ptr_eq(same, source))
            || !source.catalog_brand().is_same(selected.catalog_brand())
            || selected_slot != Some(source.target_batch_slot()) && !original_omitted
        {
            return Err(reject());
        }
        let declaration = batch
            .declarations()
            .find(|row| row.batch_slot() == slot)
            .ok_or_else(reject)?;
        let mut rows = contracts.for_owner(input.owner());
        let contract = rows.next().ok_or_else(reject)?;
        if input.owner() != source.callee_owner()
            || slot != source.target_batch_slot()
            || rows.next().is_some()
            || contract.batch_slot != slot
            || contract.mode != CallableParameterDeclarationModeV1::StaticBoxMethod
            || match selected.identity_for_batch_slot(slot) {
                Some(identity) => !identity.same_as(declaration.identity()),
                None => !original_omitted,
            }
            || contract.parameters.as_ref() != source.parameters()
        {
            return Err(reject());
        }
        Ok(())
    }
    pub(super) fn for_legacy_actual(&self) -> Self {
        Self {
            claims: self.claims,
            caller: self.caller.clone(),
            owner: self.owner,
            point_premise: false,
            field_array_access: self.field_array_access,
            read_value: self.read_value,
        }
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn with_field_array_accesses_v1(
        mut self, consult: &'a FieldArrayAccessConsultV1<'a>,
    ) -> Self { self.field_array_access = Some(consult); self }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn with_read_values_v1(
        mut self, consult: &'a ReadValueConsultV1<'a>,
    ) -> Self { self.read_value = Some(consult); self }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::borrowed_formal_source)
    fn read_value_seed_v1(
        &self, input: ResolvedFunctionLoweringInputV1<'_>, site: &SourceExprSiteV1,
    ) -> Option<OriginalFormalActualSeedV1> {
        if input.owner() != self.owner { return None; }
        let seed = (self.read_value?)(input, &self.caller, site)?;
        // Keep the actual's reaching point so SUM and the borrower share
        // the same original read proof, including when traversing a local.
        if !self.point_premise && matches!(&seed, OriginalFormalActualSeedV1::FieldRead { source, .. }
            if source.has_source_only_birth_v1()) { return None; }
        Some(seed)
    }
    pub(super) fn is_point_premise(&self) -> bool {
        self.point_premise
    }

    pub(super) fn resolve(
        &self,
        input: ResolvedFunctionLoweringInputV1<'_>,
        method: &Arc<VerifiedResolvedMethodCallSourceV1>,
        inventory: Option<&BorrowedIncomingInventoryV1>,
    ) -> OriginalMethodResultResolutionV1 {
        if input.owner() != self.owner
            || method.owner() != input.owner()
            || !input
                .function()
                .method_call_source_v1(method.site())
                .is_some_and(|original| Arc::ptr_eq(original, method))
        {
            return OriginalMethodResultResolutionV1::Unknown;
        }
        // A canonical Static route remains Static even when its result or
        // incoming loan is unavailable. It cannot retry as a Core selector.
        if self
            .claims
            .source_target(&self.caller, method.site())
            .is_some()
        {
            return OriginalMethodResultResolutionV1::Existing {
                proof: self.proof(input, method, inventory),
                operands: None,
            };
        }
        if let Some(consult) = self.field_array_access {
            match consult(input, method) {
                Ok(Some(source)) => {
                    let Some(manifest) = source.read_manifest_v1() else { return OriginalMethodResultResolutionV1::Unknown; };
                    if source.caller() != &self.caller || source.call().site() != method.site()
                        || !source.matches_original_call_v1(input) { return OriginalMethodResultResolutionV1::Unknown; }
                    return OriginalMethodResultResolutionV1::FieldArrayAccess {
                        request: OriginalCoreOperandRequestV1 { manifest, local_map: None }, source,
                    };
                }
                Ok(None) => {},
                Err(_) => return OriginalMethodResultResolutionV1::Unknown,
            }
        }
        if let Some(row) = self
            .claims
            .call_result_source_arc_v1(&self.caller, method.site())
        {
            return match row.evidence() {
                CallableResultEvidenceV1::CoreStringMethod { contract, .. } => {
                    OriginalMethodResultResolutionV1::Existing {
                        proof: self.proof(input, method, inventory),
                        operands: OriginalCoreOperandRequestV1::checked(input, method)
                            .filter(|request| std::ptr::eq(request.manifest().row(), *contract)),
                    }
                }
                CallableResultEvidenceV1::SameModuleStatic { .. } => {
                    OriginalMethodResultResolutionV1::Existing {
                        proof: self.proof(input, method, inventory),
                        operands: None,
                    }
                }
            };
        }
        if let Some(request) = OriginalCoreOperandRequestV1::checked(input, method) {
            return OriginalMethodResultResolutionV1::ConditionalCore(request);
        }
        let Some(inventory) = inventory else {
            return OriginalMethodResultResolutionV1::Unknown;
        };
        let call_site = crate::mir::resolved_semantics::OwnedExprSiteV1::new(
            input.owner(),
            method.site().clone(),
        );
        let mut rows = inventory
            .source_rows_v1()
            .filter(|row| row.call == call_site);
        let Some(row) = rows.next() else {
            return OriginalMethodResultResolutionV1::Unknown;
        };
        if rows.next().is_some() || row.call.owner() != input.owner() {
            return OriginalMethodResultResolutionV1::Unknown;
        }
        let Some(reference) = row.source.original_instance_reference_v1() else {
            return OriginalMethodResultResolutionV1::Unknown;
        };
        if reference.callee_owner != row.callee
            || !reference.matches_original_call_v1(input, method)
        {
            return OriginalMethodResultResolutionV1::Unknown;
        }
        OriginalMethodResultResolutionV1::InstanceResult(reference)
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn checked(
        caller: OriginalCallSourceCallerV1<'_>,
        input: ResolvedFunctionLoweringInputV1<'_>,
        batch: &VerifiedResolvedCallableSemanticBatchV1,
        selected: &VerifiedSelectedCallableBatchMapV1,
        contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
        claims: Option<&'a QualifiedStaticCallClaimIndexV1>,
        main: Option<AppMainSourceRefV1<'_>>,
        omitted: &BTreeMap<FunctionOwnerIdV1, CanonicalSameModuleCallableKeyV1>,
    ) -> Result<Option<Self>, String> {
        let Some(claims) = claims else {
            return Ok(None);
        };
        if !claims.catalog_brand().is_same(selected.catalog_brand()) {
            return Err(freeze("source-sum/caller-catalog"));
        }
        let key = match caller {
            OriginalCallSourceCallerV1::Declaration { batch_slot } => {
                let mut declarations = batch
                    .declarations()
                    .filter(|row| row.batch_slot() == batch_slot);
                declarations
                    .next()
                    .filter(|row| row.owner() == input.owner())
                    .ok_or_else(|| freeze("source-sum/caller-owner"))?;
                if declarations.next().is_some() {
                    return Err(freeze("source-sum/caller-owner"));
                }
                let mut rows = contracts.for_owner(input.owner());
                let row = rows
                    .next()
                    .ok_or_else(|| freeze("source-sum/caller-contract"))?;
                if rows.next().is_some()
                    || row.batch_slot != batch_slot
                    || row.parameters.iter().enumerate().any(|(ordinal, formal)| {
                        formal.ordinal as usize != ordinal
                            || formal.binding.owner() != input.owner()
                            || input.function().declaration_binding(
                                &crate::mir::resolved_semantics::SourceBindingSiteV1::Parameter {
                                    index: formal.ordinal,
                                },
                            ) != Some(formal.binding)
                    })
                {
                    return Err(freeze("source-sum/caller-contract"));
                }
                match selected.key_for_batch_slot(batch_slot) {
                    Some(crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(key)) => {
                        Some(key.clone())
                    }
                    Some(_) => None,
                    None => {
                        if let Some(key) = omitted.get(&input.owner()) {
                            Some(key.clone())
                        } else {
                            main.and_then(|main| {
                                main.checked_caller_key(batch, contracts, input.owner(), batch_slot)
                                    .ok()
                            })
                            .cloned()
                        }
                    }
                }
                .filter(|key| {
                    key.arity() as usize == row.parameters.len() && match row.mode {
                        CallableParameterDeclarationModeV1::StaticBoxMethod => {
                            key.namespace()
                                == hakorune_mir_defs::SameModuleCallableNamespaceV1::StaticBoxMethod
                        }
                        CallableParameterDeclarationModeV1::InstanceBoxMethod => key.namespace()
                            == hakorune_mir_defs::SameModuleCallableNamespaceV1::InstanceBoxMethod,
                    }
                })
            }
            OriginalCallSourceCallerV1::Constructor { row, input: root } => {
                if root.owner() != input.owner()
                    || !std::ptr::eq(root.function(), input.function())
                    || !std::ptr::eq(row.forest(), input.forest())
                    || row.forest().roots() != [input.owner()]
                {
                    return Err(freeze("source-sum/constructor-caller"));
                }
                row.published_birth_key().cloned()
            }
        };
        Ok(key.map(|caller| Self {
            claims,
            caller,
            owner: input.owner(),
            point_premise: false,
            field_array_access: None,
            read_value: None,
        }))
    }

    pub(super) fn proof(
        &self,
        input: ResolvedFunctionLoweringInputV1<'_>,
        method: &Arc<VerifiedResolvedMethodCallSourceV1>,
        inventory: Option<&BorrowedIncomingInventoryV1>,
    ) -> Option<OriginalMethodResultProofV1> {
        if input.owner() != self.owner
            || method.owner() != input.owner()
            || !Arc::ptr_eq(
                method,
                input.function().method_call_source_v1(method.site())?,
            )
        {
            return None;
        }
        let callrow = self
            .claims
            .call_result_source_arc_v1(&self.caller, method.site());
        if let Some(target) = self.claims.source_target(&self.caller, method.site()) {
            if callrow.is_some_and(|row| !matches!(row.evidence(),
                CallableResultEvidenceV1::SameModuleStatic { source_target, .. }
                    if source_target == target))
            {
                return proof_declined(method, "call-result evidence names a different static target");
            }
            if let Some(inventory) = inventory {
                let mut rows = inventory
                    .source_rows_v1()
                    .filter(|row| row.call.owner() == input.owner() && row.call.site() == method.site());
                if let Some(incoming) = rows.next() {
                    if rows.next().is_some() {
                        return proof_declined(method, "more than one incoming row for the call site");
                    }
                    let BorrowedIncomingSourceV1::Static(source) = &incoming.source else {
                        return proof_declined(method, "incoming row is not a Static source");
                    };
                    if source.caller() != &self.caller {
                        return proof_declined(method, "static incoming row has a different caller");
                    }
                    if source.target() != target.target() {
                        return proof_declined(method, "static incoming row has a different target");
                    }
                    if !Arc::ptr_eq(source.method_source(), method) {
                        return proof_declined(method, "static incoming row has a different method source");
                    }
                    match (source.call_result_evidence(), callrow) {
                        (Some(evidence), Some(result)) if !std::ptr::eq(evidence, result.as_ref()) => {
                            return proof_declined(method, "incoming row and call-result row carry different evidence");
                        }
                        (Some(_), None) | (None, Some(_)) => {
                            return proof_declined(method, "only one of the incoming row and the call-result row has result evidence");
                        }
                        _ => {}
                    }
                    return Some(OriginalMethodResultProofV1::Static(Rc::clone(source)));
                }
            }
            if callrow.is_none() {
                return proof_declined(method, if inventory.is_some() { "no incoming row and no call-result row" } else { "no inventory and no call-result row" });
            }
            return callrow.map(|row| OriginalMethodResultProofV1::CallResult(Arc::clone(row)));
        }
        let row = callrow?;
        match row.evidence() {
            CallableResultEvidenceV1::CoreStringMethod { .. } => {
                Some(OriginalMethodResultProofV1::Core(Arc::clone(row)))
            }
            CallableResultEvidenceV1::SameModuleStatic { .. } => {
                Some(OriginalMethodResultProofV1::CallResult(Arc::clone(row)))
            }
        }
    }
}

/// Default-off (builder debug flag): which check withheld a Static method-result proof.
#[inline(never)]
fn proof_declined(method: &VerifiedResolvedMethodCallSourceV1, why: &str) -> Option<OriginalMethodResultProofV1> {
    if crate::config::env::builder_debug_enabled() {
        eprintln!("[method-result] no proof owner={:?} site={:?} selector={}: {why}", method.owner(), method.site(), method.selector());
    }
    None
}

pub(super) enum OriginalMethodResultResolutionV1 {
    Existing {
        proof: Option<OriginalMethodResultProofV1>,
        operands: Option<OriginalCoreOperandRequestV1>,
    },
    ConditionalCore(OriginalCoreOperandRequestV1),
    FieldArrayAccess {
        request: OriginalCoreOperandRequestV1,
        source: Rc<crate::mir::normal_callable_semantic_package::CheckedFieldArrayAccessSourceV1>,
    },
    /// Exact original lexical call; its scalar class is joined later from
    /// the borrowed-result cohort, never inferred from this source edge.
    InstanceResult(crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::CallTargetReferenceV1),
    Unknown,
}

/// A generated manifest request, not a receiver proof or issued target.
#[derive(Debug, Clone, Copy)]
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call)
struct OriginalCoreOperandRequestV1
{
    manifest: crate::mir::core_method_result_kind::CoreMethodManifestRowRefV2,
    /// The Map local a checked `get` reads: its sole initializer is a sealed
    /// Map construction. Source identity only; the live Home is checked later.
    local_map: Option<crate::mir::resolved_semantics::BindingRefV1>,
}
impl OriginalCoreOperandRequestV1 {
    fn checked(
        input: ResolvedFunctionLoweringInputV1<'_>,
        method: &Arc<VerifiedResolvedMethodCallSourceV1>,
    ) -> Option<Self> {
        Self::checked_with_local_map_v1(input, method, None)
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call)
    fn checked_with_local_map_v1(
        input: ResolvedFunctionLoweringInputV1<'_>,
        method: &Arc<VerifiedResolvedMethodCallSourceV1>,
        live_map: Option<BindingRefV1>,
    ) -> Option<Self> {
        use crate::mir::resolved_semantics::{
            ResolvedLexicalRefV1, ResolvedMethodCallReceiverSourceV1 as Receiver,
        };
        match method.receiver() {
            Receiver::Lexical(ResolvedLexicalRefV1::Local(binding))
                if binding.owner() == input.owner()
                    && input.function().variable_ref(method.receiver_site())
                        == Some(ResolvedLexicalRefV1::Local(binding)) => {}
            Receiver::Other => {}
            _ => return None,
        }
        if method.arguments().len() != method.arity() as usize
            || method
                .arguments()
                .iter()
                .enumerate()
                .any(|(ordinal, arg)| ordinal != arg.ordinal() as usize)
            || method.result_site() != method.site()
        {
            return None;
        }
        use crate::mir::core_method_op::CoreMethodOp;
        use crate::mir::core_method_result_kind::{
            issue_core_method_manifest_row_ref_v2, lookup_core_method_result_row_v2,
        };
        let map_field = matches!(
            input
                .body_shape()
                .and_then(|shape| shape.expression_shape(method.receiver_site())),
            Some(crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess { .. })
        );
        let receiver_core = input.function().method_call_source_v1(method.receiver_site())
            .filter(|inner| inner.owner() == method.owner() && inner.result_site() == method.receiver_site())
            .and_then(|inner| lookup_core_method_result_row_v2("MapBox", inner.selector(), inner.arity()))
            .is_some_and(|row| row.op == CoreMethodOp::MapKeys);
        let local_map = match method.receiver() {
            Receiver::Lexical(ResolvedLexicalRefV1::Local(binding))
                if lookup_core_method_result_row_v2("MapBox", method.selector(), method.arity())
                    .is_some_and(|row| row.op == CoreMethodOp::MapGet)
                    && (live_map == Some(binding) || input
                        .function()
                        .expression_source()
                        .sole_initializer(binding)
                        .and_then(|relation| relation.initializer_site())
                        .zip(input.body_shape())
                        .is_some_and(|(site, shape)| {
                            matches!(
                                shape.expression_shape(site),
                                Some(crate::mir::resolved_semantics::BodyExpressionShapeV1::MapLiteral { .. })
                            )
                        })) =>
            {
                Some(binding)
            }
            _ => None,
        };
        let row = lookup_core_method_result_row_v2(
            if local_map.is_some() { "MapBox" }
            else if receiver_core { "ArrayBox" }
            else if map_field && matches!(method.selector(), "has" | "keys") {
                "MapBox"
            } else {
                "StringBox"
            },
            method.selector(),
            method.arity(),
        )?;
        if !matches!(
            (row.op, method.arity()),
            (CoreMethodOp::StringLen, 0)
                | (CoreMethodOp::StringSubstring | CoreMethodOp::StringIndexOf | CoreMethodOp::StringLastIndexOf, 1 | 2)
                | (CoreMethodOp::StringContains, 1)
                | (CoreMethodOp::MapHas, 1)
                | (CoreMethodOp::MapKeys, 0)
                | (CoreMethodOp::ArrayLen, 0)
                | (CoreMethodOp::MapGet, 1)
        ) {
            return None;
        }
        let manifest = issue_core_method_manifest_row_ref_v2(row.op, method.arity())?;
        std::ptr::eq(manifest.row(), row).then_some(Self { manifest, local_map })
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call)
    fn named_array_read_v1(method: &VerifiedResolvedMethodCallSourceV1) -> Option<Self> {
        use crate::mir::core_method_op::CoreMethodOp as Op;
        use crate::mir::core_method_result_kind::{
            issue_core_method_manifest_row_ref_v2, lookup_core_method_result_row_v2,
        };
        let row = lookup_core_method_result_row_v2("ArrayBox", method.selector(), method.arity())?;
        if !matches!((row.op, method.arguments()), (Op::ArrayLen, []) | (Op::ArrayGet, [_])) {
            return None;
        }
        let manifest = issue_core_method_manifest_row_ref_v2(row.op, method.arity())?;
        std::ptr::eq(manifest.row(), row).then_some(Self { manifest, local_map: None })
    }

    pub(in crate::mir::normal_callable_semantic_package) fn local_map(
        self,
    ) -> Option<crate::mir::resolved_semantics::BindingRefV1> {
        self.local_map
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn manifest(
        self,
    ) -> crate::mir::core_method_result_kind::CoreMethodManifestRowRefV2 {
        self.manifest
    }
    pub(in crate::mir::normal_callable_semantic_package) fn i64_ordinals(self) -> &'static [u32] {
        use crate::mir::core_method_op::CoreMethodOp as Op;
        match (self.manifest.row().op, self.manifest.arity()) {
            (Op::StringSubstring, 2) => &[0, 1],
            (Op::StringSubstring | Op::ArrayGet, _) => &[0],
            (Op::StringIndexOf | Op::StringLastIndexOf, 2) => &[1],
            _ => &[],
        }
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::borrowed_formal_source) fn text_ordinals(self) -> &'static [u32] {
        match self.manifest.row().op {
            crate::mir::core_method_op::CoreMethodOp::StringIndexOf
            | crate::mir::core_method_op::CoreMethodOp::StringLastIndexOf
            | crate::mir::core_method_op::CoreMethodOp::StringContains
            | crate::mir::core_method_op::CoreMethodOp::MapHas
            | crate::mir::core_method_op::CoreMethodOp::MapGet => &[0],
            _ => &[],
        }
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::borrowed_formal_source) fn receiver_is_text(self) -> bool {
        !matches!(self.manifest.row().op, crate::mir::core_method_op::CoreMethodOp::MapHas
            | crate::mir::core_method_op::CoreMethodOp::MapGet
            | crate::mir::core_method_op::CoreMethodOp::MapKeys | crate::mir::core_method_op::CoreMethodOp::ArrayLen | crate::mir::core_method_op::CoreMethodOp::ArrayGet)
    }
    fn representation(self) -> Option<VerifiedCallableResultRepresentationV1> {
        Some(match self.manifest.row().op {
            // Structural owned result stays on the Core receipt; it is not
            // projected as a nominal object or an unknown Dynamic payload.
            crate::mir::core_method_op::CoreMethodOp::MapKeys
            | crate::mir::core_method_op::CoreMethodOp::ArrayGet => return None,
            crate::mir::core_method_op::CoreMethodOp::StringSubstring => {
                VerifiedCallableResultRepresentationV1::ExactString
            }
            crate::mir::core_method_op::CoreMethodOp::MapHas
            | crate::mir::core_method_op::CoreMethodOp::StringContains => {
                VerifiedCallableResultRepresentationV1::ExactBool
            }
            _ => VerifiedCallableResultRepresentationV1::ExactI64,
        })
    }
}

#[derive(Debug, Clone)]
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call)
enum OriginalMethodResultProofV1 {
    Static(Rc<StaticIncomingSourceV1>),
    CallResult(Arc<OwnedCallableResultCallSiteV1>),
    Core(Arc<OwnedCallableResultCallSiteV1>),
}
impl OriginalMethodResultProofV1 {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn representation(
        &self,
    ) -> Option<VerifiedCallableResultRepresentationV1> {
        match self {
            Self::Static(source) => source.source_result().representation(),
            Self::CallResult(row) => Some(row.result_representation()),
            Self::Core(row) => Some(row.result_representation()),
        }
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) fn callee_i64_ordinals(
        &self,
    ) -> &[u32] {
        match self {
            Self::Static(source) => source
                .source_result()
                .required_i64_arguments()
                .unwrap_or(&[]),
            Self::CallResult(row) => match row.evidence() {
                CallableResultEvidenceV1::SameModuleStatic {
                    callee_required_i64_arguments,
                    ..
                } => callee_required_i64_arguments,
                CallableResultEvidenceV1::CoreStringMethod { .. } => &[],
            },
            Self::Core(_) => &[],
        }
    }
}

#[derive(Debug)]
#[cfg_attr(test, derive(Clone))]
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call)
struct OriginalMethodResultSeedV1
{
    pub(super) method: Arc<VerifiedResolvedMethodCallSourceV1>,
    pub(super) proof: Option<OriginalMethodResultProofV1>,
    pub(super) core_operand_request: Option<OriginalCoreOperandRequestV1>,
    pub(super) instance_result: Option<crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::CallTargetReferenceV1>,
    pub(super) required_i64: Box<[OriginalFormalActualSeedV1]>,
    pub(super) required_text: Box<[OriginalFormalActualSeedV1]>,
    pub(super) receiver_core: Option<(Arc<VerifiedResolvedMethodCallSourceV1>, Box<OriginalFormalActualSeedV1>)>,
    pub(super) field_array_access: Option<Rc<crate::mir::normal_callable_semantic_package::CheckedFieldArrayAccessSourceV1>>,
}

impl OriginalMethodResultSeedV1 {
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::borrowed_formal_source) fn field_array_access_v1(&self)
        -> Option<&Rc<crate::mir::normal_callable_semantic_package::CheckedFieldArrayAccessSourceV1>> { self.field_array_access.as_ref() }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::borrowed_formal_source) fn receiver_core(
        &self,
    ) -> Option<(&Arc<VerifiedResolvedMethodCallSourceV1>, &OriginalFormalActualSeedV1)> {
        self.receiver_core.as_ref().map(|(source, seed)| (source, seed.as_ref()))
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::borrowed_formal_source) fn method(
        &self,
    ) -> &Arc<VerifiedResolvedMethodCallSourceV1> {
        &self.method
    }
    /// Original Static edge, independently of legacy result representation.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::borrowed_formal_source) fn static_source_v1(
        &self,
    ) -> Option<&Rc<StaticIncomingSourceV1>> {
        match &self.proof {
            Some(OriginalMethodResultProofV1::Static(source)) => Some(source),
            _ => None,
        }
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::borrowed_formal_source) fn normal_representation(
        &self,
    ) -> Option<VerifiedCallableResultRepresentationV1> {
        match (&self.proof, self.core_operand_request) {
            (Some(proof), _) => proof.representation(),
            (None, Some(request)) => request.representation(),
            _ => None,
        }
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::borrowed_formal_source) fn instance_result_v1(
        &self,
    ) -> Option<&crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::CallTargetReferenceV1> {
        self.instance_result.as_ref()
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::borrowed_formal_source) fn required_i64(
        &self,
    ) -> &[OriginalFormalActualSeedV1] {
        &self.required_i64
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::borrowed_formal_source) fn required_text(
        &self,
    ) -> &[OriginalFormalActualSeedV1] {
        &self.required_text
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::borrowed_formal_source) fn core_operand_request(
        &self,
    ) -> Option<OriginalCoreOperandRequestV1> {
        self.core_operand_request
    }
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::borrowed_formal_source) fn conditional_result(
        &self,
    ) -> bool {
        self.proof.is_none() && self.core_operand_request.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_method_result_context_rejects_foreign_owner_at_equal_site() {
        let package = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog(
            "static box A { extract(v) { local text = \"\" + v local n = text.substring(0,1) return 0 } } static box B { extract(v) { local text = \"\" + v local n = text.substring(0,1) return 0 } }",
        ).unwrap();
        let key = crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(
            CanonicalSameModuleCallableKeyV1::static_box_method("A", "extract", 1),
        );
        let a = package.selected.batch_slot(&key).unwrap();
        let key = crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(
            CanonicalSameModuleCallableKeyV1::static_box_method("B", "extract", 1),
        );
        let b = package.selected.batch_slot(&key).unwrap();
        package
            .batch()
            .with_lowering_input(a, |input| {
                let context = OriginalActualSourceContextV1::checked(
                    OriginalCallSourceCallerV1::Declaration { batch_slot: a },
                    input,
                    package.batch(),
                    &package.selected,
                    &package.parameter_contracts,
                    Some(&package.source_static_claims_for_test),
                    None,
                    &BTreeMap::new(),
                )
                .unwrap()
                .unwrap();
                let (site, _) = input.function().method_calls().next().unwrap();
                let original = input.function().method_call_source_v1(site).unwrap();
                assert!(
                    context.proof(input, original, None).is_some(),
                    "same original Core fact"
                );
                package
                    .batch()
                    .with_lowering_input(b, |foreign| {
                        let (site, _) = foreign.function().method_calls().next().unwrap();
                        assert_eq!(original.site(), site);
                        let substituted = foreign.function().method_call_source_v1(site).unwrap();
                        assert!(!Arc::ptr_eq(original, substituted));
                        assert!(
                            context.proof(foreign, substituted, None).is_none(),
                            "equal syntax cannot borrow another caller's Core fact"
                        );
                    })
                    .unwrap();
            })
            .unwrap();

        // Unannotated Static results compose their complete original Return
        // graph, even while the separate catalog result authority is unavailable.
        let package = crate::mir::normal_callable_semantic_package::brand_catalog_tests::issue_with_brand_catalog_selection(
            r#"static box Reader { take(text) { if text == "" { return "" } return text.substring(0,1) } }
                static box Sink { check(value) { local n = value.length() return n } }
                static box Main { main() { local value = Reader.take("xy") local n = Sink.check(value) return n } }"#,
            crate::mir::normal_callable_semantic_package::PackagePhysicalSelectionV1::ClosedAppExecutable).unwrap();
        let prepared = package
            .ordinary_new_claim_ledger
            .borrowed_formal_source
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap();
        let key = crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(
            CanonicalSameModuleCallableKeyV1::static_box_method("Sink", "check", 1),
        );
        let slot = package.selected.batch_slot(&key).unwrap();
        let formal = package
            .parameter_contracts.for_batch_slot(slot).next()
            .unwrap()
            .parameters[0]
            .binding;
        assert!(prepared
            .source_value_sum_v1(formal)
            .is_some_and(|sum| sum.text_only()));
        assert!(prepared.source_incoming.source_rows_v1().any(|row| matches!(&row.source,
            BorrowedIncomingSourceV1::Static(source) if source.target() == &CanonicalSameModuleCallableKeyV1::static_box_method("Reader", "take", 1)
                && source.source_result().representation().is_none())));
    }
}
