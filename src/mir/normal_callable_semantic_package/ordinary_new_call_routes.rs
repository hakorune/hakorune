//! Which executor owns a statement-level Call, and which writer routed it.
//!
//! A site is routed to the lifecycle lane by exactly one writer; a second
//! write is a contract error. A later stage of the same lane (`continues`)
//! may name its site again without becoming a writer: the origin stays the
//! single writer. A root terminal packet may take the Invoke over from the
//! lane once; the site then stays claimed.
use crate::mir::resolved_semantics::{FunctionOwnerIdV1, OwnedExprSiteV1};
use std::collections::BTreeMap;

/// The pipeline stage that decided a Call takes the lifecycle lane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LocalRouteWriterV1 {
    UnitResult,
    LexicalInstance,
    DirectStatic,
    DirectLifecycle,
    ObjectSlot,
    StaticPacket,
}

impl LocalRouteWriterV1 {
    /// The stage whose lane this stage completes, if any.
    const fn continues(self) -> Option<Self> {
        match self {
            Self::ObjectSlot => Some(Self::LexicalInstance),
            Self::StaticPacket => Some(Self::DirectStatic),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CallRouteV1 {
    LocalLifecycle(LocalRouteWriterV1),
    RootPacket(LocalRouteWriterV1),
}

#[derive(Debug, Clone)]
pub(crate) struct CallRouteTableV1<Effects> {
    routes: BTreeMap<OwnedExprSiteV1, CallRouteV1>,
    // Prepared after routing. Handoffs change route visibility in Lower.
    pub(super) effects: BTreeMap<FunctionOwnerIdV1, Effects>,
}

impl<Effects> Default for CallRouteTableV1<Effects> {
    fn default() -> Self {
        Self { routes: BTreeMap::new(), effects: BTreeMap::new() }
    }
}

impl<Effects> CallRouteTableV1<Effects> {
    pub(crate) fn route_local(
        &mut self,
        site: OwnedExprSiteV1,
        writer: LocalRouteWriterV1,
    ) -> Result<(), String> {
        match self.routes.entry(site) {
            std::collections::btree_map::Entry::Vacant(slot) => {
                slot.insert(CallRouteV1::LocalLifecycle(writer));
                Ok(())
            }
            std::collections::btree_map::Entry::Occupied(row) if matches!(row.get(), CallRouteV1::LocalLifecycle(origin) if Some(*origin) == writer.continues()) => {
                Ok(())
            }
            std::collections::btree_map::Entry::Occupied(_) => {
                Err("[freeze:contract][call-route/routed-twice]".into())
            }
        }
    }

    /// Route every site by one writer, all or none.
    pub(crate) fn route_local_all(
        &mut self,
        sites: impl IntoIterator<Item = OwnedExprSiteV1>,
        writer: LocalRouteWriterV1,
    ) -> Result<(), String> {
        let mut routes = Self { routes: self.routes.clone(), effects: BTreeMap::new() };
        for site in sites {
            routes.route_local(site, writer)?;
        }
        self.routes = routes.routes;
        Ok(())
    }

    pub(crate) fn is_local(&self, site: &OwnedExprSiteV1) -> bool {
        matches!(self.routes.get(site), Some(CallRouteV1::LocalLifecycle(_)))
    }

    #[cfg(test)]
    pub(crate) fn local_sites_for(&self, owner: FunctionOwnerIdV1) -> Vec<OwnedExprSiteV1> {
        self.routes.iter()
            .filter(|(site, route)| site.owner() == owner && matches!(route, CallRouteV1::LocalLifecycle(_)))
            .map(|(site, _)| site.clone())
            .collect()
    }

    /// The root packet takes this site's Invoke from the lifecycle lane, once;
    /// the move stays this table's write.
    pub(crate) fn hand_to_root_packet(
        routes: &std::cell::RefCell<Self>,
        site: &OwnedExprSiteV1,
    ) -> Result<(), String> {
        let mut table = routes.borrow_mut();
        match table.routes.get(site) {
            Some(&CallRouteV1::LocalLifecycle(writer)) => {
                table.routes.insert(site.clone(), CallRouteV1::RootPacket(writer));
                Ok(())
            }
            _ => Err("[freeze:contract][call-route/root-handoff-without-local-route]".into()),
        }
    }

}

#[cfg(test)]
impl<Effects> CallRouteTableV1<Effects> {
    pub(crate) fn same_routes(&self, other: &Self) -> bool {
        self.routes == other.routes
    }

    pub(crate) fn local_sites(&self) -> impl Iterator<Item = &OwnedExprSiteV1> {
        self.routes.iter().filter(|(_, route)| matches!(route, CallRouteV1::LocalLifecycle(_))).map(|(site, _)| site)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.routes.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.routes.clear();
    }

    pub(crate) fn remove_for_test(&mut self, site: &OwnedExprSiteV1) {
        self.routes.remove(site);
    }
}

/// Insert one row at a free key. An occupied key keeps its row and refuses
/// with the caller's own diagnostic. Every co-seal writer of a once-only row
/// uses it.
pub(super) fn insert_free_v1<K: Ord, V, E>(
    rows: &mut BTreeMap<K, V>,
    key: K,
    row: V,
    occupied: impl FnOnce() -> E,
) -> Result<(), E> {
    match rows.entry(key) {
        std::collections::btree_map::Entry::Vacant(free) => {
            free.insert(row);
            Ok(())
        }
        std::collections::btree_map::Entry::Occupied(_) => Err(occupied()),
    }
}

/// One affine call row: issued pending or ready, taken once.
#[derive(Debug)]
pub(crate) enum CallSlotV1<P, R> {
    SourcePending(P),
    Ready(R),
    Taken,
}

/// The rows of one call family by exact site. Only these operations write;
/// readers borrow the rows.
#[derive(Debug)]
pub(crate) struct CallSlotTableV1<P, R> {
    slots: std::cell::RefCell<BTreeMap<OwnedExprSiteV1, CallSlotV1<P, R>>>,
}

impl<P, R> Default for CallSlotTableV1<P, R> {
    fn default() -> Self {
        Self { slots: Default::default() }
    }
}

impl<P: Clone + PartialEq, R> CallSlotTableV1<P, R> {
    pub(crate) fn slots(&self) -> std::cell::Ref<'_, BTreeMap<OwnedExprSiteV1, CallSlotV1<P, R>>> {
        self.slots.borrow()
    }

    /// Insert one issued row at a free site; an occupied site is refused.
    pub(crate) fn insert(&self, site: OwnedExprSiteV1, slot: CallSlotV1<P, R>) -> Result<(), ()> {
        insert_free_v1(&mut self.slots.borrow_mut(), site, slot, || ())
    }

    /// Prepare every pending row `belongs` selects, in site order, then
    /// publish them all once each is still held and `route` accepts the sites
    /// a preparation routes; otherwise nothing is published.
    pub(crate) fn upgrade_pending(
        &self,
        belongs: impl Fn(&P) -> bool,
        mut prepare: impl FnMut(&OwnedExprSiteV1, &P) -> Result<Option<(R, bool)>, String>,
        drift: impl FnOnce() -> String,
        route: impl FnOnce(Vec<OwnedExprSiteV1>) -> Result<(), String>,
    ) -> Result<(), String> {
        let pending: Vec<_> = self.slots.borrow().iter().filter_map(|(site, slot)| match slot {
            CallSlotV1::SourcePending(source) if belongs(source) => Some((site.clone(), source.clone())),
            _ => None,
        }).collect();
        let (mut routed, mut ready) = (Vec::new(), Vec::new());
        for (site, source) in &pending {
            if let Some((row, routes)) = prepare(site, source)? {
                if routes { routed.push(site.clone()); }
                ready.push((site.clone(), CallSlotV1::Ready(row)));
            }
        }
        let mut slots = self.slots.borrow_mut();
        if pending.iter().any(|(site, source)| {
            !matches!(slots.get(site), Some(CallSlotV1::SourcePending(held)) if held == source)
        }) {
            return Err(drift());
        }
        route(routed)?;
        slots.extend(ready);
        Ok(())
    }

    /// Take one Ready row once `check` accepts it; a pending row and a second
    /// take are refused. A site never issued takes nothing.
    pub(crate) fn take(
        &self,
        site: &OwnedExprSiteV1,
        check: impl FnOnce(&R) -> Result<(), String>,
        pending: impl FnOnce(&P) -> String,
        taken: impl FnOnce() -> String,
    ) -> Result<Option<R>, String> {
        let mut slots = self.slots.borrow_mut();
        let Some(slot) = slots.get_mut(site) else {
            return Ok(None);
        };
        match slot {
            CallSlotV1::SourcePending(source) => return Err(pending(source)),
            CallSlotV1::Ready(row) => check(row)?,
            CallSlotV1::Taken => return Err(taken()),
        }
        let CallSlotV1::Ready(row) = std::mem::replace(slot, CallSlotV1::Taken) else {
            unreachable!("ready checked before the take")
        };
        Ok(Some(row))
    }
}

#[cfg(test)]
impl<P, R> CallSlotTableV1<P, R> {
    pub(crate) fn slots_mut_for_test(
        &self,
    ) -> std::cell::RefMut<'_, BTreeMap<OwnedExprSiteV1, CallSlotV1<P, R>>> {
        self.slots.borrow_mut()
    }
}
