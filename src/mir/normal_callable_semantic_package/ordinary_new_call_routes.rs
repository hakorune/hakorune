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

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CallRouteTableV1 {
    routes: BTreeMap<OwnedExprSiteV1, CallRouteV1>,
}

impl CallRouteTableV1 {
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
        let mut routes = self.clone();
        for site in sites {
            routes.route_local(site, writer)?;
        }
        *self = routes;
        Ok(())
    }

    pub(crate) fn is_local(&self, site: &OwnedExprSiteV1) -> bool {
        matches!(self.routes.get(site), Some(CallRouteV1::LocalLifecycle(_)))
    }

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
impl CallRouteTableV1 {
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
