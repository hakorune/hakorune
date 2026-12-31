//! Final root handoff after source and physical validation are complete.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[path = "finalized_root_handoff/preflight.rs"]
mod preflight;

#[cfg(test)]
#[path = "finalized_root_handoff/preflight_tests.rs"]
mod preflight_tests;

impl OrdinaryNewClaimLedgerV1 {
    /// The Birth take table of the finished commits, issued once from the
    /// same Birth relations the final handoff seals: per canonical Birth
    /// target, the formals that take an object share at its Normal edge.
    /// `None` (not collected) when a Birth has not been checked at its
    /// emitted site or its relations disagree; never an invented empty table.
    pub(crate) fn finished_birth_takes_v1(
        &self,
    ) -> Option<BTreeMap<CanonicalSameModuleCallableKeyV1, BTreeSet<u32>>> {
        let mut takes = BTreeMap::new();
        let mut issue = |relation: &super::super::birth_abi_handoff::BirthAbiHandoffV1| -> Option<()> {
            let ordinals = (0..relation.parameters().len() as u32)
                .filter_map(|ordinal| match relation.takes_object_formal_v1(ordinal) {
                    Ok(true) => Some(Ok(ordinal)),
                    Ok(false) => None,
                    Err(error) => Some(Err(error)),
                })
                .collect::<Result<BTreeSet<_>, _>>()
                .ok()?;
            match takes.insert(relation.target().clone(), ordinals.clone()) {
                Some(old) if old != ordinals => None,
                _ => Some(()),
            }
        };
        for (site, row) in self.local_commits.borrow().iter() {
            let Ok(relation) = local_birth_relation_v1(site, row) else { return None };
            let Some((_, relation, _, emission)) = relation else { continue };
            if !row.is_complete() || !matches!(emission, NewEmissionProgress::Emitted {
                progress: EmittedLocalProgress::Checked { .. }, .. }) {
                return None;
            }
            issue(relation)?;
        }
        for record in self.provider_births.borrow().iter() {
            if record.handoff.owner() == record.site.owner() || record.handoff.object() != record.object {
                return None;
            }
            issue(&record.handoff)?;
        }
        Some(takes)
    }

    pub(crate) fn seal_finalized_root_birth_handoff(
        self: &Rc<Self>,
        root_key: Option<String>,
        module: &crate::mir::MirModule,
        construction_keys: &BTreeSet<CanonicalSameModuleCallableKeyV1>,
        mut callables: Option<
            crate::mir::normal_callable_semantic_package::VerifiedCallableResultContractCohortV1,
        >,
        construction: crate::mir::builder::RetainedConstructionDrafts,
    ) -> Result<FinalizedRootHandoffV1, String> {
        // A component has no entry, so no root row: the same checks run over
        // the children.
        let declaration_only = root_key.is_none();
        let root = match &*self.root_validation.borrow() {
            RootNewValidation::FinishingChecked {
                owner,
                symbol,
                projection,
            } if !declaration_only => Some((*owner, symbol.clone(), Rc::clone(projection))),
            RootNewValidation::Unregistered if declaration_only => None,
            RootNewValidation::ArtifactFinalized { .. }
            | RootNewValidation::ArtifactFinalizedWithoutRoot => {
                return Err(freeze("artifact-root-already-finalized"));
            }
            _ => return Err(freeze("artifact-root-not-finished")),
        };
        let owner = match &root {
            Some((validated_owner, symbol, _)) => {
                let owner = self
                    .root_owner()
                    .ok_or_else(|| freeze("artifact-root-completion-unavailable"))?;
                if owner != *validated_owner || root_key.as_ref() != Some(symbol) {
                    return Err(freeze("artifact-root-finished-identity"));
                }
                Some(owner)
            }
            None if self.root_owner().is_none() => None,
            None => return Err(freeze("artifact-root-finished-identity")),
        };
        // Structural exclusivity replaces collision checks, not physical
        // progress. Every exit row stands on its own site: no relation may
        // satisfy, or be satisfied by, a sibling exit's evidence.
        for (exit, terminal) in self.terminal_relation.iter() {
            let Some(owner) = owner else {
                return Err(freeze("artifact-root-terminal-without-root"));
            };
            if terminal.return_site() != exit {
                return Err(freeze("artifact-root-site-drift"));
            }
            match terminal {
                TerminalRelationV1::Call(relation) => {
                    if relation.owner() != owner {
                        return Err(freeze("artifact-call-owner-drift"));
                    }
                }

                TerminalRelationV1::Unit(relation) => {
                    if relation.owner() != owner {
                        return Err(freeze("artifact-root-unit-owner-drift"));
                    }
                    let completion = self
                        .root_completion.get().and_then(|row| row.as_ref().ok())
                        .ok_or_else(|| freeze("artifact-root-completion-unavailable"))?;
                    if !completion.explicit_sites().contains(relation.return_site()) {
                        return Err(freeze("artifact-root-unit-site-drift"));
                    }
                }
                TerminalRelationV1::IntegerLiteral(relation) => {
                    if relation.owner() != owner
                        || !self
                            .terminal_scalar_literal_value
                            .borrow()
                            .contains_key(relation.return_site())
                    {
                        return Err(freeze("artifact-root-literal-unavailable"));
                    }
                }
                TerminalRelationV1::BoolLiteral(_) => {
                    return Err(freeze("artifact-root-bool-result-unsupported"));
                }

                TerminalRelationV1::Scalar(relation) => {
                    if relation.owner() != owner {
                        return Err(freeze("artifact-root-scalar-unavailable"));
                    }
                    // R2: the root's own contract is i64; a Bool exit is refused as a Bool literal is.
                    if relation.scalar_kind() != crate::mir::resolved_semantics::home_new_prefix::SourceScalarKind::Integer {
                        return Err(freeze("artifact-root-bool-result-unsupported"));
                    }
                }
                TerminalRelationV1::Value(relation) => {
                    if relation.owner() != owner {
                        return Err(freeze("artifact-root-value-owner-drift"));
                    }
                }
                TerminalRelationV1::OpaqueCall(relation) => {
                    if relation.owner() != owner {
                        return Err(freeze("artifact-root-opaque-call-owner-drift"));
                    }
                }
                TerminalRelationV1::MapGet(relation) => {
                    if relation.owner() != owner
                        || !self.terminal_map_get_return_emitted_at(owner, exit)
                    {
                        return Err(freeze("artifact-root-map-get-unavailable"));
                    }
                }
            }
        }


        let call_sites = match &root {
            Some((owner, symbol, projection)) => {
                self.preflight_finalized_root_exits(module, *owner, symbol, projection)?
            }
            None => BTreeSet::new(),
        };
        let mut keys = BTreeSet::new();
        let mut births = Vec::new();
        let mut actuals = Vec::new();
        for (site, row) in self.local_commits.borrow().iter() {
            if !row.is_complete() {
                return Err(freeze("artifact-local-commit-incomplete"));
            }
            let Some((key, relation, binding, emission)) = local_birth_relation_v1(site, row)? else {
                continue;
            };
            let key = key.clone();
            if !construction_keys.contains(&key) {
                return Err(freeze("artifact-birth-construction-missing"));
            }
            if let NewEmissionProgress::Emitted {
                result,
                arguments,
                progress: EmittedLocalProgress::Checked { .. },
                ..
            } = emission
            {
                actuals.push(FinalizedBirthActualsV1 {
                    site: site.clone(),
                    destination: binding,
                    target: key.clone(),
                    receiver: *result,
                    arguments: arguments.clone(),
                });
            }
            // RetainedUnavailable remains unavailable: never invent an empty actual.
            // Multiple exact New sites may invoke one canonical Birth
            // definition. Local emission validation above remains per site;
            // the final handoff retains each definition relation once.
            if keys.insert(key.clone()) {
                births.push(relation.clone());
            } else if !births.iter().any(|existing| existing == relation) {
                return Err(freeze("artifact-birth-abi-duplicate-drift"));
            }
        }
        let providers = self.provider_births.borrow();
        let mut checked_relations: BTreeMap<_, _> = births
            .iter()
            .map(|relation| (relation.target().clone(), relation.clone()))
            .collect();
        for record in providers.iter() {
            let relation = &record.handoff;
            let key = relation.target().clone();
            if relation.owner() == record.site.owner() {
                return Err(freeze("artifact-birth-abi-drift"));
            }
            if relation.object() != record.object {
                return Err(freeze("artifact-birth-object-drift"));
            }
            if !construction_keys.contains(&key) {
                return Err(freeze("artifact-birth-construction-missing"));
            }
            if let Some(existing) = checked_relations.get(&key) {
                if existing != relation {
                    return Err(freeze("artifact-birth-abi-duplicate-drift"));
                }
            } else {
                checked_relations.insert(key, relation.clone());
            }
        }
        // All constructors remain validated, but only a selected Birth can
        // lend its provider actuals to the published program. Source owner
        // identities define this closure; physical caller presence does not.
        let mut selected_owners: BTreeSet<_> = births.iter().map(|row| row.owner()).collect();
        loop {
            let mut changed = false;
            for record in providers.iter() {
                if selected_owners.contains(&record.site.owner()) {
                    changed |= selected_owners.insert(record.handoff.owner());
                }
            }
            if !changed {
                break;
            }
        }
        for record in providers.iter() {
            if !selected_owners.contains(&record.site.owner()) {
                continue;
            }
            let relation = &record.handoff;
            let key = relation.target().clone();
            actuals.push(FinalizedBirthActualsV1 {
                site: record.site.clone(),
                destination: None,
                target: key.clone(),
                receiver: record.receiver,
                arguments: record.arguments.clone(),
            });
            if keys.insert(key.clone()) {
                births.push(relation.clone());
            } else if !births.iter().any(|existing| existing == relation) {
                return Err(freeze("artifact-birth-abi-duplicate-drift"));
            }
        }
        self.require_sealed_condition_groups_v1()?;
        let owners: Vec<_> = self.root_local_call_bindings.borrow().keys().copied().collect();
        let mut has_lexical_local_calls = false;
        for owner in owners {
            if CallValidationContextV1::Lowering(self).with_local_call_group_tree_v2(owner, |groups| {
                Ok(groups.iter().any(|group| group.lexical_packets().next().is_some()))
            })? {
                has_lexical_local_calls = true;
                break;
            }
        }
        // The immutable frame, rather than emitted calls, keeps even a literal
        // Print in the source handoff when both packet and MIR are erased.
        let has_expression_source = self.completion_index.values()
            .filter_map(|row| row.as_ref().ok())
            .chain(self.root_completion.get().and_then(|row| row.as_ref().ok()))
            .filter_map(|completion| completion.cleanup().root_flow())
            .any(|flow| flow.expression_plans().iter().any(|plan| plan.initializer_frame().is_some() || plan.move_initializer_v1().is_some() || plan.shared_initializer_source_v1().is_some() || plan.rebind_frame().is_some() || plan.print_frame().is_some() || plan.condition_frame().is_some() || plan.field_write_frame().is_some() || !plan.source_fields().is_empty()));
        // The source loan follows verified main identity plus retained
        // source evidence — a terminal relation is only one inventory.
        // Checked birth actuals and lexical local-call rows are equally
        // real source evidence, so presence derives from their union,
        // never from the terminal map alone. An actually-empty terminal
        // map is legitimate transport data.
        // A held Array's construction is source evidence too: the physical
        // program admits it only through the retained source.
        let has_owned_arrays = self.local_commits.borrow().values()
            .any(|row| matches!(row, LocalCommitV1::OwnedArray(_)));
        // A root which Faults for its result's kind carries that with its source.
        let unsupported_end = self.root_exits.borrow().values().any(|row| matches!(row,
            super::RootHomeExitProgress::Finalized(order) | super::RootHomeExitProgress::Emitted { order, .. }
                if matches!(order.body_end_value, Some((_, _, super::BodyEndValueV1::Unsupported(_))))));
        let needs_source = has_owned_arrays || unsupported_end
            || self.main_arguments.borrow().is_some() ||
            !self.terminal_relation.is_empty()
                || !actuals.is_empty()
                || has_lexical_local_calls
                || has_expression_source
                || construction.iter().any(|(_, row)| row.has_provider_calls_v1());
        let identity = if declaration_only {
            Some(RootSourceIdentityV1::DeclarationOnly)
        } else if !needs_source {
            None
        } else if self.root_completion.get().and_then(|row| row.as_ref().ok())
            .and_then(|completion| completion.implicit_body_end())
            .is_some_and(|(body, _)| body.kind() == crate::mir::compiler::located::SourceBodyKindV1::Program)
        {
            // A Program body is the Script's, whatever declarations exist.
            Some(RootSourceIdentityV1::Script)
        } else {
            if self.app_main_catalog_key.is_none() {
                return Err(freeze("artifact-root-catalog-key-unavailable"));
            }
            Some(RootSourceIdentityV1::AppMain(
                self.app_main_identity
                    .as_ref()
                    .ok_or_else(|| freeze("artifact-root-identity-unavailable"))?
                    .clone(),
            ))
        };
        let named_rows = callables
            .as_ref()
            .map_or(&[][..], |cohort| cohort.named_array_emissions());
        for row in named_rows {
            if let crate::mir::normal_callable_semantic_package::EmittedNamedArrayRequirementV1::OwnedHolder(holder) = row {
                let project = |symbol: &str, projection: &physical_boundary::FinishedBindings| {
                    let function = module.functions.get(symbol).ok_or_else(|| freeze("owned-holder/final-function-missing"))?;
                    holder.project_final_v1(self, function, projection)
                };
                // This is preflight, before the affine finalization below.
                // The root's FinishingChecked projection was demanded above;
                // children lend their existing FinishingChecked projections.
                match &root {
                    Some((root_owner, symbol, projection)) if holder.owner() == *root_owner =>
                        project(symbol, projection)?,
                    _ => self.with_finished_child_projection(holder.owner(), project)?,
                }
            }
        }
        crate::mir::finalized_root_handoff::validate_named_array_handoff_inputs(
            module,
            callables.as_ref(),
            named_rows,
            &mut |requested, caller| {
                if Some(requested) != owner { return Ok(false); }
                match callables.as_ref() {
                    Some(cohort) => cohort.corroborates_root_array_caller_v1(self, requested, caller),
                    None => Ok(false),
                }
            },
        )?;
        if identity.is_none() && construction.iter().any(|(_, row)| row.has_provider_calls_v1()) {
            return Err(freeze("provider-call/root-source-missing"));
        }
        // All semantic, source, Birth, identity and coverage checks precede this batch.
        // No fallible input check or external callback occurs after its first move.
        let call_entries = match owner {
            Some(owner) => self.take_finalized_root_calls(owner, &call_sites)?,
            None => Default::default(),
        };
        let named_arrays = callables.as_mut().map_or_else(
            || Box::new([]) as Box<[_]>,
            |cohort| cohort.take_named_array_emissions(),
        );
        let root_source = identity.map(|identity| FinalizedRootSourceHandoffV1 {
            ledger: Rc::clone(self),
            identity,
            owner,
            terminals: self.terminal_relation.as_ref().clone(),
            call_entries,
            local_calls: std::mem::take(&mut *self.root_local_call_bindings.borrow_mut()),
            construction,
        });
        let birth_actuals = actuals.into_boxed_slice();
        *self.root_validation.borrow_mut() = match root {
            Some((owner, symbol, projection)) => RootNewValidation::ArtifactFinalized {
                owner,
                symbol,
                projection,
            },
            None => RootNewValidation::ArtifactFinalizedWithoutRoot,
        };
        Ok(FinalizedRootHandoffV1::Callable {
            named_arrays,
            callables,
            root_key,
            root_source,
            birth_actuals,
            births: births.into_boxed_slice(),
        })
    }
}

#[cfg(test)]
impl FinalizedBirthActualsV1 {
    pub(crate) fn with_argument_value_for_test(&self, ordinal: u32, value: ValueId) -> Self {
        let mut actual = self.clone();
        actual.arguments.iter_mut().find(|argument| argument.source.ordinal() == ordinal)
            .expect("original actual ordinal").payload = crate::mir::instruction::BirthArgumentV1::Value(value);
        actual
    }

    /// Corrupt only caller identity on an original zero-argument provider receipt.
    pub(crate) fn with_foreign_provider_owner_for_test(&self, owner: FunctionOwnerIdV1) -> Self {
        assert!(self.destination.is_none() && self.arguments.is_empty());
        assert_ne!(self.site.owner(), owner);
        let mut actual = self.clone();
        actual.site = OwnedExprSiteV1::new(owner, self.site.site().clone());
        actual
    }
}

impl FinalizedRootSourceHandoffV1 {
    pub(in crate::mir) fn corroborates_root_array_caller_v1(
        &self, cohort: &crate::mir::normal_callable_semantic_package::VerifiedCallableResultContractCohortV1,
        owner: FunctionOwnerIdV1, caller: &CanonicalSameModuleCallableKeyV1,
    ) -> Result<bool, String> {
        if Some(owner) != self.owner { return Ok(false); }
        let RootSourceIdentityV1::AppMain(app_main) = &self.identity else {
            return Err(freeze("owned-holder/root-source-identity"));
        };
        if !self.ledger.app_main_identity.as_ref().is_some_and(|identity| identity.same_as(app_main)) {
            return Err(freeze("owned-holder/root-source-identity"));
        }
        cohort.corroborates_root_array_caller_v1(&self.ledger, owner, caller)
    }
}

/// One local commit's Birth relation, with the owner, target and object
/// drift checks of the final handoff: its canonical key, ABI relation, local
/// destination and emission. A commit without a Birth target has none.
pub(super) fn local_birth_relation_v1<'row>(
    site: &OwnedExprSiteV1,
    row: &'row LocalCommitV1,
) -> Result<Option<(
    &'row CanonicalSameModuleCallableKeyV1,
    &'row super::super::birth_abi_handoff::BirthAbiHandoffV1,
    Option<BindingRefV1>,
    &'row NewEmissionProgress,
)>, String> {
    let (birth_target, birth_abi, object, binding, emission) = match row {
        LocalCommitV1::Ordinary(row) => (
            &row.birth_target,
            &row.birth_abi,
            row.original.object,
            Some(row.binding),
            &row.emission,
        ),
        // A return-position `new` is the same sealed Birth edge: it
        // installs no local destination, so the site owner is the
        // only owner authority.
        LocalCommitV1::Result(row) => {
            if row.site != *site {
                return Err(freeze("artifact-birth-site-drift"));
            }
            (
                &row.birth_target,
                &row.birth_abi,
                row.original.object,
                None,
                &row.emission,
            )
        }
        LocalCommitV1::Map(_) | LocalCommitV1::CallReceived(_) | LocalCommitV1::OwnedArray(_) | LocalCommitV1::TextResidence(_) | LocalCommitV1::DynamicCarrierResidence(_) | LocalCommitV1::Shared(_) | LocalCommitV1::Counted(_) | LocalCommitV1::ReboundCarrier { .. } => return Ok(None),
    };
    let Some(key) = birth_target else {
        if birth_abi.is_some() {
            return Err(freeze("artifact-birth-abi-without-target"));
        }
        return Ok(None);
    };
    let relation = birth_abi
        .as_ref()
        .ok_or_else(|| freeze("artifact-birth-abi-missing"))?;
    if relation.target() != key || relation.owner() == site.owner() {
        return Err(freeze("artifact-birth-abi-drift"));
    }
    if let Some(binding) = binding {
        if binding.owner() != site.owner() {
            return Err(freeze("artifact-birth-owner-drift"));
        }
    }
    if relation.object() != object {
        return Err(freeze("artifact-birth-object-drift"));
    }
    Ok(Some((key, relation, binding, emission)))
}
