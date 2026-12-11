//! A checked Text-key store on a live named-local Map.
//!
//! The store is one more entry of the same `MapHomeFlow` row that constructed
//! the Map, so the Map keeps one owner. Only the entry source is recorded here:
//! the Homes live at the statement (for the Fault cleanup order) and the entry
//! itself. No physical operation, ordinal or runtime policy is issued.
use super::*;
use crate::mir::core_method_result_kind::{
    lookup_core_method_result_row_v2, CoreMethodSemanticLawV2,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MapLocalStoreV1 {
    statement: SourceStmtSiteV1,
    call: OwnedExprSiteV1,
    source: std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1>,
    support: LiveHomeV1,
    entry: MapHomeEntry,
    homes: Box<[LiveHomeV1]>,
}

impl MapLocalStoreV1 {
    pub(crate) fn call(&self) -> &OwnedExprSiteV1 {
        &self.call
    }
    /// The original receiver read and the Map local it names.
    pub(crate) fn receiver(&self) -> (&SourceExprSiteV1, BindingRefV1) {
        (self.source.receiver_site(), self.support.binding())
    }
    pub(crate) fn source(&self) -> &std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1> {
        &self.source
    }
    pub(crate) fn support(&self) -> &LiveHomeV1 {
        &self.support
    }
    pub(crate) fn entry(&self) -> &MapHomeEntry {
        &self.entry
    }
    /// Homes live at the statement in acquisition order, the Map included.
    pub(crate) fn homes(&self) -> &[LiveHomeV1] {
        &self.homes
    }
}

impl MapHomeFlow {
    /// Constructor entries first, then each later store in source order.
    pub(crate) fn all_entries(&self) -> impl Iterator<Item = &MapHomeEntry> + '_ {
        self.entries
            .iter()
            .chain(self.stores.iter().map(MapLocalStoreV1::entry))
    }
    pub(crate) fn stores(&self) -> &[MapLocalStoreV1] {
        &self.stores
    }
}

/// The row's law, not the spelling, decides that this call replaces or inserts
/// one Text-keyed entry. Anything else stays uncovered for the caller.
pub(in crate::mir::resolved_semantics::home_new_prefix) fn observe_local_store_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    statement: &crate::mir::compiler::located::LocatedStmtV1<'_>,
    locals: &PrefixLocalFlow<'_>,
    homes: &HomesV1,
    maps: &mut Vec<MapHomeObservation>,
) -> bool {
    if !matches!(statement.node(), ASTNode::MethodCall { .. }) {
        return false;
    }
    let site = SourceExprSiteV1::from_node(statement.site().node().clone());
    let Some(row) = input.function().method_call_source_v1(&site) else {
        return false;
    };
    let ResolvedMethodCallReceiverSourceV1::Lexical(ResolvedLexicalRefV1::Local(binding)) =
        row.receiver()
    else {
        return false;
    };
    let Some(contract) = lookup_core_method_result_row_v2("MapBox", row.selector(), row.arity())
    else {
        return false;
    };
    if row.owner() != input.owner()
        || !contract.semantic_law.iter().any(|(arity, law)| {
            *arity == row.arity() && *law == CoreMethodSemanticLawV2::MapTextSetReplaceOrInsert
        })
        || !locals.is_map_local(binding)
    {
        return false;
    }
    let [key, value] = row.arguments() else {
        return false;
    };
    let Some(ResolvedLiteralSourceV1::String(key)) =
        input.function().expression_source().literal(key.site())
    else {
        return false;
    };
    let live = homes.clone().into_boxed_slice();
    let Some(support) = live.iter().find(|home| home.binding() == binding).cloned() else {
        return false;
    };
    let lender = match input.function().variable_ref(value.site()) {
        Some(ResolvedLexicalRefV1::Local(lender)) if lender != binding =>
            locals.prepare_map_store_share_v1(lender, homes, maps),
        _ => None,
    };
    let ownership = if let Some(lender) = lender {
        MapEntryOwnership::CountedShare(lender)
    } else {
        let Some(source) = map_value_leaf(input, locals, value.site())
            .filter(|source| source.scalar_kind() == Some(SourceScalarKind::Integer))
        else {
            return false;
        };
        MapEntryOwnership::Value(source)
    };
    let flow = locals.map_origin(binding).and_then(|origin| {
        maps.iter_mut().find_map(|observation| match observation {
            MapHomeObservation::Complete(flow) if flow.site() == origin => Some(flow),
            _ => None,
        })
    });
    if flow.is_none() && !(locals.is_counted_slot_map_v1(binding)
        && matches!(&support, LiveHomeV1::Acquired { .. })) {
        return false;
    }
    // The source constructor can establish which earlier entry was displaced.
    // A Map from a slot uses the checked runtime Outcome for that decision.
    let displaced = flow.as_ref().and_then(|flow| flow.all_entries()
        .filter(|entry| entry.key == *key)
        .last()
        .map(|entry| entry.site.clone()));
    let store = MapLocalStoreV1 {
        statement: statement.site().clone(),
        call: OwnedExprSiteV1::new(input.owner(), site),
        source: std::sync::Arc::clone(row),
        support,
        entry: MapHomeEntry {
            site: value.site().clone(),
            key: key.clone(),
            ownership,
            replaced_at: None,
            displaced,
        },
        homes: live,
    };
    if store.entry().counted_share().is_some() {
        locals.record_source_loop_map_store_v1(statement.site(), &store);
    }
    if let Some(flow) = flow {
        flow.stores.push(store);
    } else {
        maps.push(MapHomeObservation::SlotMapStore(store));
    }
    true
}

/// A key with a consistent counted payload class may be absent on some paths.
/// Presence and the actual stored type are checked at the Get itself.
pub(in crate::mir::resolved_semantics::home_new_prefix) fn observe_counted_child_read_v1(
    input: ResolvedFunctionLoweringInputV1<'_>,
    site: &OwnedExprSiteV1,
    locals: &PrefixLocalFlow<'_>,
    homes: &HomesV1,
    maps: &[MapHomeObservation],
) -> Option<super::super::CountedMapSlotReadV1> {
    let call = input.function().method_call_source_v1(site.site())?;
    let ResolvedMethodCallReceiverSourceV1::Lexical(ResolvedLexicalRefV1::Local(binding)) =
        call.receiver() else { return None; };
    let contract = lookup_core_method_result_row_v2("MapBox", call.selector(), call.arity())?;
    if call.owner() != input.owner() || !contract.semantic_law.iter().any(|(arity, law)|
        *arity == call.arity() && *law == CoreMethodSemanticLawV2::MapTextGetPresentOrFault)
    {
        return None;
    }
    let argument = call.arguments().first()?;
    let ResolvedLiteralSourceV1::String(key) = input.function().expression_source().literal(argument.site())?
        else { return None; };
    let holder = homes.iter().find(|home| home.is_stable_binding(binding))?.clone();
    let origin = locals.map_origin(binding);
    let mut entries = maps.iter().flat_map(|row| match row {
        MapHomeObservation::Complete(flow) if Some(flow.site()) == origin =>
            Some((flow.entries(), flow.stores())),
        MapHomeObservation::SlotMapStore(store) if store.support() == &holder =>
            Some((&[][..], std::slice::from_ref(store))),
        _ => None,
    }).flat_map(|(entries, stores)| entries.iter().chain(stores.iter().map(MapLocalStoreV1::entry)))
        .filter(|entry| entry.key() == key.as_ref());
    if entries.next()?.counted_share().is_none() || entries.any(|row| row.counted_share().is_none()) {
        return None;
    }
    Some(super::super::CountedMapSlotReadV1::Map {
        holder, receiver: call.receiver_site().clone(), key: key.clone(),
    })
}
