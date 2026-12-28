//! Physical progress of the stores a named-local Map receives after its
//! construction, and the Map value a later checked read names. A store is an entry of the Map's own `MapHomeFlow` row, so its
//! emitted blocks join that same Map progress row; no second ledger exists.
use super::map::{map_cleanup, map_entry_install_v1, MapLocalProgress, MapProgress};
use crate::mir::instruction::MapInvokeOperation as Map;
use super::*;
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

    /// Use the exact acquisition named by the source receiver.
    pub(crate) fn map_local_store_map_value_v1(
        &self,
        store: &MapLocalStoreV1,
    ) -> Result<ValueId, String> {
        self.map_value_at_home_v1(store.support())
            .ok_or_else(|| freeze("map-store-map-not-emitted"))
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

impl OrdinaryNewClaimLedgerV1 {
    /// Replay allocation and entry Faults from the Map's existing emission
    /// and its source installation cursor, including later named stores.
    pub(super) fn lend_map_fault_ends_v1(
        &self,
        site: &OwnedExprSiteV1,
        row: &MapLocalProgress,
        function: &MirFunction,
        projection: &super::physical_boundary::FinishedBindings,
        originals: &mut Vec<(BasicBlockId, MirInstruction)>,
    ) -> Result<(), String> {
        use super::root_cleanup_graph::ordered_paths::{lend_recorded_text_ends_v1, prove_recorded_fault_order_v1};
        use crate::mir::instruction::{CountedBoxInvokeOperation as Counted, CountedBoxTargetV1};
        self.validate_map_emission(site, function, Some(projection))?;
        let Some(map) = row.emitted_value() else { return Err(freeze("map-emission-incomplete")) };
        let MapProgress::Emitted { bindings, detail: stores, .. } = &row.progress else {
            return Err(freeze("map-emission-incomplete"));
        };
        let flow = self.map_flow(site)?;
        let construction_end = stores.values().map(|range| range.start).min().unwrap_or(bindings.len());
        let construction = &bindings[..construction_end];
        let mut allocation = construction.iter().filter_map(|(block, instruction)| {
            let MirInstruction::Invoke { operation: InvokeOperation::Map(Map::New { placement }),
                normal_landing, fault_landing, fault_frame } = instruction else { return None };
            (*placement == flow.placement() && construction.iter().any(|(id, instruction)| {
                id == normal_landing
                    && matches!(instruction, MirInstruction::InvokeNormalResult { invoke_block, dst }
                        if invoke_block == block && *dst == map)
            }))
                .then_some((*fault_landing, *fault_frame))
        });
        let (fault, frame) = allocation.next().ok_or_else(|| freeze("map-emission-binding-drift"))?;
        if allocation.next().is_some() { return Err(freeze("map-emission-binding-drift")); }
        let array_releases = self.planned_text_array_releases(site.owner());
        let check = |fault, frame, expected: &[HomeCleanupActionV1]| {
            prove_recorded_fault_order_v1(function, projection, fault, frame, expected, &array_releases)
        };
        let mut covered = check(fault, frame, &self.map_outer_operations(site, 0)?)?;
        let release = map_cleanup(flow.placement(), map);
        let entries = map_entry_faults(construction, flow.entries().len())?;
        for (index, entry) in entries.into_iter().enumerate() {
            for (offset, (fault, frame)) in entry.into_iter().enumerate() {
                let mut expected = vec![release.clone()];
                expected.extend(self.map_outer_operations(site, index + usize::from(offset == 2))?);
                covered.extend(check(fault, frame, &expected)?);
            }
        }
        for store in flow.stores() {
            let group = stores.get(store.call()).and_then(|range| bindings.get(range.clone()))
                .ok_or_else(|| freeze("map-store-receipt-missing"))?;
            let entry = map_entry_faults(group, 1)?[0];
            let homes = self.prior_home_unwind_for(store.homes())?;
            let mut before = Vec::new();
            if let Some(lender) = store.entry().counted_share() {
                let source = self.map_value_at_home_v1(lender).ok_or_else(|| freeze("map-install-counted-lender"))?;
                let retain = group.iter().find_map(|(_, instruction)| match instruction {
                    MirInstruction::Invoke {
                        operation: InvokeOperation::CountedBox(Counted::Retain {
                            object: CountedBoxTargetV1::Map, value, nullable: false,
                        }), fault_landing, fault_frame, ..
                    } if *value == source => Some((*fault_landing, *fault_frame)),
                    _ => None,
                }).ok_or_else(|| freeze("map-install-counted-origin"))?;
                covered.extend(check(retain.0, retain.1, &homes)?);
                let share = group.iter().find_map(|(_, instruction)| match instruction {
                    MirInstruction::Invoke { operation: InvokeOperation::Map(Map::InstallCounted { value, .. }), .. } =>
                        Some(*value),
                    _ => None,
                }).ok_or_else(|| freeze("map-install-counted-origin"))?;
                before.push(InvokeOperation::CountedBox(
                    Counted::release_share(CountedBoxTargetV1::Map, share, false),
                ).into());
            }
            before.extend_from_slice(&homes);
            for (offset, (fault, frame)) in entry.into_iter().enumerate() {
                covered.extend(check(fault, frame, if offset == 2 { &homes } else { &before })?);
            }
        }
        lend_recorded_text_ends_v1(projection, bindings, &covered, originals)
    }

}

type MapEntryFaults = [(BasicBlockId, ValueId); 3];

fn map_entry_faults(
    bindings: &[(BasicBlockId, MirInstruction)],
    count: usize,
) -> Result<Vec<MapEntryFaults>, String> {
    let mut phases = bindings.iter().filter_map(|(_, instruction)| match instruction {
        MirInstruction::Invoke { operation: InvokeOperation::Map(operation), fault_landing, fault_frame, .. } => {
            let phase = match operation {
                Map::PrepareKey { .. } => 0,
                Map::EndOutcome { .. } => 2,
                op if map_entry_install_v1(op).is_some() => 1,
                _ => return None,
            };
            Some((phase, (*fault_landing, *fault_frame)))
        }
        _ => None,
    });
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        let (Some((0, key)), Some((1, install)), Some((2, end))) =
            (phases.next(), phases.next(), phases.next()) else { return Err(freeze("map-install-count")) };
        entries.push([key, install, end]);
    }
    if phases.next().is_some() { return Err(freeze("map-install-count")); }
    Ok(entries)
}
