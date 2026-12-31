//! Consuming final validation of the existing root/Birth source payloads.
//! Diagnostic compilation and artifact admission share the same built module.
use super::*;
use std::collections::BTreeSet;

pub(crate) use script_result::{FinalizedScriptNormalResultV1, FinalizedScriptRootV1};
pub(in crate::mir::builder) use script_result::ScriptRootResultCheckV1;

/// One completed root owns either the callable or Script source payload.
/// This retention slot does not issue Script artifact ABI or lifecycle permission.
#[derive(Debug)]
pub(in crate::mir::builder) enum RootValidation {
    Absent,
    OrdinaryNew {
        /// The entry function. A component has none: the ledger checks its
        /// declared functions and there is no root row.
        key: Option<String>,
        ledger: Rc<OrdinaryNewClaimLedgerV1>,
    },
    Script {
        key: String,
        entry: crate::mir::BasicBlockId,
        source: super::super::normal_script_semantic_lowering_state::ScriptSemanticLoweringState,
        result: Option<ScriptRootResultCheckV1>,
        finalized: Option<FinalizedScriptRootV1>,
    },
}

impl RootValidation {
    /// The finished exit ownership rows the validation recorded. Script and
    /// absent roots record none; their functions are judged by the module.
    fn exit_ownership_rows(&self) -> crate::mir::verification::ownership_coverage::ExitOwnershipRowsV1 {
        match self {
            Self::OrdinaryNew { ledger, .. } => ledger.finished_exit_ownership_rows_v1(),
            Self::Absent | Self::Script { .. } => Default::default(),
        }
    }

    fn validate(&mut self, module: &MirModule, artifact: bool) -> Result<BTreeSet<String>, String> {
        match self {
            Self::Absent => Ok(BTreeSet::new()),
            Self::OrdinaryNew { key, ledger } => {
                let root = key.as_deref().map(|key| root_function(module, key)).transpose()?;
                // Every declared function is checked whether or not the module
                // has an entry.
                let covered = ledger.validate_finalized_child_functions(module, artifact)?;
                if let Some(root) = root {
                    if artifact && (has_lifecycle(root) || has_exact_field_read(root)) {
                        ledger.validate_artifact_after_compiler_finishing(root)?;
                    } else {
                        ledger.validate_after_compiler_finishing(root)?;
                    }
                }
                ledger.validate_finished_i64_origins_v1(module)?;
                Ok(covered)
            }
            Self::Script {
                key,
                entry,
                source,
                result,
                finalized,
            } => {
                let root = root_function(module, key)?;
                if root.entry_block != *entry {
                    return Err(fault("script-root-owner-drift"));
                }
                source.validate_finished_script_root(root)?;
                let result = result
                    .take()
                    .ok_or_else(|| fault("script-result-already-finished"))?;
                *finalized = Some(result.finish(root)?);
                Ok(BTreeSet::new())
            }
        }
    }
}

fn root_function<'module>(
    module: &'module MirModule,
    key: &str,
) -> Result<&'module crate::mir::MirFunction, String> {
    let root = module
        .functions
        .get(key)
        .ok_or_else(|| fault("root-missing"))?;
    if root.signature.name != key {
        return Err(fault("root-key-drift"));
    }
    Ok(root)
}

impl CompletedNormalDefaultRootCatalogLifecycleV1 {
    pub(in crate::mir) fn is_component(&self) -> bool {
        self.component
    }

    /// Borrow liveness from this completed draft before its source is consumed.
    pub(in crate::mir) fn scalar_finishing_liveness_v1(
        &self,
    ) -> Result<crate::mir::passes::dce::RequiredLivenessRoots, String> {
        match &self.root_validation {
            RootValidation::OrdinaryNew { key, ledger } => {
                ledger.scalar_finishing_liveness_v1(&self.module, key.as_deref())
            }
            RootValidation::Absent | RootValidation::Script { .. } => Ok(Default::default()),
        }
    }

    #[cfg(test)]
    pub(in crate::mir::builder) fn ordinary_root_ledger_for_test(
        &self,
    ) -> (String, Rc<OrdinaryNewClaimLedgerV1>) {
        match &self.root_validation {
            RootValidation::OrdinaryNew { key: Some(key), ledger } => (key.clone(), Rc::clone(ledger)),
            _ => panic!("ordinary root fixture"),
        }
    }

    /// A bare module cannot carry the original owned-transfer witnesses.
    pub(in crate::mir) fn require_bare_call_argument_sources_v1(&self) -> Result<(), String> {
        if matches!(&self.root_validation, RootValidation::OrdinaryNew { ledger, .. }
            if ledger.has_taken_call_argument_sources_v1())
        {
            return Err("[freeze:contract][bare-mir/take-source-handoff-required]".into());
        }
        Ok(())
    }

    fn into_checked_parts(
        self, witnesses: WitnessRetentionV1,
    ) -> (
        ModuleBuilderInvocationSessionV1,
        MirModule,
        impl FnOnce(&MirModule) -> Result<SealedRootV1, String>,
    ) {
        let validate = move |module: &MirModule| {
            match witnesses {
                WitnessRetentionV1::RefuseOnBareModule => {
                    crate::mir::named_array_obligation::reject_unretained_module(module)?;
                }
                WitnessRetentionV1::KeepOnRoot => {}
            }
            let mut root_validation = self.root_validation;
            // Retain original source evidence for the final diagnostic verifier
            // for borrowed arguments and Dynamic uses that require the existing source seal.
            let tagged_comparison = module.functions.values().any(|function| {
                !function.metadata.borrowed_integer_comparisons.is_empty()
                    || function.blocks.values().flat_map(|block| block.all_instructions()).any(
                        |row| matches!(row, crate::mir::MirInstruction::Compare { op, .. } if op.reads_dynamic()),
                    )
            });
            // Witnesses a bare module cannot carry, kept on the root.
            let keep_on_root = witnesses == WitnessRetentionV1::KeepOnRoot;
            if (keep_on_root && crate::mir::named_array_obligation::has_obligations(module))
                || matches!(&root_validation, RootValidation::OrdinaryNew { ledger, .. }
                if (keep_on_root && (ledger.has_taken_call_argument_sources_v1()
                    || !ledger.checked_field_read_owners_v1().is_empty()
                    || ledger.has_stored_receiver_sources_v1()))
                    || ledger.requires_dynamic_result_handoff_v1()
                    || ledger.requires_lexical_text_handoff_v1()
                    || crate::mir::verification::requires_borrowed_call_argument_source_uses(module)
                    || tagged_comparison
                    || crate::mir::verification::requires_dynamic_field_source_uses(module)
                    // A counted function is proved only with its real owner.
                    || module.functions.values().any(crate::mir::ownership_ssa::contains_counted_box_v1))
            {
                return finish_and_seal_document(root_validation, module, self.callables, self.construction);
            }
            let _callables = self.callables;
            let _ = root_validation.validate(module, false)?;
            let rows = root_validation.exit_ownership_rows();
            // Bare MIR drops the finalized call loans. Check their retained
            // source products, rather than the opcodes that also occur in Loops.
            if matches!(&root_validation, RootValidation::OrdinaryNew { ledger, .. }
                if ledger.has_dynamic_receiver_source_uses_v1())
            {
                return Err(fault("dynamic-receiver-source-handoff-required"));
            }
            for function in module.functions.values() {
                crate::mir::verification::check_string_call_source_uses(function, |_, _, _, _| false)
                    .map_err(|reason| format!("[freeze:contract][bare-mir/{reason}]"))?;
            }
            for (key, validation) in self.construction {
                let definition = module
                    .canonical_callable_definition_symbol(&key)
                    .and_then(|symbol| module.functions.get(symbol))
                    .ok_or_else(|| {
                        "[freeze:contract][construction/finished-definition-missing]".to_owned()
                    })?;
                validation.validate_after_compiler_finishing(definition)?;
            }
            Ok((None, rows))
        };
        (self.session, self.module, validate)
    }

    /// The bare-module API: refuses what a bare module cannot carry.
    pub(in crate::mir) fn into_parts(
        self,
    ) -> (
        ModuleBuilderInvocationSessionV1,
        MirModule,
        impl FnOnce(&MirModule) -> Result<SealedRootV1, String>,
    ) {
        self.into_checked_parts(WitnessRetentionV1::RefuseOnBareModule)
    }

    /// A dump that returns no module keeps those witnesses on its root.
    pub(in crate::mir) fn into_diagnostic_parts(
        self,
    ) -> (
        ModuleBuilderInvocationSessionV1,
        MirModule,
        impl FnOnce(&MirModule) -> Result<SealedRootV1, String>,
    ) {
        self.into_checked_parts(WitnessRetentionV1::KeepOnRoot)
    }
}

impl CompletedNormalDefaultRootCatalogLifecycleV1 {
    pub(in crate::mir) fn into_artifact_parts(
        self,
    ) -> (
        ModuleBuilderInvocationSessionV1,
        MirModule,
        impl FnOnce(&MirModule) -> Result<SealedRootV1, String>,
    ) {
        let validate = move |module: &MirModule| {
            let callables = self.callables;
            let mut covered = BTreeSet::new();
            let mut root_validation = self.root_validation;
            let retained_root = match &root_validation {
                RootValidation::OrdinaryNew { key, .. } => key.clone(),
                RootValidation::Script { .. } | RootValidation::Absent => None,
            };
            let child_symbols = root_validation.validate(module, true)?;
            let rows = root_validation.exit_ownership_rows();
            // Finishing-checked children carry ledger-owned exact field
            // reads (`validate_field_reads` ran for each of them inside
            // `validate`), so they own `ObjectFieldGet` the same way the
            // retained root does.
            let mut exact_read_owners: BTreeSet<_> = child_symbols.iter().cloned().collect();
            covered.extend(child_symbols);
            if let Some(key) = &retained_root {
                covered.insert(key.clone());
            }
            let mut birth_keys = BTreeSet::new();
            for (key, validation) in &self.construction {
                if key.namespace()
                    != hakorune_mir_defs::SameModuleCallableNamespaceV1::BirthConstructor
                    || !birth_keys.insert(key.clone())
                {
                    return Err(fault("foreign-or-duplicate-birth-key"));
                }
                let symbol = module
                    .canonical_callable_definition_symbol(&key)
                    .ok_or_else(|| fault("birth-definition-missing"))?;
                if symbol != key.mir_symbol_projection() {
                    return Err(fault("birth-definition-symbol-drift"));
                }
                if !covered.insert(symbol.to_owned()) {
                    return Err(fault("duplicate-function-coverage"));
                }
                let definition = module
                    .functions
                    .get(symbol)
                    .ok_or_else(|| fault("birth-function-missing"))?;
                if definition.signature.name != symbol {
                    return Err(fault("birth-function-symbol-drift"));
                }
                validation.validate_artifact_after_compiler_finishing(definition)?;
                // The construction owner just corroborated every exact read
                // against its retained original Call packet; role alone grants none.
                if has_exact_field_read(definition) { exact_read_owners.insert(symbol.to_owned()); }
            }
            for key in module.canonical_callable_definitions.keys() {
                if key.namespace()
                    == hakorune_mir_defs::SameModuleCallableNamespaceV1::BirthConstructor
                    && !birth_keys.contains(key)
                {
                    return Err(fault("uncovered-birth-definition"));
                }
            }
            for (symbol, function) in &module.functions {
                if has_exact_field_read(function)
                    && retained_root.as_ref() != Some(symbol)
                    && !exact_read_owners.contains(symbol)
                {
                    return Err(fault("unowned-exact-field-read"));
                }
                if has_lifecycle(function) && !covered.contains(symbol) {
                    return Err(fault("uncovered-lifecycle-function"));
                }
            }
            seal_with_final_take_supply(root_validation, rows, module, &birth_keys, callables, self.construction)
        };
        (self.session, self.module, validate)
    }
}

impl CompletedNormalDefaultRootCatalogLifecycleV1 {
    /// Document publication finishing: the same consuming shape as
    /// `into_artifact_parts` minus object-compilation admission. The
    /// non-artifact finishing validation and the sole finalized-handoff
    /// seal still run — a `RetainedUnavailable` claim stays claim-owned
    /// and is never promoted or rebound into lifecycle bindings.
    pub(in crate::mir) fn into_document_parts(
        self,
    ) -> (
        ModuleBuilderInvocationSessionV1,
        MirModule,
        impl FnOnce(&MirModule) -> Result<SealedRootV1, String>,
    ) {
        let validate = move |module: &MirModule| {
            finish_and_seal_document(self.root_validation, module, self.callables, self.construction)
        };
        (self.session, self.module, validate)
    }
}

/// Source witnesses a bare module cannot carry (taken arguments, named-array
/// obligations, field reads): refused by the bare API, or sealed on the root.
#[derive(Clone, Copy, PartialEq, Eq)]
enum WitnessRetentionV1 {
    RefuseOnBareModule,
    KeepOnRoot,
}

/// A sealed root: its finalized handoff and the exit rows carrying its take supply.
type SealedRootV1 = (
    Option<crate::mir::finalized_root_handoff::FinalizedRootHandoffV1>,
    crate::mir::verification::ownership_coverage::ExitOwnershipRowsV1,
);

/// Document finishing and the retained diagnostic: the same finishing
/// consumers, then the exit rows and the one seal.
fn finish_and_seal_document(
    mut root: RootValidation,
    module: &MirModule,
    callables: Option<crate::mir::normal_callable_semantic_package::VerifiedCallableResultContractCohortV1>,
    construction: RetainedConstructionDrafts,
) -> Result<SealedRootV1, String> {
    let birth_keys = finish_document_inputs(&mut root, module, &construction)?;
    let rows = root.exit_ownership_rows();
    seal_with_final_take_supply(root, rows, module, &birth_keys, callables, construction)
}

/// The document route and its test checkpoint use the same finishing consumers.
fn finish_document_inputs(
    root: &mut RootValidation,
    module: &crate::mir::MirModule,
    construction: &RetainedConstructionDrafts,
) -> Result<BTreeSet<hakorune_mir_defs::CanonicalSameModuleCallableKeyV1>, String> {
    root.validate(module, false)?;
    let mut keys = BTreeSet::new();
    for (key, validation) in construction {
        if key.namespace() != hakorune_mir_defs::SameModuleCallableNamespaceV1::BirthConstructor
            || !keys.insert(key.clone())
        {
            return Err(fault("foreign-or-duplicate-birth-key"));
        }
        let definition = module
            .canonical_callable_definition_symbol(&key)
            .and_then(|symbol| module.functions.get(symbol))
            .ok_or_else(|| {
                "[freeze:contract][construction/finished-definition-missing]".to_owned()
            })?;
        validation.validate_after_compiler_finishing(definition)?;
    }
    Ok(keys)
}

#[cfg(test)]
impl CompletedNormalDefaultRootCatalogLifecycleV1 {
    /// Retain the actual cohort and ledger at the original pre-seal checkpoint.
    pub(in crate::mir) fn document_preflight_parts_for_test(
        mut self,
        simplify: bool,
    ) -> Result<(
        String,
        crate::mir::MirModule,
        Rc<OrdinaryNewClaimLedgerV1>,
        BTreeSet<hakorune_mir_defs::CanonicalSameModuleCallableKeyV1>,
        Option<
            crate::mir::normal_callable_semantic_package::VerifiedCallableResultContractCohortV1,
        >,
    ), String>{
        if simplify {
            // Match production finishing: the same retained source proofs lend
            // their required producers before CFG transformations consume them.
            let roots = self.scalar_finishing_liveness_v1()?;
            crate::mir::passes::simplify_cfg::simplify_with_preserved_producers(&mut self.module, &roots);
        }
        let keys =
            finish_document_inputs(&mut self.root_validation, &self.module, &self.construction)?;
        let RootValidation::OrdinaryNew { key: Some(key), ledger } = self.root_validation else {
            panic!("ordinary document fixture");
        };
        Ok((key, self.module, ledger, keys, self.callables))
    }
}

/// Finish each existing root family with all named-array input checks before take.
/// Every route seals here: the sealed handoff lends its ordinary-take supply
/// to the exit rows (read by the caller before the seal) before the finished
/// ledger is released; without a source root the rows stay as they are.
fn seal_with_final_take_supply(
    root: RootValidation,
    mut rows: crate::mir::verification::ownership_coverage::ExitOwnershipRowsV1,
    module: &MirModule,
    birth_keys: &BTreeSet<hakorune_mir_defs::CanonicalSameModuleCallableKeyV1>,
    callables: Option<crate::mir::normal_callable_semantic_package::VerifiedCallableResultContractCohortV1>,
    construction: RetainedConstructionDrafts,
) -> Result<SealedRootV1, String> {
    let handoff = seal_root_handoff(root, module, birth_keys, callables, construction)?;
    if let Some(source) = handoff.as_ref().and_then(|handoff| handoff.root_source()) {
        source.attach_final_take_supply_v1(module, &mut rows);
    }
    Ok((handoff, rows))
}

fn seal_root_handoff(
    root: RootValidation,
    module: &crate::mir::MirModule,
    birth_keys: &BTreeSet<hakorune_mir_defs::CanonicalSameModuleCallableKeyV1>,
    mut callables: Option<
        crate::mir::normal_callable_semantic_package::VerifiedCallableResultContractCohortV1,
    >,
    construction: RetainedConstructionDrafts,
) -> Result<Option<crate::mir::finalized_root_handoff::FinalizedRootHandoffV1>, String> {
    use crate::mir::finalized_root_handoff::{
        validate_named_array_handoff_inputs, FinalizedRootHandoffV1,
    };
    let script = match root {
        RootValidation::OrdinaryNew { key, ledger } => {
            return ledger
                .seal_finalized_root_birth_handoff(
                    key, module, birth_keys, callables, construction,
                )
                .map(Some);
        }
        RootValidation::Script { source, finalized, .. } => {
            source.require_finished_script_root()?;
            Some(finalized.ok_or_else(|| fault("script-result-before-finishing"))?)
        }
        RootValidation::Absent => None,
    };
    if construction.iter().any(|(_, row)| row.has_provider_calls_v1()) {
        return Err(fault("provider-call-root-source-missing"));
    }
    validate_named_array_handoff_inputs(
        module,
        callables.as_ref(),
        callables
            .as_ref()
            .map_or(&[][..], |cohort| cohort.named_array_emissions()),
        &mut |_, _| Ok(false),
    )?;
    let named_arrays = callables.as_mut().map_or_else(
        || Box::new([]) as Box<[_]>,
        |cohort| cohort.take_named_array_emissions(),
    );
    if let Some(root) = script {
        return Ok(Some(FinalizedRootHandoffV1::Script {
            root,
            callables,
            named_arrays,
        }));
    }
    Ok(callables.map(|callables| FinalizedRootHandoffV1::Module {
        callables: Some(callables),
        named_arrays,
    }))
}

fn has_lifecycle(function: &crate::mir::MirFunction) -> bool {
    function
        .blocks
        .values()
        .flat_map(|block| block.all_instructions())
        .any(|instruction| instruction.requires_lifecycle_validation())
}

fn has_exact_field_read(function: &crate::mir::MirFunction) -> bool {
    function
        .blocks
        .values()
        .flat_map(|block| block.all_instructions())
        .any(|instruction| {
            matches!(
                instruction,
                crate::mir::MirInstruction::ObjectFieldGet { .. }
            )
        })
}

fn fault(reason: &str) -> String {
    format!("[freeze:contract][lifecycle-artifact/{reason}]")
}

mod script_result {
    //! Connect the Lower completion to the finished Script root. The evidence
    //! carries neither callable authority nor coverage of ownership operations.

    use crate::mir::builder::program_root_lowering::ScriptNormalTailV1;
    use crate::mir::builder::program_root_work_plan::ScriptTailV1;
    use crate::mir::function::{FunctionSignature, RootOrdinaryNewObservation};
    use crate::mir::verification::geometry::FunctionVerificationGeometry;
    use crate::mir::verification::utils::copy_chain_to_root_at;
    use crate::mir::{
        BasicBlockId, ConstValue, MirFunction, MirInstruction, MirModule, MirType, ValueId,
    };

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum FinalizedScriptNormalResultV1 {
        I64,
        Unit,
        NoNormal,
        Outside,
    }

    #[derive(Debug)]
    pub(in crate::mir::builder) struct ScriptRootResultCheckV1 {
        signature: FunctionSignature,
        entry: BasicBlockId,
        normal: FinalizedScriptNormalResultV1,
        exits: ScriptExitImageV1,
    }

    #[derive(Debug)]
    pub(crate) struct FinalizedScriptRootV1 {
        check: ScriptRootResultCheckV1,
        unit_exit: Option<(BasicBlockId, ValueId)>,
    }

    #[derive(Debug, PartialEq)]
    struct ScriptExitImageV1 {
        normal: Vec<Option<(ValueId, FinalizedScriptNormalResultV1)>>,
        unit_exit: Option<(BasicBlockId, ValueId)>,
        fault: Vec<MirInstruction>,
        uses_fault_frame: bool,
    }

    impl ScriptRootResultCheckV1 {
        pub(in crate::mir::builder) fn bind(
            root: &MirFunction,
            tail: Option<ScriptNormalTailV1>,
        ) -> Result<Self, String> {
            let exits = ScriptExitImageV1::inspect(root)?;
            let mut returns = exits.normal.iter();
            let normal = match (returns.next(), returns.next()) {
                (None, _) => FinalizedScriptNormalResultV1::NoNormal,
                (Some(Some((value, result))), None) => match tail {
                    Some(tail) if tail.value == *value => match (tail.selection, result) {
                        (ScriptTailV1::Expression(_), _) | (_, FinalizedScriptNormalResultV1::Unit) => {
                            *result
                        }
                        _ => FinalizedScriptNormalResultV1::Outside,
                    },
                    Some(_) => return Err(fault("normal-value-drift")),
                    None => FinalizedScriptNormalResultV1::Outside,
                },
                _ => FinalizedScriptNormalResultV1::Outside,
            };
            Ok(Self {
                signature: root.signature.clone(),
                entry: root.entry_block,
                normal,
                exits,
            })
        }

        fn validate(&self, root: &MirFunction) -> Result<ScriptExitImageV1, String> {
            if self.signature != root.signature
                || self.entry != root.entry_block
                || !root.params.is_empty()
                || !matches!(
                    root.root_ordinary_new_observation(),
                    RootOrdinaryNewObservation::NotIssued
                )
            {
                return Err(fault("root-owner-drift"));
            }
            let actual = ScriptExitImageV1::inspect(root)?;
            if actual.normal != self.exits.normal {
                return Err(fault("normal-value-drift"));
            }
            if actual.fault != self.exits.fault
                || actual.uses_fault_frame != self.exits.uses_fault_frame
            {
                return Err(fault("fault-exit-drift"));
            }
            Ok(actual)
        }

        pub(super) fn finish(self, root: &MirFunction) -> Result<FinalizedScriptRootV1, String> {
            let actual = self.validate(root)?;
            let unit_exit = if self.normal == FinalizedScriptNormalResultV1::Unit {
                Some(actual.unit_exit.ok_or_else(|| fault("normal-definition-drift"))?)
            } else {
                None
            };
            Ok(FinalizedScriptRootV1 { check: self, unit_exit })
        }
    }

    impl FinalizedScriptRootV1 {
        pub(crate) fn bind(&self, module: &MirModule) -> Result<(), String> {
            let root = module
                .functions
                .get(self.key())
                .ok_or_else(|| fault("root-missing"))?;
            let actual = self.check.validate(root)?;
            if self.unit_exit.is_some() && actual.unit_exit != self.unit_exit {
                return Err(fault("normal-value-drift"));
            }
            Ok(())
        }

        pub(crate) fn is_frame_free(&self) -> bool {
            !self.check.exits.uses_fault_frame && self.check.exits.fault.is_empty()
        }

        pub(crate) fn unit_exit(&self) -> Option<(BasicBlockId, ValueId)> {
            self.unit_exit
        }

        pub(crate) fn key(&self) -> &str {
            &self.check.signature.name
        }

        pub(crate) fn entry(&self) -> BasicBlockId {
            self.check.entry
        }

        pub(crate) fn normal_result(&self) -> FinalizedScriptNormalResultV1 {
            self.check.normal
        }
    }

    impl ScriptExitImageV1 {
        fn inspect(root: &MirFunction) -> Result<Self, String> {
            let geometry = FunctionVerificationGeometry::new(root);
            let mut normal = Vec::new();
            let mut unit_exit = None;
            let mut fault_exits = Vec::new();
            for (&block, body) in &root.blocks {
                if !geometry.reachable().contains(&block) {
                    continue;
                }
                match body.terminator.as_ref() {
                    Some(MirInstruction::Return { value }) => {
                        normal.push(
                            value
                                .map(|value| {
                                    let chain = copy_chain_to_root_at(
                                        &geometry,
                                        value,
                                        block,
                                        body.instructions.len(),
                                    )
                                    .ok_or_else(|| fault("normal-definition-drift"))?;
                                    let (_, origin) = chain
                                        .last()
                                        .ok_or_else(|| fault("normal-definition-drift"))?;
                                    let result = classify_result(root, value, origin);
                                    if result == FinalizedScriptNormalResultV1::Unit {
                                        unit_exit = Some((block, value));
                                    }
                                    Ok::<_, String>((value, result))
                                })
                                .transpose()?,
                        );
                    }
                    Some(
                        row @ (MirInstruction::ReturnFault { .. }
                        | MirInstruction::CheckedCallOutFault { .. }),
                    ) => {
                        fault_exits.push(row.clone());
                    }
                    _ => {}
                }
            }
            Ok(Self {
                normal,
                unit_exit,
                fault: fault_exits,
                uses_fault_frame: root
                    .blocks
                    .values()
                    .flat_map(|block| block.all_instructions())
                    .any(MirInstruction::requires_fault_frame_v1),
            })
        }
    }

    fn classify_result(
        root: &MirFunction,
        returned: ValueId,
        origin: &MirInstruction,
    ) -> FinalizedScriptNormalResultV1 {
        use FinalizedScriptNormalResultV1::{Outside, Unit, I64};

        let returned_type = root.metadata.value_types.get(&returned);
        match (returned_type, &root.signature.return_type) {
            (Some(MirType::Void), MirType::Void) => match origin {
                MirInstruction::Const {
                    value: ConstValue::Void,
                    ..
                } => Unit,
                _ => Outside,
            },
            (Some(MirType::Integer), MirType::Integer) => match origin {
                MirInstruction::Const {
                    value: ConstValue::Integer(_),
                    ..
                } => I64,
                MirInstruction::Const { .. } => Outside,
                _ if origin
                    .dst_value()
                    .and_then(|value| root.metadata.value_types.get(&value))
                    == Some(&MirType::Integer) =>
                {
                    I64
                }
                _ => Outside,
            },
            _ => Outside,
        }
    }

    fn fault(reason: &str) -> String {
        format!("[freeze:contract][script-source/{reason}]")
    }
}

#[cfg(test)]
#[path = "normal_default_script_source_handoff_tests.rs"]
mod script_source_tests;
