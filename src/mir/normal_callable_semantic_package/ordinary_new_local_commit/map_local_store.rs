//! Physical progress of the stores a named-local Map receives after its
//! construction, and the Map value a later checked read names. A store is an entry of the Map's own `MapHomeFlow` row, so its
//! emitted blocks join that same Map progress row; no second ledger exists.
use super::map::{map_cleanup, map_entry_install_v1, MapLocalProgress, MapProgress};
use crate::mir::instruction::MapInvokeOperation as Map;
use super::*;
use std::collections::BTreeSet;
use crate::mir::resolved_semantics::home_new_prefix::{MapHomeObservation, MapLocalStoreV1};

impl OrdinaryNewClaimLedgerV1 {
    /// The sealed store at this exact call site and the site of the Map row
    /// that owns it, if any.
    pub(crate) fn map_local_store_at_v1(
        &self,
        site: &OwnedExprSiteV1,
    ) -> Result<Option<(MapLocalStoreV1, OwnedExprSiteV1)>, String> {
        let Some(flow) = self
            .completion_for_owner(site.owner())
            .and_then(|completion| completion.cleanup().root_flow())
        else {
            return Ok(None);
        };
        let mut found = None;
        use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
        for observation in flow.maps() {
            let (stores, acquisition) = match observation {
                MapHomeObservation::Complete(map) => (map.stores(), map.site()),
                MapHomeObservation::SlotMapStore(store) if store.call() == site => {
                    let LiveHomeV1::Acquired { site, .. } = store.support() else {
                        return Err(freeze("map-store-slot-acquisition"));
                    };
                    (std::slice::from_ref(store), site)
                }
                _ => continue,
            };
            for store in stores.iter().filter(|store| store.call() == site) {
                if found.replace((store.clone(), acquisition.clone())).is_some() {
                    return Err(freeze("map-store-duplicate"));
                }
            }
        }
        Ok(found)
    }

    pub(crate) fn map_value_at_home_v1(
        &self, home: &crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1,
    ) -> Option<ValueId> {
        let rows = self.local_commits.borrow();
        map_receiver_value(installed_source_home(&rows, home).ok()?, home.binding())
    }

    pub(crate) fn record_map_local_store_v1(
        &self,
        map_site: &OwnedExprSiteV1,
        store: &MapLocalStoreV1,
        blocks: Vec<(BasicBlockId, MirInstruction)>,
    ) -> Result<(), String> {
        let mut rows = self.local_commits.borrow_mut();
        let (bindings, stores) = match rows.get_mut(map_site) {
            Some(LocalCommitV1::Map(row)) => match &mut row.progress {
                MapProgress::Emitted { bindings, detail: stores, .. } => (bindings, stores),
                _ => return Err(freeze("map-store-record-state")),
            },
            Some(LocalCommitV1::Counted(row)) if row.effect.object == crate::mir::instruction::CountedBoxTargetV1::Map =>
                (&mut row.bindings, &mut row.map_store_ranges),
            _ => return Err(freeze("map-store-record-without-map")),
        };
        if blocks.is_empty() || stores.contains_key(store.call()) {
            return Err(freeze("map-store-record-state"));
        }
        let start = bindings.len();
        bindings.extend(blocks);
        stores.insert(store.call().clone(), start..bindings.len());
        Ok(())
    }

    pub(in crate::mir::normal_callable_semantic_package) fn map_local_store_writes_v1(
        &self, site: &OwnedExprSiteV1,
    ) -> Result<Vec<(BasicBlockId, MirInstruction)>, String> {
        let (_, map_site) = self.map_local_store_at_v1(site)?
            .ok_or_else(|| freeze("map-store-unissued"))?;
        let rows = self.local_commits.borrow();
        let writes = match rows.get(&map_site) {
            Some(LocalCommitV1::Map(row)) => match &row.progress {
                MapProgress::Emitted { bindings, detail: stores, .. } => stores.get(site)
                    .and_then(|range| bindings.get(range.clone())),
                _ => None,
            },
            Some(LocalCommitV1::Counted(row)) => row.map_store_ranges.get(site)
                .and_then(|range| row.bindings.get(range.clone())),
            _ => None,
        };
        writes.map(<[_]>::to_vec).ok_or_else(|| freeze("map-store-receipt-missing"))
    }

    /// The Map value a checked `get` expression reads: the original receiver
    /// read must name the local's own constructing emission, nothing else.
    pub(crate) fn local_core_receiver_read_v1(
        &self,
        core: &crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1,
        read: &crate::mir::builder::ExactLexicalReadV1,
    ) -> Result<ValueId, String> {
        let binding = core
            .local_receiver_v1()
            .ok_or_else(|| freeze("map-read-receiver-source"))?;
        let site = core.source().source().receiver_site();
        let value = read
            .value_for(core.source().source().owner(), site.node(), binding)
            .map_err(|error| error.to_string())?;
        if let Some(holder) = core.local_array_v1() {
            return if self.live_named_array_holder_value_v1(holder)? == value {
                Ok(value)
            } else {
                Err(freeze("array-read-receiver-drift"))
            };
        }
        let rows = self.local_commits.borrow();
        let mut maps = rows.values().filter_map(|row| map_receiver_value(row, binding))
            .filter(|emitted| *emitted == value);
        match (maps.next(), maps.next()) {
            (Some(emitted), None) => Ok(emitted),
            _ => Err(freeze("map-read-receiver-drift")),
        }
    }
}

fn map_receiver_value(row: &LocalCommitV1, binding: BindingRefV1) -> Option<ValueId> {
    match row {
        LocalCommitV1::Map(map) if map.binding == Some(binding) => map.emitted_value(),
        LocalCommitV1::Counted(share) if share.effect.destination == binding
            && share.effect.object == crate::mir::instruction::CountedBoxTargetV1::Map => row.local(),
        _ => None,
    }
}

impl MapLocalProgress {
    /// Replay allocation and entry Faults from the Map's existing emission
    /// and its source installation cursor, including later named stores.
    pub(super) fn lend_map_fault_ends_v1(
        &self,
        ledger: &OrdinaryNewClaimLedgerV1,
        site: &OwnedExprSiteV1,
        function: &MirFunction,
        projection: &super::physical_boundary::FinishedBindings,
        originals: &mut Vec<(BasicBlockId, MirInstruction)>,
    ) -> Result<(), String> {
        let covered = ledger.validate_map_emission(site, function, Some(projection))?;
        super::root_cleanup_graph::ordered_paths::lend_recorded_text_ends_v1(
            projection, self.emitted_bindings(), &covered, originals,
        )
    }

}

impl OrdinaryNewClaimLedgerV1 {
    pub(super) fn validate_map_construction_faults(
        &self, site: &OwnedExprSiteV1, map: ValueId,
        construction: &[(BasicBlockId, MirInstruction)], function: &MirFunction,
        projection: Option<&super::physical_boundary::FinishedBindings>,
    ) -> Result<BTreeSet<BasicBlockId>, String> {
        let flow = self.map_flow(site)?;
        let mut allocation = construction.iter().filter_map(|(block, instruction)| {
            let MirInstruction::Invoke { operation: InvokeOperation::Map(Map::New { placement }),
                normal_landing, fault_landing, fault_frame } = instruction else { return None; };
            (*placement == flow.placement() && construction.iter().any(|(id, instruction)| {
                id == normal_landing
                    && matches!(instruction, MirInstruction::InvokeNormalResult { invoke_block, dst }
                        if invoke_block == block && *dst == map)
            })).then_some((*block, (*fault_landing, *fault_frame)))
        });
        let ingress = allocation.next().ok_or_else(|| freeze("map-emission-binding-drift"))?;
        if allocation.next().is_some() { return Err(freeze("map-emission-binding-drift")); }

        let fault_exit = BodyFaultPath::projected(self, function, site.owner(), projection)?;
        let check = |(origin, fault), expected: &[HomeCleanupActionV1], private_steps, group| {
            check_map_fault(function, projection, (origin, fault), expected, private_steps, group, &fault_exit)
        };
        let mut covered = check(ingress, &self.map_outer_operations(site, 0)?, 0, None)?;
        let release = map_cleanup(flow.placement(), map);
        for (index, MapEntryFaults { key, install, end }) in map_entry_faults(construction, flow.entries().len())?.into_iter().enumerate() {
            // Prepare and Install are two inlets into the same uncommitted entry.
            let mut before = vec![release.clone()];
            before.extend(self.map_outer_operations(site, index)?);
            covered.extend(check(key, &before, 1, Some(key.0))?);
            covered.extend(check(install, &before, 1, Some(key.0))?);
            let mut after = vec![release.clone()];
            after.extend(self.map_outer_operations(site, index + 1)?);
            covered.extend(check(end, &after, 1, None)?);
        }
        Ok(covered)
    }
}

fn check_map_fault(
    function: &MirFunction, projection: Option<&super::physical_boundary::FinishedBindings>,
    (origin, (fault, frame)): MapFaultInlet,
    expected: &[HomeCleanupActionV1], private_steps: usize, group: Option<BasicBlockId>,
    path: &BodyFaultPath<'_>,
) -> Result<BTreeSet<BasicBlockId>, String> {
    use super::root_cleanup_graph::ordered_paths::pending_operations;
    let block = |id| match projection {
        Some(projection) => projection.destination(id).ok_or_else(|| freeze("map-emission-binding-drift")),
        None => Ok(id),
    };
    let path = path.from_invoke(block(origin)?)
        .with_private_group(group.map(block).transpose()?).with_private_steps(private_steps);
    pending_operations(function, block(fault)?, expected, Some(frame), &path)
}

impl OrdinaryNewClaimLedgerV1 {
    pub(super) fn validate_map_store_v1(
        &self,
        store: &MapLocalStoreV1,
        group: &[(BasicBlockId, MirInstruction)],
        function: &MirFunction,
        projection: Option<&super::physical_boundary::FinishedBindings>,
    ) -> Result<std::collections::BTreeSet<BasicBlockId>, String> {
        use crate::mir::instruction::{CountedBoxInvokeOperation as Counted, CountedBoxTargetV1};
        let receiver = self.map_value_at_home_v1(store.support())
            .ok_or_else(|| freeze("map-store-map-not-emitted"))?;
        self.validate_map_installations_v1(std::iter::once((store.entry(), receiver)), group)?;
        let MapEntryFaults { key: key_fault, install: install_fault, end: end_fault } = map_entry_faults(group, 1)?[0];
        let homes = self.prior_home_unwind_for(store.homes())?;
        let fault_exit = BodyFaultPath::projected(self, function, store.call().owner(), projection)?;
        let check = |aperture, expected: &[HomeCleanupActionV1], private_steps, group| {
            check_map_fault(function, projection, aperture, expected, private_steps, group, &fault_exit)
        };

        let mut retains = group.iter().filter_map(|(block, row)| {
            let MirInstruction::Invoke { operation, normal_landing, fault_landing, fault_frame } = row else { return None; };
            let InvokeOperation::CountedBox(operation) = operation else { return None; };
            let Counted::Retain { object, value, nullable } = operation else { return None; };
            Some((*block, *object, *value, *nullable, *normal_landing, (*fault_landing, *fault_frame)))
        });
        let mut covered = std::collections::BTreeSet::new();
        let mut before = Vec::new();
        if let Some(lender) = store.entry().counted_share() {
            let source = self.map_value_at_home_v1(lender).ok_or_else(|| freeze("map-install-counted-lender"))?;
            let share = group.iter().find_map(|(_, row)| match row {
                MirInstruction::Invoke { operation: InvokeOperation::Map(Map::InstallCounted { value, .. }), .. } => Some(*value),
                _ => None,
            }).ok_or_else(|| freeze("map-install-counted-origin"))?;
            let Some((block, CountedBoxTargetV1::Map, value, false, normal, fault)) = retains.next()
                else { return Err(freeze("map-install-counted-origin")); };
            if value != share || normal != key_fault.0 || !group.iter().any(|(id, row)| {
                *id == block && matches!(row, MirInstruction::Copy { dst, src } if *dst == share && *src == source)
            }) {
                return Err(freeze("map-install-counted-origin"));
            }
            covered.extend(check((block, fault), &homes, 0, None)?);
            before.push(InvokeOperation::CountedBox(
                Counted::release_share(CountedBoxTargetV1::Map, share, false),
            ).into());
        }
        if retains.next().is_some() {
            return Err(freeze("map-install-counted-origin"));
        }
        let private_steps = before.len();
        before.extend_from_slice(&homes);
        covered.extend(check(key_fault, &before, private_steps, Some(key_fault.0))?);
        covered.extend(check(install_fault, &before, private_steps, Some(key_fault.0))?);
        covered.extend(check(end_fault, &homes, 0, None)?);
        Ok(covered)
    }
}

type MapFaultInlet = (BasicBlockId, (BasicBlockId, ValueId));

#[derive(Clone, Copy)]
struct MapEntryFaults {
    key: MapFaultInlet,
    install: MapFaultInlet,
    end: MapFaultInlet,
}

fn map_entry_faults(
    bindings: &[(BasicBlockId, MirInstruction)],
    count: usize,
) -> Result<Vec<MapEntryFaults>, String> {
    let mut phases = bindings.iter().filter_map(|(block, instruction)| match instruction {
        MirInstruction::Invoke { operation: InvokeOperation::Map(operation), fault_landing, fault_frame, .. } => {
            let phase = match operation {
                Map::PrepareKey { .. } => 0,
                Map::EndOutcome { .. } => 2,
                op if map_entry_install_v1(op).is_some() => 1,
                _ => return None,
            };
            Some((phase, (*block, (*fault_landing, *fault_frame))))
        }
        _ => None,
    });
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        let (Some((0, key)), Some((1, install)), Some((2, end))) =
            (phases.next(), phases.next(), phases.next()) else { return Err(freeze("map-install-count")) };
        entries.push(MapEntryFaults { key, install, end });
    }
    if phases.next().is_some() { return Err(freeze("map-install-count")); }
    Ok(entries)
}

#[cfg(test)]
pub(super) fn stored_map_checks_the_original_holder_and_the_counted_acquisition(
    check_lexical: impl FnOnce(&OrdinaryNewClaimLedgerV1, &MirFunction, &super::physical_boundary::FinishedBindings) -> Result<(), String>,
) {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"), "/apps/tests/corpus/counted-map-residence/shared-scopes.hako",
    ));
    let (completed, ledger) =
        crate::mir::builder::lexical_call_projection_document_completion_fixture(source);
    let (key, module, same, keys, cohort) = completed.document_preflight_parts_for_test(true).unwrap();
    assert!(Rc::ptr_eq(&same, &ledger));
    ledger.seal_finalized_root_birth_handoff(key, &module, &keys, cohort, Vec::new()).unwrap();
    let owner = ledger.root_owner().unwrap();
    let flow = ledger.completion_for_owner(owner).unwrap().cleanup().root_flow().unwrap();
    let store = flow.maps().iter().find_map(|observation| match observation {
        MapHomeObservation::SlotMapStore(store) => Some(store),
        _ => None,
    }).expect("a store through a counted slot");
    let receiver = ledger.map_value_at_home_v1(store.support()).unwrap();
    let other = store.homes().iter().filter_map(|home| ledger.map_value_at_home_v1(home))
        .find(|value| *value != receiver).expect("a second live Map");
    let mut group = ledger.map_local_store_writes_v1(store.call()).unwrap();
    let install = group.iter().position(|(_, row)| matches!(row, MirInstruction::Invoke {
        operation: InvokeOperation::Map(Map::InstallValue { .. }), ..
    })).expect("the scalar store");
    let change_map = |instruction: &mut MirInstruction| {
        let MirInstruction::Invoke {
            operation: InvokeOperation::Map(Map::InstallValue { map, .. }), ..
        } = instruction else { panic!("a scalar Map install"); };
        *map = other;
    };
    ledger.with_finished_projection(owner, |symbol, projection| {
        let function = module.get_function(symbol).unwrap();
        ledger.validate_new_emissions(owner, function, Some(projection))?;
        check_lexical(&ledger, function, projection)?;
        let (install_block, _) = projection.required_effect_binding(function, &group[install])?;
        change_map(&mut group[install].1);
        let mut changed = function.clone();
        change_map(changed.blocks.get_mut(&install_block).unwrap().terminator.as_mut().unwrap());
        let error = ledger.validate_map_store_v1(store, &group, &changed, Some(projection)).unwrap_err();
        assert!(error.contains("map-install-source-drift"), "{error}");

        let crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1::Acquired { site, .. } =
            store.support() else { panic!("a local slot acquisition"); };
        let Some(LocalCommitV1::Counted(binding)) = ledger.local_commits.borrow_mut().remove(site)
            else { panic!("a recorded acquisition"); };
        let (retain_block, retain) = projection.required_effect_binding(function, binding.retain()?)?;
        let MirInstruction::Invoke { normal_landing, .. } = retain else { panic!("a Retain"); };
        let mut changed = function.clone();
        changed.blocks.get_mut(&retain_block).unwrap().set_terminator(MirInstruction::Jump {
            target: normal_landing, edge_args: None,
        });
        changed.update_cfg();
        let error = ledger.validate_new_emissions(owner, &changed, Some(projection)).unwrap_err();
        assert!(error.contains("counted-binding/source-missing"), "{error}");
        Ok(())
    }).unwrap();
}
