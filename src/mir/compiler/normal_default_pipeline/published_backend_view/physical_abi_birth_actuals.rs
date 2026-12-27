//! Final Birth argument lane projection from the same sealed source proofs.
use super::*;

/// Representation of the same source-admitted Integer actual at its receiver.
#[derive(Debug, Clone, Copy)]
pub(in crate::mir) enum BorrowedBirthActualTransportV1 { Tagged, Integer }
impl BorrowedBirthActualTransportV1 {
    pub(in crate::mir) fn wire_kind(self) -> serde_json::Value {
        match self { Self::Tagged => serde_json::json!("tagged"), Self::Integer => serde_json::json!(1) }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum ObjectBirthActualTransportV1 { Null, Handle, NullableHandle, MixedHandle }
impl ObjectBirthActualTransportV1 {
    pub(in crate::mir) fn wire_kind(self) -> serde_json::Value {
        match self {
            Self::Null => serde_json::json!(0),
            Self::Handle => serde_json::json!(3),
            Self::NullableHandle | Self::MixedHandle => serde_json::json!("nullable_typed_object"),
        }
    }
}

impl PublishedMirBackendView<'_> {
    /// The finalized draft admits a `new`-argument lane per exact
    /// (site, ordinal): that emitted `Handle{binding}` or `Local{binding}`
    /// actual is the same lent view. Its receiving ABI selects a pair or i64 payload. An
    /// `ObjectFieldStores` formal instead admits its nullable pair lane —
    /// `Null` as (0,0) or an owned `Handle` actual as the (3,payload)
    /// lease move. Every other actual must still prove its scalar lane
    /// here — non-admitted actual kinds fail closed.
    pub(super) fn issue_borrowed_birth_actuals(
        &self,
        entry: &CompiledEntryContractV1<'_>,
    ) -> Result<(
        BTreeMap<(OwnedExprSiteV1, u32), BorrowedBirthActualTransportV1>,
        BTreeMap<(OwnedExprSiteV1, u32), ObjectBirthActualTransportV1>,
    ), String> {
        use crate::mir::normal_callable_semantic_package::SelectedNewArgumentKindV1 as Kind;
        let mut borrowed = BTreeMap::new();
        let mut object = BTreeMap::new();
        for call in entry.birth_calls() {
            let caller = entry
                .program()
                .functions()
                .get(call.caller_function_index() as usize)
                .ok_or_else(|| fault("birth-caller-missing"))?;
            let callee = entry.program().functions().get(call.function_index() as usize)
                .ok_or_else(|| fault("birth-actual-formal-missing"))?;
            let super::super::physical_program::PublishedLifecyclePhysicalFunctionRoleV1::BirthUnit { abi } = callee.role()
                else { return Err(fault("birth-actual-formal-missing")) };
            // The retained source and the caller's draft, resolved once per call.
            let original = match entry.program().handoff().root_source() {
                Some(source) => Some((source, self.module().functions.get(caller.name())
                    .ok_or_else(|| fault("birth-caller-draft-missing"))?)),
                None => None,
            };
            if let Some((source, function)) = original {
                source.validate_birth_text_actuals_v1(abi, call.actual(), function)?;
            }
            // Callers outside the closed borrowed-entry profile cannot carry
            // admitted `new`-argument uses; asking for their projection would
            // demand entry values that were never recorded.
            let uses = match original {
                Some((source, function)) if source.has_borrowed_ordinary_entry_v1(call.actual().owner()) =>
                    source.borrowed_ordinary_new_argument_uses_v1(call.actual().owner(), function)?,
                _ => Default::default(),
            };
            for actual in call.actual().arguments() {
                if matches!(actual.payload(), crate::mir::instruction::BirthArgumentV1::Text(_)) {
                    if abi.text_formal_source_v1(actual.source().ordinal())?.is_none()
                        || entry.program().handoff().root_source().is_none() {
                        return Err(fault("actual-kind-unavailable"));
                    }
                    continue;
                }
                let value = actual.value_only_v1()?;
                // The bound formal's contract is the sole capability
                // authority: an object-field formal admits the nullable
                // pair lane — `Null` or an owned `Handle` actual whose
                // lease moves at the call edge; a scalar or unused formal
                // admits the scalar kinds only.
                let formal_contract = entry
                    .births()
                    .iter()
                    .find(|birth| birth.function_index() == call.function_index())
                    .and_then(|birth| {
                        birth.formals().iter().find(|formal| {
                            formal.source_ordinal() == Some(actual.source().ordinal())
                        })
                    })
                    .ok_or_else(|| fault("birth-actual-formal-missing"))?
                    .contract();
                // The bound formal is the same ABI formal contract.
                let object_formal = abi.takes_object_formal_v1(actual.source().ordinal())?;
                let exact_i64_formal = formal_contract.is_some_and(|contract| contract.declaration()
                    == crate::mir::normal_callable_semantic_package::BirthFormalDeclarationClassV1::ExactI64);
                let finite = match original {
                    Some((source, function)) => source.finite_entry_birth_argument_v1(
                        call.actual(), actual.source().ordinal(), function)?.is_some(),
                    None => false,
                };
                let lent = uses.iter().any(|(_, formal, site, ordinal)| {
                    *ordinal == actual.source().ordinal() && site == actual.source().new_site()
                        && matches!(actual.source().kind(), Kind::Handle { binding } | Kind::Local { binding } if binding == formal)
                });
                let admitted = finite || lent;
                if admitted && !object_formal {
                    // A completed signed entry already projects this exact
                    // read to I64. Even a generic receiving pair keeps tag 1;
                    // spelling it tagged would invent a caller kind lane. A
                    // caller that lends no I64 view sends the pair itself.
                    let transport = if finite || (abi.dynamic_i64_formal_source_v1(actual.source().ordinal())?
                        && entry.lends_integer_view_v1(call.caller_function_index(), value.0)) {
                        BorrowedBirthActualTransportV1::Integer
                    } else { BorrowedBirthActualTransportV1::Tagged };
                    if borrowed.insert((actual.source().new_site().clone(), actual.source().ordinal()), transport).is_some() {
                        return Err(fault("birth-actual-tagged-duplicate"));
                    }
                    continue;
                }
                if abi.dynamic_i64_formal_source_v1(actual.source().ordinal())? {
                    if object_formal || scalar_actual_kind(
                        actual.source().kind(), value, caller.value_types(),
                    )? != 1 {
                        return Err(fault("actual-kind-unavailable"));
                    }
                    continue;
                }
                let transport = match actual.source().kind() {
                    // A lent view is never an owned object, so it moves no lease.
                    _ if lent => None,
                    Kind::Null => Some(ObjectBirthActualTransportV1::Null),
                    Kind::Handle { .. } => Some(ObjectBirthActualTransportV1::Handle),
                    Kind::BoundValue { .. } if object_formal => {
                        let (source, function) = original.ok_or_else(|| fault("received-birth-source-missing"))?;
                        match source.received_birth_actual_result_v1(call.actual(), actual.source().ordinal(), function)? {
                            Some(crate::mir::instruction::InvokeCallResultKind::Handle) =>
                                Some(ObjectBirthActualTransportV1::Handle),
                            Some(crate::mir::instruction::InvokeCallResultKind::NullableHandle) =>
                                Some(ObjectBirthActualTransportV1::NullableHandle),
                            Some(crate::mir::instruction::InvokeCallResultKind::MixedHandle { .. }) =>
                                Some(ObjectBirthActualTransportV1::MixedHandle),
                            _ => return Err(fault("received-birth-source-unavailable")),
                        }
                    }
                    _ => None,
                };
                let object_actual = transport.is_some();
                let contextualize = |error: String, branch: &str| format!(
                    "{error} branch={branch} caller={} caller_index={} callee_index={} site={:?} ordinal={} kind={:?} value={:?} type={:?} object_formal={object_formal} object_actual={object_actual} admitted={admitted}",
                    caller.name(), call.caller_function_index(), call.function_index(),
                    actual.source().new_site(), actual.source().ordinal(),
                    actual.source().kind(), value, caller.value_types().get(&value),
                );
                // A `take` formal receives ownership of one live user box: only a Handle
                // transport (3) carries that; Null, nullable and mixed transports do not.
                if formal_contract.is_some_and(|contract| contract.declares_exact_object())
                    && !matches!(transport, Some(ObjectBirthActualTransportV1::Handle))
                {
                    return Err(contextualize(fault("take-actual-not-owned-handle"), "take-actual"));
                }
                if object_formal != object_actual {
                    return Err(contextualize(fault("actual-kind-unavailable"), "object-formal-mismatch"));
                }
                if object_formal {
                    // The wire kind is selected at transport time from the
                    // sealed source kind — `Null` (0,0) or `Handle` (3,
                    // payload). Lease ownership stays unproven here: the
                    // flow layer admits only a live owned handle for tag 3.
                    if object.insert((
                        actual.source().new_site().clone(), actual.source().ordinal(),
                    ), transport.ok_or_else(|| fault("object-transport-missing"))?).is_some() {
                        return Err(fault("birth-actual-tagged-duplicate"));
                    }
                    continue;
                }
                let kind = scalar_actual_kind(actual.source().kind(), value, caller.value_types())
                    .map_err(|error| contextualize(error, "scalar-kind"))?;
                // The original `i64` declaration admits only a proven Integer actual;
                // the unannotated lane keeps its runtime tag check.
                if exact_i64_formal && kind != 1 {
                    return Err(contextualize(fault("exact-i64-actual-mismatch"), "exact-i64"));
                }
            }
        }
        Ok((borrowed, object))
    }
}
