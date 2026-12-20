//! Existing final-view program selection and projection; no source reclassification.
use super::*;

impl<'module> PublishedMirBackendView<'module> {
    /// Issues the complete physical image selected by final lifecycle admission.
    ///
    /// The retained source handoff selects functions and ABI.  Final MIR supplies
    /// only their already-published physical bodies; names and JSON are never
    /// consulted to select, repair, or classify the program.
    #[cfg(test)]
    pub(crate) fn issue_lifecycle_physical_program(
        &self,
    ) -> Result<PublishedLifecyclePhysicalProgramV1<'module>, String> {
        self.issue_lifecycle_physical_program_with_gaps_v1(None).map_err(String::from)
    }

    /// The same projection; with `gaps`, a capability V4 lacks is collected
    /// and every other instruction, arm and function is still checked.
    pub(in crate::mir::compiler::normal_default_pipeline) fn issue_lifecycle_physical_program_with_gaps_v1(
        &self,
        gaps: Option<&mut Vec<crate::mir::compiler::normal_default_pipeline::whole_program_fit::FitGapV1>>,
    ) -> Result<PublishedLifecyclePhysicalProgramV1<'module>, crate::mir::compiler::normal_default_pipeline::whole_program_fit::FitRefusalV1> {
        use crate::mir::compiler::normal_default_pipeline::whole_program_fit::{FitGapV1, FitRefusalV1, FitSiteV1};
        let handoff = self
            .retained_handoff
            .ok_or_else(|| fault("root-handoff-missing"))?;
        if let Some(script) = handoff.script_root() {
            use crate::mir::builder::FinalizedScriptNormalResultV1 as ScriptResult;
            let outside = |requirement, reason| FitRefusalV1::Outside(FitGapV1 {
                site: FitSiteV1 { function: script.key().to_owned(), block: None, instruction_index: None },
                requirement,
                diagnostic: fault(reason),
            });
            let root = self.module().functions.get(script.key()).ok_or_else(|| fault("root-missing"))?;
            if !script.is_frame_free() || root.blocks.values().any(|block|
                block.successors_from_terminator().contains(&script.entry()))
            {
                return Err(outside("script-frame", "script-frame-unavailable"));
            }
            let result = match script.normal_result() {
                ScriptResult::I64 => CompiledEntryRootResultV1::I64,
                ScriptResult::Unit => CompiledEntryRootResultV1::Unit,
                ScriptResult::NoNormal | ScriptResult::Outside =>
                    return Err(outside("script-result", "root-result-unavailable")),
            };
            let program = self.issue_lifecycle_physical_program_from_root(
                handoff, root, Some(result), &[], gaps,
            ).map_err(FitRefusalV1::Broken)?;
            let coverage = self.ownership_coverage()
                .ok_or_else(|| fault("script-final-ownership-missing"))?;
            if let Some(unconfirmed) = coverage.unconfirmed().iter().find(|row|
                program.functions().iter().any(|function| function.name() == row.function))
            {
                return Err(FitRefusalV1::Outside(FitGapV1 {
                    site: FitSiteV1 { function: unconfirmed.function.clone(), block: None, instruction_index: None },
                    requirement: "script-function-ownership",
                    diagnostic: fault(unconfirmed.reason),
                }));
            }
            return Ok(program);
        }
        // V4 enters the program at its retained root. A module handoff never
        // promises one (a capability V4 lacks); a promised root that is gone
        // is a broken contract.
        let Some(root) = self.retained_root() else {
            return Err(match handoff.root_key() {
                None => FitRefusalV1::Outside(FitGapV1 {
                    site: FitSiteV1 { function: String::new(), block: None, instruction_index: None },
                    requirement: "retained-root",
                    diagnostic: fault("root-missing"),
                }),
                Some(_) => FitRefusalV1::Broken(fault("root-missing")),
            });
        };
        let births = handoff.births().ok_or_else(|| fault("birth-handoff-missing"))?;
        self.issue_lifecycle_physical_program_from_root(handoff, root, None, births, gaps)
            .map_err(FitRefusalV1::Broken)
    }

    fn issue_lifecycle_physical_program_from_root(
        &self,
        handoff: &'module crate::mir::finalized_root_handoff::FinalizedRootHandoffV1,
        root: &'module MirFunction,
        script_result: Option<CompiledEntryRootResultV1>,
        births: &[crate::mir::normal_callable_semantic_package::BirthAbiHandoffV1],
        mut gaps: Option<&mut Vec<crate::mir::compiler::normal_default_pipeline::whole_program_fit::FitGapV1>>,
    ) -> Result<PublishedLifecyclePhysicalProgramV1<'module>, String> {
        // Ordinary membership is transitive: every emitted function carries
        // its own sealed call rows, and callees discovered mid-walk join the
        // walk. The retained root selects the entry, not the edge set.
        // Birth units seed the walk too: a qualified-static provider
        // argument is a sealed `ExactI64` call row emitted inside the birth
        // caller, so its callee joins `ordinary_sites` through the same
        // membership proof and the birth carries its own call set.
        if !self.is_lifecycle_admitted_v1() {
            return Err(fault("not-final-lifecycle-view"));
        }
        let participants = self.retained_borrowed_participants_v1()?;
        let mut call_sets: std::collections::BTreeMap<&str, Vec<OrdinaryCallSite>> =
            std::collections::BTreeMap::new();
        let mut ordinary_sites: std::collections::BTreeMap<
            hakorune_mir_defs::CanonicalSameModuleCallableKeyV1,
            OrdinaryCallSite,
        > = std::collections::BTreeMap::new();
        {
            let mut visited = BTreeSet::from([root.signature.name.as_str()]);
            let mut pending = std::collections::VecDeque::from([root]);
            for birth in births {
                let symbol = self
                    .module()
                    .canonical_callable_definition_symbol(birth.target())
                    .ok_or_else(|| fault("birth-definition-missing"))?;
                if visited.insert(symbol) {
                    pending.push_back(
                        self.module()
                            .functions
                            .get(symbol)
                            .ok_or_else(|| fault("birth-function-missing"))?,
                    );
                }
            }
            for key in participants.keys().chain(self.dynamic_provider_keys_v1()) {
                let symbol = self
                    .module()
                    .canonical_callable_definition_symbol(key)
                    .ok_or_else(|| fault("ordinary-participant-definition-missing"))?;
                if visited.insert(symbol) {
                    pending.push_back(
                        self.module()
                            .functions
                            .get(symbol)
                            .ok_or_else(|| fault("ordinary-participant-function-missing"))?,
                    );
                }
            }
            while let Some(function) = pending.pop_front() {
                let sites = collect_ordinary_calls(function)?;
                for site in &sites {
                    let key = ordinary_callable_key(&site.call.callee)?;
                    match ordinary_sites.entry(key.clone()) {
                        std::collections::btree_map::Entry::Vacant(entry) => {
                            entry.insert(site.clone());
                        }
                        // One physical result contract per callee key; a key
                        // cannot be both an i64 callee and a Map callee.
                        std::collections::btree_map::Entry::Occupied(entry)
                            if entry.get().result == site.result => {}
                        _ => return Err(fault("ordinary-result-contract-drift")),
                    }
                    let symbol = self
                        .module()
                        .canonical_callable_definition_symbol(&key)
                        .ok_or_else(|| fault("ordinary-definition-missing"))?;
                    if visited.insert(symbol) {
                        pending.push_back(
                            self.module()
                                .functions
                                .get(symbol)
                                .ok_or_else(|| fault("ordinary-function-missing"))?,
                        );
                    }
                }
                call_sets.insert(function.signature.name.as_str(), sites);
            }
        }
        let root_result = match script_result {
            Some(result) => result,
            None => {
                let retained = handoff.root_result(self.module())?
                    .ok_or_else(|| fault("root-result-missing"))?;
                super::super::compiled_entry_contract::root_result_category(retained)?
            }
        };
        let mut names = BTreeSet::new();
        let mut functions = Vec::with_capacity(births.len() + ordinary_sites.len() + 1);
        names.insert(root.signature.name.as_str());
        functions.push(issue_function_with_module(
            Some(self.module()),
            root,
            PublishedLifecyclePhysicalFunctionRoleV1::Root {
                result: root_result,
            },
            call_sets
                .get(root.signature.name.as_str())
                .map(Vec::as_slice)
                .unwrap_or(&[]),
            Some(self),
            gaps.as_mut().map(|gaps| &mut **gaps),
        )?);
        let mut ordinary_results: std::collections::BTreeMap<_, _> = ordinary_sites
            .iter()
            .map(|(key, site)| (key.clone(), site.result))
            .collect();
        for (key, result) in &participants {
            match ordinary_results.entry(key.clone()) {
                std::collections::btree_map::Entry::Vacant(entry) => {
                    entry.insert(*result);
                }
                std::collections::btree_map::Entry::Occupied(entry) if entry.get() == result => {}
                _ => return Err(fault("ordinary-participant-result-drift")),
            }
        }
        for key in self.dynamic_provider_keys_v1() {
            if ordinary_results.insert(key.clone(), InvokeCallResultKind::I64)
                .is_some_and(|prior| prior != InvokeCallResultKind::I64) {
                return Err(fault("dynamic-dispatch-result-conflict"));
            }
        }
        for (key, result) in &ordinary_results {
            let symbol = self
                .module()
                .canonical_callable_definition_symbol(key)
                .ok_or_else(|| fault("ordinary-definition-missing"))?;
            let function = self
                .module()
                .functions
                .get(symbol)
                .ok_or_else(|| fault("ordinary-function-missing"))?;
            let mut read_result = None;
            let object_returns = match result {
                InvokeCallResultKind::Handle | InvokeCallResultKind::NullableHandle => Some(self.retained_root_source()
                    .ok_or_else(|| fault("owned-result/source-missing"))?
                    .owned_object_return_projections_v1(self.module(),
                        handoff.callables().ok_or_else(|| fault("owned-result/completed-missing"))?, key, *result,
                        handoff.birth_actuals().ok_or_else(|| fault("owned-result/birth-actuals-missing"))?)?.into_boxed_slice()),
                InvokeCallResultKind::MixedHandle { .. } => Some(self.retained_root_source()
                    .ok_or_else(|| fault("mixed-result/source-missing"))?
                    .mixed_return_projections_v1(self.module(), key)?.into_boxed_slice()),
                InvokeCallResultKind::BorrowedNullableHandle { .. } => {
                    let (returns, declaration) = self.retained_root_source()
                        .ok_or_else(|| fault("borrowed-result/source-missing"))?
                        .borrowed_nullable_return_projections_v1(self.module(), key)?;
                    read_result = declaration;
                    Some(returns.into_boxed_slice())
                },
                _ => None,
            };
            let has_receiver = key.namespace() == SameModuleCallableNamespaceV1::InstanceBoxMethod;
            let expected_arity = key.arity() as usize + usize::from(has_receiver);
            if let Some(site) = ordinary_sites.get(key) {
                let receiver = ordinary_call_receiver(&site.call.callee)?;
                if site.call.args.len() != key.arity() as usize
                    || receiver.is_some() != has_receiver
                {
                    return Err(format!("{} key={key:?} result={result:?} call_arity={} expected_call_arity={} receiver={receiver:?} expected_receiver={has_receiver}",
                        fault("ordinary-membership-drift"), site.call.args.len(), key.arity()));
                }
            }
            if function.signature.name != key.mir_symbol_projection()
                || function.signature.params.len() != expected_arity
                || !matches!(
                    (*result, &function.signature.return_type),
                    (InvokeCallResultKind::Unit, crate::mir::MirType::Void)
                        | (InvokeCallResultKind::I64, crate::mir::MirType::Integer)
                        | (InvokeCallResultKind::Bool, crate::mir::MirType::Bool)
                        | (InvokeCallResultKind::OwnedString, crate::mir::MirType::String)
                        | (InvokeCallResultKind::NullableText, crate::mir::MirType::String | crate::mir::MirType::Unknown)
                        | (InvokeCallResultKind::OwnedDynamicCarrier, crate::mir::MirType::DynamicCarrier | crate::mir::MirType::Unknown)
                        | (
                            InvokeCallResultKind::Map
                                | InvokeCallResultKind::Handle
                                | InvokeCallResultKind::NullableHandle
                                | InvokeCallResultKind::MixedHandle { .. }
                                | InvokeCallResultKind::BorrowedNullableHandle { .. },
                            crate::mir::MirType::Box(_) | crate::mir::MirType::Unknown,
                        )
                )
                || !names.insert(symbol)
            {
                return Err(format!("{} key={key:?} result={result:?} symbol={symbol} signature={:?} values={:?} expected_arity={expected_arity} duplicate={}",
                    fault("ordinary-membership-drift"), function.signature, function.params, names.contains(symbol)));
            }
            if matches!(result, InvokeCallResultKind::BorrowedNullableHandle { access: crate::mir::instruction::BorrowedResultAccessV1::ReadOnly, .. }) != read_result.is_some() {
                return Err(fault("borrowed-result/read-access-drift"));
            }
            let receiver_object = object_identity::ordinary_receiver_object(self.module(), key)?;
            let role = match result {
                InvokeCallResultKind::BorrowedNullableHandle { support, access } =>
                    PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryBorrowedNullableHandle {
                        key: key.clone(), receiver_object, support: *support, access: *access, read_result,
                        returns: object_returns.expect("same result branch projected original Returns"),
                    },
                InvokeCallResultKind::MixedHandle { formal_ordinal } =>
                    PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryMixedHandle {
                        key: key.clone(), receiver_object, formal_ordinal: *formal_ordinal,
                        returns: object_returns.expect("same result branch projected original Returns"),
                    },
                InvokeCallResultKind::OwnedString => PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryText {
                    key: key.clone(), receiver_object,
                },
                InvokeCallResultKind::NullableText => PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryNullableText {
                    key: key.clone(), receiver_object,
                },
                InvokeCallResultKind::OwnedDynamicCarrier => {
                    handoff.callables()
                        .and_then(|callables| callables.completed_result(
                            &crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(key.clone())))
                        .filter(|row| row.has_owned_dynamic_result_v1())
                        .ok_or_else(|| fault("dynamic-result/completed-source-missing"))?;
                    PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryDynamicCarrier {
                        key: key.clone(), receiver_object,
                    }
                }
                InvokeCallResultKind::I64 => {
                    PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryI64 {
                        key: key.clone(),
                        receiver_object,
                    }
                }
                InvokeCallResultKind::Bool => {
                    PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryBool {
                        key: key.clone(),
                        receiver_object,
                    }
                }
                InvokeCallResultKind::Map => {
                    PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryMap {
                        key: key.clone(),
                        receiver_object,
                    }
                }
                InvokeCallResultKind::Handle => {
                    PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryHandle {
                        key: key.clone(),
                        receiver_object,
                        returns: object_returns.expect("same result branch projected original Returns"),
                    }
                }
                InvokeCallResultKind::NullableHandle => {
                    PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryNullableHandle {
                        key: key.clone(),
                        receiver_object,
                        returns: object_returns.expect("same result branch projected original Returns"),
                    }
                }
                InvokeCallResultKind::Unit => PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryUnit {
                    key: key.clone(), receiver_object,
                },
            };
            functions.push(issue_function_with_module(
                Some(self.module()),
                function,
                role,
                call_sets.get(symbol).map(Vec::as_slice).unwrap_or(&[]),
                Some(self),
                gaps.as_mut().map(|gaps| &mut **gaps),
            )?);
        }
        for birth in births {
            let key = birth.target();
            if key.namespace() != SameModuleCallableNamespaceV1::BirthConstructor {
                return Err(fault("birth-namespace"));
            }
            let symbol = self
                .module()
                .canonical_callable_definition_symbol(key)
                .ok_or_else(|| fault("birth-definition-missing"))?;
            let function = self
                .module()
                .functions
                .get(symbol)
                .ok_or_else(|| fault("birth-function-missing"))?;
            if function.signature.name != key.mir_symbol_projection()
                || function.params.len() != birth.abi().physical_arity()
                || !names.insert(symbol)
            {
                return Err(fault("birth-membership-drift"));
            }
            functions.push(issue_function_with_module(
                Some(self.module()),
                function,
                PublishedLifecyclePhysicalFunctionRoleV1::BirthUnit { abi: birth.clone() },
                call_sets.get(symbol).map(Vec::as_slice).unwrap_or(&[]),
                Some(self),
                gaps.as_mut().map(|gaps| &mut **gaps),
            )?);
        }
        let program = PublishedLifecyclePhysicalProgramV1 {
            functions: functions.into_boxed_slice(),
            handoff,
            dispatch: self.program_dispatch.clone(),
        };
        self.verify_counted_publication(&program)?;
        Ok(program)
    }

    /// The strict final Verify of this exact module and handoff proves every
    /// counted function and names its defects; publication reads it once.
    /// It only checks that each proved function is published under the owner
    /// it was proved with, and walks no Home again.
    fn verify_counted_publication(
        &self,
        program: &PublishedLifecyclePhysicalProgramV1<'_>,
    ) -> Result<(), String> {
        use super::PublishedLifecyclePhysicalFunctionRoleV1 as Role;
        use crate::mir::ownership_ssa::{contains_counted_box_v1, counted_function_owner};
        let module = self.module();
        let mut functions = module.functions.values().filter(|function| contains_counted_box_v1(function)).peekable();
        if functions.peek().is_none() {
            return Ok(());
        }
        let handoff = program.handoff();
        let source = handoff.root_source().ok_or_else(|| fault("counted-source-missing"))?;
        // A view built by artifact selection already holds this proof for this
        // module and handoff; a direct entry asks the same Verify of its input.
        if !self.final_verified_under(handoff) {
            crate::mir::MirVerifier::new_strict().verify_module_with_finalized_root(module, Some(handoff))
                .map_err(|errors| errors.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))?;
        }
        for function in functions {
            let physical = program.functions().iter().find(|row| std::ptr::eq(row.function(), function))
                .ok_or_else(|| fault("counted-function-unpublished"))?;
            let owner = match physical.role() {
                Role::Root { .. } => Some(source.owner()),
                role @ (Role::OrdinaryI64 { .. } | Role::OrdinaryBool { .. } | Role::OrdinaryUnit { .. }) =>
                    role.ordinary_target().and_then(|key| handoff.callables()?.owner_for_canonical_key(key)),
                _ => None,
            }.ok_or_else(|| fault("counted-owner-unavailable"))?;
            if counted_function_owner(function, module, handoff).ok() != Some(owner) {
                return Err(fault("counted-owner-unavailable"));
            }
        }
        Ok(())
    }
}
