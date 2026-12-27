//! Borrowed module and finalized handoff after canonical callable publication.
//!
//! This module deliberately does not resolve names, inspect source, or repair
//! legacy call operands.  It validates the relation already published by
//! `MirModule` and exposes references for a backend consumer. Physical row
//! vectors remain local to this view; finalized semantic products and selected
//! lifecycle profile stay owned by the normal finalization invocation.

use hakorune_mir_defs::{
    CanonicalBuiltinGlobalV1, CanonicalGlobalTargetV1, CanonicalSameModuleCallableKeyV1,
};

use crate::mir::verification::local_slot_writes::VerifiedLocalSlotWrites;
use crate::mir::ssot::callable_key::{
    expected_physical_arity, free_function_key, static_method_key,
};
use crate::mir::{ArrayElementWriteKind, Callee, MirFunction, MirInstruction, MirModule, ValueId};

mod row_refs;
pub(crate) use row_refs::{
    PublishedArrayElementReadRef, PublishedArrayElementWriteRef,
    PublishedBuiltinPrintCallRef, PublishedFreeFunctionCallRef,
    PublishedStaticMethodCallRef,
};

mod c_transport;
mod c_transport_v2;
mod compiled_entry_contract;
mod lifecycle;
mod map_body_index;
mod map_named_allocations;
mod map_original_demand;
mod map_projection;
mod map_value_domains;
mod physical_abi;
mod physical_program;
pub(super) use physical_program::ordinary_call_site_v1;
mod physical_program_json;

pub(super) use lifecycle::is_lifecycle_instruction;
pub(crate) use lifecycle::PublishedObjectStorageProfileV1;

#[cfg(test)]
pub(crate) use c_transport::PublishedCallKindV1;
#[cfg(test)]
pub(crate) use c_transport::PublishedStaticMethodCFrameV1;
pub(crate) use compiled_entry_contract::{
    CompiledEntryContractV1, CompiledEntryFormalKindV1, CompiledEntryRootResultV1,
};
pub(crate) use physical_abi::{
    PublishedLifecyclePhysicalAbiInputV1, PublishedLifecycleRuntimeRequirementsV1, take_parameter_objects_v1,
};
pub(crate) use physical_program::ordinary_call_receiver;
pub(crate) use physical_program::ordinary_callable_key;
pub(crate) use physical_program::PublishedLifecyclePhysicalFunctionRoleV1;
pub(crate) use physical_program_json::{
    emit_lifecycle_physical_abi_json, issue_portable_string_input, PortableStringPhysicalInput,
};

/// The one EXE consumer selected for a view. The compiler's final stage and
/// the host read this answer; neither reads the lifecycle markers again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PublishedConsumerV1 {
    /// The explicit compatibility caller consumes the module.
    Compatibility,
    /// Lifecycle rows wait for the final stage's lifecycle admission.
    AwaitingLifecycleAdmission,
    /// A canonical call family has no selected consumer.
    NoConsumer,
    /// The lifecycle-v4 physical program.
    LifecycleV4,
    /// The static-v2 body.
    StaticV2,
}

/// The only route decisions a backend may observe for the selected published
/// call family (static method, builtin print, or free function).  An instance
/// call is explicit but has no selected-C consumer yet, so it is a terminal
/// physical admission state rather than an implicit compatibility fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PublishedStaticMethodRouteV1 {
    /// A source-certified root or selected typed call has a canonical consumer.
    /// Other call families retain their explicit compatibility corridors.
    CanonicalTyped,
    /// No selected typed call exists; an explicit compatibility caller may
    /// consume the module without pretending it is canonical.
    ExplicitCompatibility,
    /// A canonical call family has no lossless selected-C consumer. The whole
    /// module must stop before JSON/C/object work; it must not be silently
    /// reclassified as explicit compatibility.
    UnsupportedBeforeObject,
}

/// Publication/view failures are physical admission failures.  They never
/// trigger a second resolver or a compatibility retry for a selected module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PublishedMirBackendViewErrorV1 {
    RetainedRootMissing,
    IntrinsicArrayShapeMismatch {
        function: String,
    },
    DefinitionMissing {
        key: CanonicalSameModuleCallableKeyV1,
    },
    DefinitionSymbolMismatch {
        key: CanonicalSameModuleCallableKeyV1,
        symbol: String,
    },
    DefinitionArityMismatch {
        key: CanonicalSameModuleCallableKeyV1,
        expected: usize,
        actual: usize,
    },
    StaticCallDefinitionMissing {
        function: String,
        key: CanonicalSameModuleCallableKeyV1,
    },
    StaticCallArityMismatch {
        function: String,
        key: CanonicalSameModuleCallableKeyV1,
        expected: usize,
        actual: usize,
    },
    FreeFunctionCallDefinitionMissing {
        function: String,
        key: CanonicalSameModuleCallableKeyV1,
    },
    FreeFunctionCallArityMismatch {
        function: String,
        key: CanonicalSameModuleCallableKeyV1,
        expected: usize,
        actual: usize,
    },
    BuiltinPrintHasDestination {
        function: String,
        dst: ValueId,
    },
    BuiltinPrintArityMismatch {
        function: String,
        expected: usize,
        actual: usize,
    },
    ArrayElementWriteShapeMismatch {
        function: String,
        kind: ArrayElementWriteKind,
    },
}

impl std::fmt::Display for PublishedMirBackendViewErrorV1 {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "[freeze:contract][published-mir-backend-view] {self:?}"
        )
    }
}

impl std::error::Error for PublishedMirBackendViewErrorV1 {}

/// Read-only projection of an already atomically-published module.
///
/// No AST, resolver, registry, JSON, fallback state, or independently-owned
/// semantic table is stored here. A selected call has one typed route; calls
/// from other families remain explicit compatibility data until their cohort
/// is selected. They never alter the selected call's target relation.
#[derive(Debug, Clone)]
pub(crate) struct PublishedMirBackendView<'module> {
    module: &'module MirModule,
    retained_root: Option<&'module MirFunction>,
    local_slot_writes: Option<VerifiedLocalSlotWrites<'module>>,
    retained_handoff: Option<&'module crate::mir::finalized_root_handoff::FinalizedRootHandoffV1>,
    /// The handoff under which the strict final Verify of this exact module
    /// already succeeded; counted publication reads that proof.
    final_verified_handoff: Option<&'module crate::mir::finalized_root_handoff::FinalizedRootHandoffV1>,
    /// Whether the ownership checks reached every exit of this module.
    ownership_coverage: Option<crate::mir::verification::ownership_coverage::OwnershipCoverageV1>,
    /// The module has a selected-family row (static method, free function,
    /// builtin print, Array or intrinsic Map row). Observation only.
    has_selected_rows: bool,
    /// The finalized root handoff validated a plain scalar-read root.
    plain_scalar_read_root: bool,
    /// The typed local-write fit of the strict-verified final module.
    local_slot_fit: Option<crate::mir::local_slot_backend_capability::LocalSlotFitV1>,
    static_method_calls: Vec<PublishedStaticMethodCallRef<'module>>,
    free_function_calls: Vec<PublishedFreeFunctionCallRef<'module>>,
    builtin_print_calls: Vec<PublishedBuiltinPrintCallRef<'module>>,
    array_element_writes: Vec<PublishedArrayElementWriteRef<'module>>,
    array_element_reads: Vec<PublishedArrayElementReadRef<'module>>,
    intrinsic_arrays: Vec<row_refs::PublishedIntrinsicArrayRef<'module>>,
    has_lifecycle_instructions: bool,
    pub(super) has_non_lifecycle_unsupported: bool,
    pub(super) lifecycle_storage_profile: Option<&'module PublishedObjectStorageProfileV1>,
    program_dispatch: Option<std::rc::Rc<physical_program::dispatch::ProgramDispatchV1>>,
    /// The whole-program Fit the artifact lane computed for this view. The V4
    /// consumer takes its `Ready` input, or shows its refusal, instead of
    /// issuing the physical program again.
    whole_program_fit: Option<super::whole_program_fit::FitV1<'module>>,
    /// The consumer the artifact lane selected once from the Fit and the
    /// caller's condition, when it differs from the observed rows.
    selected_consumer: Option<PublishedConsumerV1>,
}

impl<'module> PublishedMirBackendView<'module> {
    pub(super) fn bind_whole_program_fit_v1(mut self, fit: super::whole_program_fit::FitV1<'module>) -> Self {
        self.whole_program_fit = Some(fit);
        self
    }

    /// The physical input the lane's Fit issued for this view, or the refusal
    /// the V4 owner shows first; `None` when no Fit was computed.
    pub(crate) fn fit_input_v1(
        &self,
    ) -> Option<Result<physical_abi::PublishedLifecyclePhysicalAbiInputV1<'module>, String>> {
        self.whole_program_fit.as_ref().map(|fit| match fit {
            super::whole_program_fit::FitV1::Ready(input) => Ok(input.clone()),
            refused => Err(refused.shown_refusal_v1().unwrap_or_default().to_owned()),
        })
    }

    pub(super) fn bind_selected_consumer_v1(mut self, consumer: PublishedConsumerV1) -> Self {
        self.selected_consumer = Some(consumer);
        self
    }

    pub(crate) fn try_new(
        module: &'module MirModule,
    ) -> Result<Self, PublishedMirBackendViewErrorV1> {
        validate_definition_table(module)?;

        let mut static_method_calls = Vec::new();
        let mut free_function_calls = Vec::new();
        let mut builtin_print_calls = Vec::new();
        let mut array_element_writes = Vec::new();
        let mut array_element_reads = Vec::new();
        let mut intrinsic_arrays = Vec::new();
        let mut has_lifecycle_instructions = false;
        let mut has_non_lifecycle_unsupported = false;
        let mut has_intrinsic_maps = false;
        for (function_name, function) in &module.functions {
            let block_ids = function.block_ids();
            for block_id in block_ids {
                let block = function
                    .blocks
                    .get(&block_id)
                    .expect("sorted MIR block id must remain present");
                for (instruction_index, instruction) in block.all_instructions().enumerate() {
                    if matches!(instruction, MirInstruction::Return { .. }) {
                        continue;
                    }
                    if let MirInstruction::NewBox {
                        dst,
                        target: crate::mir::ConstructionTarget::IntrinsicArray,
                        args,
                    } = instruction
                    {
                        if !args.is_empty()
                            || *dst == ValueId::INVALID
                            || function_name.contains('\0')
                        {
                            return Err(
                                PublishedMirBackendViewErrorV1::IntrinsicArrayShapeMismatch {
                                    function: function_name.clone(),
                                },
                            );
                        }
                        intrinsic_arrays.push(row_refs::PublishedIntrinsicArrayRef {
                            function_name,
                            block_id: block_id.as_u32(),
                            instruction_index: u32::try_from(instruction_index).map_err(|_| {
                                PublishedMirBackendViewErrorV1::IntrinsicArrayShapeMismatch {
                                    function: function_name.clone(),
                                }
                            })?,
                            dst: *dst,
                        });
                        continue;
                    }
                    // V2 frame and C validate the exact Map physical input.
                    if matches!(
                        instruction,
                        MirInstruction::MapLiteralEntryWrite { .. }
                            | MirInstruction::NewBox {
                                target: crate::mir::ConstructionTarget::IntrinsicMap,
                                ..
                            }
                    ) {
                        has_intrinsic_maps = true;
                        continue;
                    }
                    if is_lifecycle_instruction(instruction) {
                        has_lifecycle_instructions = true;
                        continue;
                    }
                    if let MirInstruction::ArrayElementWrite {
                        site_id,
                        dst,
                        kind,
                        receiver,
                        index,
                        value,
                        ..
                    } = instruction
                    {
                        kind.validate_shape(*index).map_err(
                            |_| PublishedMirBackendViewErrorV1::ArrayElementWriteShapeMismatch {
                                function: function_name.clone(),
                                kind: *kind,
                            },
                        )?;
                        array_element_writes.push(PublishedArrayElementWriteRef {
                            function_name: function_name.as_str(),
                            block_id: block_id.as_u32(),
                            instruction_index: instruction_index as u32,
                            site_id: site_id.0,
                            kind: *kind,
                            dst: *dst,
                            receiver: *receiver,
                            index: *index,
                            value: *value,
                        });
                        continue;
                    }
                    if let MirInstruction::ArrayRead {
                        site_id,
                        dst,
                        receiver,
                        operation: crate::mir::instruction::ArrayReadOperationV1::Element { index },
                    } = instruction
                    {
                        array_element_reads.push(PublishedArrayElementReadRef {
                            function_name: function_name.as_str(),
                            block_id: block_id.as_u32(),
                            instruction_index: instruction_index as u32,
                            site_id: site_id.0,
                            dst: *dst,
                            receiver: *receiver,
                            index: *index,
                        });
                        continue;
                    }

                    let MirInstruction::Call(call) = instruction else { continue; };
                    let args = call.args.as_slice();
                    match &call.callee {
                        Callee::Global(target) => {
                            if let Some(key) = static_method_key(target) {
                                let (published_key, definition) =
                                    validate_static_call(module, function_name, key, args)?;
                                // A cataloged call whose result is not the
                                // checked Integer domain has no selected-C
                                // consumer. It is not a corridor row — the
                                // row vocabulary keeps the Integer invariant —
                                // and it marks the module unsupported before
                                // object work rather than an error or a
                                // compatibility fallback.
                                if definition.signature.return_type
                                    == crate::mir::MirType::Integer
                                {
                                    static_method_calls.push(PublishedStaticMethodCallRef {
                                        function_name: function_name.as_str(),
                                        block_id: block_id.as_u32(),
                                        instruction_index: instruction_index as u32,
                                        key: published_key,
                                        args,
                                    });
                                } else {
                                    has_non_lifecycle_unsupported = true;
                                }
                            } else if let Some(key) = free_function_key(target) {
                                let (published_key, definition) = validate_free_function_call(
                                    module,
                                    function_name,
                                    key,
                                    args,
                                )?;
                                if definition.signature.return_type
                                    == crate::mir::MirType::Integer
                                {
                                    free_function_calls.push(PublishedFreeFunctionCallRef {
                                        function_name: function_name.as_str(),
                                        block_id: block_id.as_u32(),
                                        instruction_index: instruction_index as u32,
                                        key: published_key,
                                        args,
                                    });
                                } else {
                                    has_non_lifecycle_unsupported = true;
                                }
                            } else if is_builtin_print_target(target) {
                                validate_builtin_print_call(function_name, call.dst, args)?;
                                builtin_print_calls.push(PublishedBuiltinPrintCallRef {
                                    function_name: function_name.as_str(),
                                    block_id: block_id.as_u32(),
                                    instruction_index: instruction_index as u32,
                                    args,
                                });
                            }
                        }
                        Callee::SameModuleInstance { .. }
                        | Callee::BirthConstructor { .. }
                        | Callee::Value(_) => has_non_lifecycle_unsupported = true,
                        _ => {}
                    }
                }
            }
        }

        // Intrinsic Map rows are consumed by the same final lifecycle program
        // and C V4 walker as Invoke/Field rows.  Keep them on that route even
        // when a source shape contains no other lifecycle instruction; sending
        // the module through generic V2 would re-enter the broad backend gate
        // before the selected physical Map consumer can validate it.
        has_lifecycle_instructions |= has_intrinsic_maps;

        let has_selected_rows = !static_method_calls.is_empty()
            || !free_function_calls.is_empty()
            || !builtin_print_calls.is_empty()
            || !array_element_writes.is_empty()
            || !array_element_reads.is_empty()
            || !intrinsic_arrays.is_empty()
            || has_intrinsic_maps;
        Ok(Self {
            module,
            retained_root: None,
            retained_handoff: None,
            final_verified_handoff: None,
            ownership_coverage: None,
            local_slot_writes: None,
            has_selected_rows,
            plain_scalar_read_root: false,
            local_slot_fit: None,
            static_method_calls,
            free_function_calls,
            builtin_print_calls,
            array_element_writes,
            array_element_reads,
            intrinsic_arrays,
            has_lifecycle_instructions,
            has_non_lifecycle_unsupported,
            lifecycle_storage_profile: None,
            whole_program_fit: None,
            selected_consumer: None,
            program_dispatch: None,
        })
    }

    /// Source artifact selection calls this only after strict verification of
    /// the final module. The borrowed proofs cannot outlive that module.
    /// Records the typed fit as a fact; breakage is returned.
    pub(super) fn bind_verified_local_slot_writes(mut self) -> Result<Self, String> {
        use crate::mir::local_slot_backend_capability::local_slot_fit_v1;
        let proofs = VerifiedLocalSlotWrites::verify(self.module);
        self.local_slot_fit = Some(local_slot_fit_v1(self.module, &proofs)?);
        if proofs.has_writes() {
            self.local_slot_writes = Some(proofs);
        }
        Ok(self)
    }

    /// Bind the final verification of this exact module under the handoff
    /// the view already holds; a verification of another module or root is
    /// refused. Only a passing strict artifact verdict marks the handoff
    /// verified; every lane lends its ownership coverage.
    pub(super) fn bind_final_verification(
        mut self,
        verified: &crate::mir::verification::final_verification::FinalVerificationV1<'_>,
    ) -> Result<Self, String> {
        if !std::ptr::eq(verified.module(), self.module)
            || verified.root().map(|root| root as *const _) != self.retained_handoff.map(|root| root as *const _)
        {
            return Err("[freeze:contract][published-final-verification/foreign-module-or-root]".into());
        }
        if let Some(root) = verified.root().filter(|_| !self.has_lifecycle_instructions) {
            refuse_non_integer_display_v1(&self, root.script_root().is_some())?;
            if let Some(main) = self.module.functions.get("main") {
                refuse_mixed_kind_join_v1(main)?;
            }
        }
        if verified.proves_root() {
            self.final_verified_handoff = self.retained_handoff;
        }
        self.ownership_coverage = Some(verified.coverage());
        Ok(self)
    }

    /// `None` when no finishing examined this view's module.
    pub(crate) fn ownership_coverage(
        &self,
    ) -> Option<&crate::mir::verification::ownership_coverage::OwnershipCoverageV1> {
        self.ownership_coverage.as_ref()
    }

    pub(crate) fn final_verified_under(
        &self,
        handoff: &crate::mir::finalized_root_handoff::FinalizedRootHandoffV1,
    ) -> bool {
        self.final_verified_handoff.is_some_and(|proved| std::ptr::eq(proved, handoff))
    }

    pub(crate) fn local_slot_writes(&self) -> Option<&VerifiedLocalSlotWrites<'module>> {
        self.local_slot_writes.as_ref()
    }

    /// Select the EXE consumer once, from the facts the view holds: the
    /// observed rows, the finalized handoff, the local-write fit, the
    /// lifecycle admission and a retained Script Array.
    pub(crate) fn selected_consumer_v1(&self) -> PublishedConsumerV1 {
        if let Some(selected) = self.selected_consumer {
            return selected;
        }
        let physical = if self.has_lifecycle_instructions {
            PublishedConsumerV1::LifecycleV4
        } else {
            PublishedConsumerV1::StaticV2
        };
        match self.route() {
            PublishedStaticMethodRouteV1::ExplicitCompatibility => PublishedConsumerV1::Compatibility,
            PublishedStaticMethodRouteV1::CanonicalTyped => physical,
            PublishedStaticMethodRouteV1::UnsupportedBeforeObject if self.is_lifecycle_admission_candidate_v1() =>
                PublishedConsumerV1::AwaitingLifecycleAdmission,
            PublishedStaticMethodRouteV1::UnsupportedBeforeObject => PublishedConsumerV1::NoConsumer,
        }
    }

    /// The route classification, derived from the facts in this one place;
    /// no owner writes or overrides it. Admission makes the view canonical; a
    /// module with only selected-family rows is canonical; a module with no
    /// selected-family row stays compatibility unless the finalized root is a
    /// plain scalar read or every local write is proven.
    pub(crate) fn route(&self) -> PublishedStaticMethodRouteV1 {
        use crate::mir::local_slot_backend_capability::LocalSlotFitV1;
        if self.lifecycle_storage_profile.is_some() {
            return PublishedStaticMethodRouteV1::CanonicalTyped;
        }
        match self.observed_route_v1() {
            PublishedStaticMethodRouteV1::ExplicitCompatibility
                if self.plain_scalar_read_root
                    || self.local_slot_fit == Some(LocalSlotFitV1::Ready) =>
                PublishedStaticMethodRouteV1::CanonicalTyped,
            observed => observed,
        }
    }

    /// The classification of the observed rows alone.
    pub(super) fn observed_route_v1(&self) -> PublishedStaticMethodRouteV1 {
        if self.has_non_lifecycle_unsupported || self.has_lifecycle_instructions {
            PublishedStaticMethodRouteV1::UnsupportedBeforeObject
        } else if self.has_selected_rows {
            PublishedStaticMethodRouteV1::CanonicalTyped
        } else {
            PublishedStaticMethodRouteV1::ExplicitCompatibility
        }
    }

    /// A callable lifecycle admission candidate: lifecycle rows, not yet
    /// admitted. Both the selection and the admission read this one fact.
    pub(crate) fn is_lifecycle_admission_candidate_v1(&self) -> bool {
        self.has_lifecycle_instructions
            && self.lifecycle_storage_profile.is_none()
    }

    /// The lifecycle admission bound its storage profile to this view.
    pub(crate) fn is_lifecycle_admitted_v1(&self) -> bool {
        self.lifecycle_storage_profile.is_some()
    }

    #[cfg(test)]
    pub(crate) fn static_method_calls(&self) -> &[PublishedStaticMethodCallRef<'module>] {
        &self.static_method_calls
    }

    #[cfg(test)]
    pub(crate) fn free_function_calls(&self) -> &[PublishedFreeFunctionCallRef<'module>] {
        &self.free_function_calls
    }

    #[cfg(test)]
    pub(crate) fn builtin_print_calls(&self) -> &[PublishedBuiltinPrintCallRef<'module>] {
        &self.builtin_print_calls
    }

    #[cfg(test)]
    pub(crate) fn array_element_reads(&self) -> &[PublishedArrayElementReadRef<'module>] {
        &self.array_element_reads
    }

    #[cfg(test)]
    pub(crate) fn array_element_writes(&self) -> &[PublishedArrayElementWriteRef<'module>] {
        &self.array_element_writes
    }

    /// Borrow the one published physical definition for an already-selected
    /// key.  This is a relation lookup, not a name resolver.
    pub(crate) fn definition(
        &self,
        key: &CanonicalSameModuleCallableKeyV1,
    ) -> Option<&'module MirFunction> {
        let symbol = self.module.canonical_callable_definition_symbol(key)?;
        self.module.functions.get(symbol)
    }
}

fn is_builtin_print_target(target: &CanonicalGlobalTargetV1) -> bool {
    matches!(
        target,
        CanonicalGlobalTargetV1::Builtin(CanonicalBuiltinGlobalV1::Print)
    )
}

fn validate_builtin_print_call(
    function_name: &str,
    dst: Option<ValueId>,
    args: &[ValueId],
) -> Result<(), PublishedMirBackendViewErrorV1> {
    if let Some(dst) = dst {
        return Err(PublishedMirBackendViewErrorV1::BuiltinPrintHasDestination {
            function: function_name.to_owned(),
            dst,
        });
    }
    if args.len() != 1 {
        return Err(PublishedMirBackendViewErrorV1::BuiltinPrintArityMismatch {
            function: function_name.to_owned(),
            expected: 1,
            actual: args.len(),
        });
    }
    Ok(())
}

fn validate_definition_table(module: &MirModule) -> Result<(), PublishedMirBackendViewErrorV1> {
    for (key, symbol) in &module.canonical_callable_definitions {
        let Some(function) = module.functions.get(symbol) else {
            return Err(PublishedMirBackendViewErrorV1::DefinitionMissing { key: key.clone() });
        };
        if symbol != &key.mir_symbol_projection() {
            return Err(PublishedMirBackendViewErrorV1::DefinitionSymbolMismatch {
                key: key.clone(),
                symbol: symbol.clone(),
            });
        }
        let expected = expected_physical_arity(key);
        let actual = function.signature.params.len();
        if actual != expected {
            return Err(PublishedMirBackendViewErrorV1::DefinitionArityMismatch {
                key: key.clone(),
                expected,
                actual,
            });
        }
    }
    Ok(())
}

fn validate_static_call<'module>(
    module: &'module MirModule,
    function_name: &str,
    key: CanonicalSameModuleCallableKeyV1,
    args: &'module [ValueId],
) -> Result<
    (&'module CanonicalSameModuleCallableKeyV1, &'module MirFunction),
    PublishedMirBackendViewErrorV1,
> {
    let Some((published_key, symbol)) = module
        .canonical_callable_definitions
        .iter()
        .find(|(published_key, _)| *published_key == &key)
    else {
        return Err(
            PublishedMirBackendViewErrorV1::StaticCallDefinitionMissing {
                function: function_name.to_owned(),
                key,
            },
        );
    };
    let expected = key.arity() as usize;
    if args.len() != expected {
        return Err(PublishedMirBackendViewErrorV1::StaticCallArityMismatch {
            function: function_name.to_owned(),
            key,
            expected,
            actual: args.len(),
        });
    }
    let Some(function) = module.functions.get(symbol) else {
        return Err(
            PublishedMirBackendViewErrorV1::StaticCallDefinitionMissing {
                function: function_name.to_owned(),
                key,
            },
        );
    };
    debug_assert_eq!(symbol, &key.mir_symbol_projection());
    Ok((published_key, function))
}

fn validate_free_function_call<'module>(
    module: &'module MirModule,
    function_name: &str,
    key: CanonicalSameModuleCallableKeyV1,
    args: &'module [ValueId],
) -> Result<
    (&'module CanonicalSameModuleCallableKeyV1, &'module MirFunction),
    PublishedMirBackendViewErrorV1,
> {
    let Some((published_key, symbol)) = module
        .canonical_callable_definitions
        .iter()
        .find(|(published_key, _)| *published_key == &key)
    else {
        return Err(
            PublishedMirBackendViewErrorV1::FreeFunctionCallDefinitionMissing {
                function: function_name.to_owned(),
                key,
            },
        );
    };
    let expected = key.arity() as usize;
    if args.len() != expected {
        return Err(
            PublishedMirBackendViewErrorV1::FreeFunctionCallArityMismatch {
                function: function_name.to_owned(),
                key,
                expected,
                actual: args.len(),
            },
        );
    }
    let Some(function) = module.functions.get(symbol) else {
        return Err(
            PublishedMirBackendViewErrorV1::FreeFunctionCallDefinitionMissing {
                function: function_name.to_owned(),
                key,
            },
        );
    };
    debug_assert_eq!(symbol, &key.mir_symbol_projection());
    Ok((published_key, function))
}

pub(crate) use c_transport_v2::{
    FrameHeader as PublishedStaticFrameHeaderV2, PublishedStaticMethodCFrameV2,
};
pub(crate) use map_named_allocations::NamedAllocationConsumer;

#[cfg(test)]
mod named_array_source_tests;

#[cfg(test)]
mod falling_main_tests;

/// The operand pairs of every `+` of a function.
fn added_operands_v1(owner: &MirFunction) -> Vec<(ValueId, ValueId)> {
    owner.blocks.values().flat_map(|block| block.all_instructions()).filter_map(|row| match row {
        MirInstruction::BinOp { op: crate::mir::BinaryOp::Add, lhs, rhs, .. } => Some((*lhs, *rhs)),
        _ => None,
    }).collect()
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum JoinedKind { Integer, Float, Bool, Null, Text }

/// The primitive kinds which can reach a value. A Box or an unknown value
/// contributes none, so a nullable reference stays as it is.
fn reaching_kinds_v1(
    owner: &MirFunction,
    defs: &crate::mir::value_origin::ValueDefMap,
    value: ValueId,
) -> std::collections::BTreeSet<JoinedKind> {
    use crate::mir::value_origin::resolve_value_origin;
    use crate::mir::{ConstValue, MirType};
    let mut kinds = std::collections::BTreeSet::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut pending = vec![value];
    while let Some(value) = pending.pop() {
        let origin = resolve_value_origin(owner, defs, value);
        if !seen.insert(origin) {
            continue;
        }
        let kind = match crate::mir::array_receiver_proof::def_instruction(owner, defs, origin) {
            Some(MirInstruction::Phi { inputs, .. }) => {
                pending.extend(inputs.iter().map(|(_, input)| *input));
                continue;
            }
            Some(MirInstruction::Const { value, .. }) => match value {
                ConstValue::Integer(_) => Some(JoinedKind::Integer),
                ConstValue::Float(_) => Some(JoinedKind::Float),
                ConstValue::Bool(_) => Some(JoinedKind::Bool),
                ConstValue::Null | ConstValue::Void => Some(JoinedKind::Null),
                ConstValue::String(_) => Some(JoinedKind::Text),
            },
            _ => match owner.metadata.value_types.get(&origin) {
                Some(MirType::Integer) => Some(JoinedKind::Integer),
                Some(MirType::Float) => Some(JoinedKind::Float),
                Some(MirType::Bool) => Some(JoinedKind::Bool),
                Some(MirType::Void) => Some(JoinedKind::Null),
                Some(MirType::String) => Some(JoinedKind::Text),
                Some(MirType::Box(name)) if name == "StringBox" => Some(JoinedKind::Text),
                _ => None,
            },
        };
        kinds.extend(kind);
    }
    kinds
}

/// StaticV2 reads a join with one kind. Until the join is a tagged value, a
/// `main` which reads a join of different kinds is refused before it is read.
fn refuse_mixed_kind_join_v1(owner: &MirFunction) -> Result<(), String> {
    use crate::mir::value_origin::build_value_def_map;
    let defs = build_value_def_map(owner);
    let read = owner.blocks.values().flat_map(|block| block.all_instructions())
        // Moving or ending a value does not read its kind.
        .filter(|row| !matches!(row, MirInstruction::Phi { .. } | MirInstruction::Copy { .. }
            | MirInstruction::ReleaseStrong { .. } | MirInstruction::KeepAlive { .. }))
        .flat_map(|row| row.used_values());
    for value in read {
        if reaching_kinds_v1(owner, &defs, value).len() > 1 {
            return Err("[freeze:contract][static-v2/mixed-kind-join] `main` reads a value which \
                has a different kind on each side of a join".into());
        }
    }
    Ok(())
}

/// StaticV2 prints every value as an integer. An App Main that would print a
/// Bool, Float or missing value, or an element of an Array holding anything but
/// integers, would show a number that is not the value: refuse it. An Array or
/// a Map has no display yet, so printing one, or an element of an Array which
/// is given those and no Integer, is refused in a Script too.
fn refuse_non_integer_display_v1(view: &PublishedMirBackendView<'_>, script: bool) -> Result<(), String> {
    use crate::mir::value_origin::{build_value_def_map, resolve_value_origin, ValueDefMap};
    use crate::mir::{ConstValue, MirType};
    fn source<'f>(owner: &'f MirFunction, defs: &ValueDefMap, value: ValueId)
        -> (ValueId, Option<&'f MirInstruction>) {
        let origin = resolve_value_origin(owner, defs, value);
        (origin, crate::mir::array_receiver_proof::def_instruction(owner, defs, origin))
    }
    #[derive(Clone, Copy, PartialEq)]
    enum Shown { Text, Other, Container }
    fn non_integer(owner: &MirFunction, defs: &ValueDefMap, value: ValueId) -> Option<Shown> {
        let (origin, instruction) = source(owner, defs, value);
        if let Some(MirInstruction::Const { value, .. }) = instruction {
            return match value {
                ConstValue::Integer(_) => None,
                ConstValue::String(_) => Some(Shown::Text),
                _ => Some(Shown::Other),
            };
        }
        match owner.metadata.value_types.get(&origin) {
            Some(MirType::String) => Some(Shown::Text),
            Some(MirType::Box(name)) if name == "StringBox" => Some(Shown::Text),
            Some(MirType::Float | MirType::Bool) => Some(Shown::Other),
            Some(MirType::Array(_)) => Some(Shown::Container),
            Some(MirType::Box(name)) if name == "ArrayBox" || name == "MapBox" => Some(Shown::Container),
            // `+` with a Text side is Text, whether or not a type says so.
            _ => match instruction {
                Some(MirInstruction::BinOp { op: crate::mir::BinaryOp::Add, lhs, rhs, .. }) => [*lhs, *rhs]
                    .into_iter()
                    .any(|side| non_integer(owner, defs, side) == Some(Shown::Text))
                    .then_some(Shown::Text),
                _ => None,
            },
        }
    }
    let function = |name: &str| &view.module.functions[name];
    // Each element write: its function, its Array, and what it puts there.
    let written = view.array_element_writes.iter().map(|write| {
        let owner = function(write.function_name);
        let defs = build_value_def_map(owner);
        (write.function_name, resolve_value_origin(owner, &defs, write.receiver),
            non_integer(owner, &defs, write.value))
    }).collect::<Vec<_>>();
    // What is displayed: each print argument, and each value a String addition
    // turns into text.
    let prints = view.builtin_print_calls.iter()
        .map(|print| (print.function_name, print.args.to_vec(), true));
    let additions = view.module.functions.iter().flat_map(|(name, owner)| {
        let defs = build_value_def_map(owner);
        added_operands_v1(owner).into_iter()
            .filter(|(lhs, _)| non_integer(owner, &defs, *lhs) == Some(Shown::Text))
            .map(|(_, rhs)| (name.as_str(), vec![rhs], false))
            .collect::<Vec<_>>()
    });
    for (function_name, mut pending, printed) in prints.chain(additions) {
        let owner = function(function_name);
        let defs = build_value_def_map(owner);
        let mut seen = std::collections::BTreeSet::new();
        while let Some(value) = pending.pop() {
            if !seen.insert(value) {
                continue;
            }
            let (origin, instruction) = source(owner, &defs, value);
            let element = view.array_element_reads.iter()
                .find(|read| read.function_name == function_name && read.dst == Some(origin));
            let shown = non_integer(owner, &defs, origin);
            let container_element = element.is_some_and(|read| {
                let array = resolve_value_origin(owner, &defs, read.receiver);
                let given = |wanted: Option<Shown>| written.iter()
                    .any(|row| *row == (function_name, array, wanted));
                given(Some(Shown::Container)) && !given(None)
            });
            if shown == Some(Shown::Container) || container_element {
                return Err("[freeze:contract][print-expression/source-unavailable] the display of an \
                    Array or a Map is not available".into());
            }
            let mixed_written = written.iter()
                .any(|row| matches!(row.2, Some(Shown::Text | Shown::Other)));
            if printed && !script && (element.is_some() && mixed_written || shown == Some(Shown::Other)) {
                return Err("[freeze:contract][print-expression/source-unavailable] App Main prints a value \
                    that only the lifecycle path can display".into());
            }
            if let Some(MirInstruction::BinOp { lhs, rhs, .. }) = instruction {
                pending.extend([*lhs, *rhs]);
            }
        }
    }
    Ok(())
}
