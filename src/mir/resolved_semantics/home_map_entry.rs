//! Sealed value and store classes of checked Map entries.
use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MapHomeEntry {
    pub(super) site: SourceExprSiteV1,
    pub(super) key: Box<str>,
    pub(super) ownership: MapEntryOwnership,
    pub(super) replaced_at: Option<usize>,
    pub(super) displaced: Option<SourceExprSiteV1>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum MapEntryOwnership {
    Value(MapValueSource),
    CountedShare(LiveHomeV1),
    TransferHome {
        acquisition: OwnedExprSiteV1,
        binding: BindingRefV1,
    },
    /// The entry value is itself a `%{...}` literal; the child's own flow row
    /// carries the construction facts. `site` on the entry is the child site.
    NestedMap,
    /// The entry value is a `[...]` literal; each `Element(ordinal)` child is
    /// classified through the shared element chain — a leaf source or a
    /// nested `[...]` literal. Element Home transfers and `%{...}` elements
    /// stay uncovered at this boundary.
    NestedArray {
        elements: Box<[ArrayElementSource]>,
    },
}
/// A sealed array-element child with its source classification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ArrayElementSource {
    pub(super) site: SourceExprSiteV1,
    pub(super) kind: ArrayElementKindV1,
}
/// Element classes admitted inside a `[...]` map entry value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ArrayElementKindV1 {
    /// A leaf source — the same classes entry values admit.
    Leaf(MapValueSource),
    /// A nested `[...]` literal; its own `Element(ordinal)` children are
    /// classified recursively. No flow row — arrays are not MapLiteral rows.
    NestedArray(Box<[ArrayElementSource]>),
    /// A nested `%{...}` literal. The child emits its own `MapHomeFlow`
    /// row, while this element keeps the exact source identity needed to
    /// follow an Array -> Map read without re-reading AST or names.
    NestedMap(OwnedExprSiteV1),
}
impl ArrayElementSource {
    pub(crate) fn site(&self) -> &SourceExprSiteV1 {
        &self.site
    }
    /// `Some` for leaf elements only; container elements return `None` and
    /// stay fail-closed at every entry-level consumer.
    pub(crate) fn value_source(&self) -> Option<&MapValueSource> {
        match &self.kind {
            ArrayElementKindV1::Leaf(value) => Some(value),
            ArrayElementKindV1::NestedArray(_) | ArrayElementKindV1::NestedMap(_) => None,
        }
    }
    /// `Some` for nested `[...]` elements; leaves return `None`.
    pub(crate) fn nested_elements(&self) -> Option<&[ArrayElementSource]> {
        match &self.kind {
            ArrayElementKindV1::NestedArray(elements) => Some(elements),
            ArrayElementKindV1::Leaf(_) | ArrayElementKindV1::NestedMap(_) => None,
        }
    }
    /// `Some` for a nested map element; leaves and nested arrays return `None`.
    #[cfg(test)]
    pub(crate) fn nested_map(&self) -> Option<&OwnedExprSiteV1> {
        match &self.kind {
            ArrayElementKindV1::NestedMap(site) => Some(site),
            ArrayElementKindV1::Leaf(_) | ArrayElementKindV1::NestedArray(_) => None,
        }
    }
}
/// Exact source payload or binding observation; unknown formal kind stays unknown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MapValueSource {
    Integer(i64),
    Bool(bool),
    Local {
        binding: BindingRefV1,
        kind: Option<SourceScalarKind>,
    },
    /// A sealed string literal; the UTF-8 payload is sealed with the row
    /// so a consumer never re-reads the source site.
    String(Box<str>),
    /// A self-rooted parameter handle (OpaqueHandle/DeclaredHandle/ExactText
    /// at install). Never a live Home/Map local — those stay on the
    /// transfer path only.
    BorrowedHandle(BindingRefV1),
    /// A live map-installed local borrowed by reference (`local m = %{...}`
    /// or an alias of it). The local stays the owner — the parent stores a
    /// reference, and the local still issues its own End through `outer`.
    MapLocal(BindingRefV1),
}

/// The leaf kind one borrowed map entry shares. `Handle` is a
/// self-rooted parameter handle — physically an i64 value the selected
/// consumer stores through the existing `InstallValue` lane whose
/// payload end is a no-op (the map never owns it). `MapLocal` is a
/// live map-storage reference and `Local` a kind-less binding — neither
/// has a physical reference lane today, so their `OwnershipShare`
/// obligations stay uncovered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum MapEntryBorrowKindV1 {
    Handle,
    MapLocal,
    Local,
}

impl MapValueSource {
    pub(crate) fn scalar_kind(&self) -> Option<SourceScalarKind> {
        match self {
            Self::Integer(_) => Some(SourceScalarKind::Integer),
            Self::Bool(_) => Some(SourceScalarKind::Bool),
            Self::Local { kind, .. } => *kind,
            Self::String(_) | Self::BorrowedHandle(_) | Self::MapLocal(_) => None,
        }
    }
    /// The borrow kind and root binding one leaf carries when the entry
    /// stores a non-consuming reference; `None` for stored values and
    /// opaque child payloads. The kind is the sealed row's own
    /// classification — describe and the lowering consumer read the same
    /// predicate; nothing reclassifies a borrow downstream.
    pub(crate) fn borrowed_root(&self) -> Option<(MapEntryBorrowKindV1, BindingRefV1)> {
        match self {
            Self::BorrowedHandle(root) => Some((MapEntryBorrowKindV1::Handle, *root)),
            Self::MapLocal(root) => Some((MapEntryBorrowKindV1::MapLocal, *root)),
            Self::Local {
                binding,
                kind: None,
            } => Some((MapEntryBorrowKindV1::Local, *binding)),
            _ => None,
        }
    }
}

/// The store class one entry's sealed ownership row requires. This is
/// the row's own classification — describe and the lowering consumer
/// read the same predicate; nothing reclassifies an entry downstream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum MapEntryStoreClassV1 {
    /// `InstallValue` lane: `Integer`/`Bool` literals and kind-sealed
    /// scalar locals.
    Scalar,
    /// `InstallIndexed` lane: a consuming Home transfer.
    Transferred,
    /// The Map takes an independently retained share of an existing Map.
    CountedShare,
    /// A borrowed reference (`MapLocal`, `BorrowedHandle`, kind-less
    /// `Local`) — the store obligation is `OwnershipShare`, never an
    /// `EntryStore`.
    Borrowed,
    /// `InstallText` lane: an owned UTF-8 payload sealed on the
    /// `MapValueSource::String` row.
    Text,
    /// `InstallEmptyArray` lane: a `[]` literal carries no elements and
    /// no child obligation — the map owns the empty-array meaning itself.
    EmptyArray,
    /// A non-empty array whose every direct element is an exact `MapLocal`
    /// binding. The array borrows the caller's live Map roots; it is not an
    /// owned child transfer and therefore requires a dedicated physical
    /// residence plus `OwnershipShare(MapLocal)` evidence.
    BorrowedArray,
    /// No install lane today: non-empty `[...]` entry values and
    /// `%{...}` child maps (indexed install requires a transfer
    /// acquisition the child does not carry).
    Opaque,
}

impl MapHomeEntry {
    pub(crate) fn store_class(&self) -> MapEntryStoreClassV1 {
        match &self.ownership {
            MapEntryOwnership::TransferHome { .. } => MapEntryStoreClassV1::Transferred,
            MapEntryOwnership::CountedShare(_) => MapEntryStoreClassV1::CountedShare,
            MapEntryOwnership::NestedMap => MapEntryStoreClassV1::Opaque,
            MapEntryOwnership::NestedArray { elements } => {
                if elements.is_empty() {
                    MapEntryStoreClassV1::EmptyArray
                } else if elements.iter().all(|element| {
                    matches!(element.value_source(), Some(MapValueSource::MapLocal(_)))
                }) {
                    MapEntryStoreClassV1::BorrowedArray
                } else {
                    MapEntryStoreClassV1::Opaque
                }
            }
            MapEntryOwnership::Value(value) => match value {
                _ if value.scalar_kind().is_some() => MapEntryStoreClassV1::Scalar,
                MapValueSource::String(_) => MapEntryStoreClassV1::Text,
                MapValueSource::BorrowedHandle(_)
                | MapValueSource::MapLocal(_)
                | MapValueSource::Local { kind: None, .. } => MapEntryStoreClassV1::Borrowed,
                _ => MapEntryStoreClassV1::Opaque,
            },
        }
    }
    pub(crate) fn site(&self) -> &SourceExprSiteV1 {
        &self.site
    }
    pub(crate) fn key(&self) -> &str {
        &self.key
    }
    pub(crate) fn counted_share(&self) -> Option<&LiveHomeV1> {
        match &self.ownership {
            MapEntryOwnership::CountedShare(home) => Some(home),
            _ => None,
        }
    }
    pub(crate) fn transfer_home(&self) -> Option<(&OwnedExprSiteV1, BindingRefV1)> {
        match &self.ownership {
            MapEntryOwnership::TransferHome {
                acquisition,
                binding,
            } => Some((acquisition, *binding)),
            MapEntryOwnership::Value(_)
            | MapEntryOwnership::CountedShare(_)
            | MapEntryOwnership::NestedMap
            | MapEntryOwnership::NestedArray { .. } => None,
        }
    }
    pub(crate) fn binding(&self) -> Option<BindingRefV1> {
        match &self.ownership {
            MapEntryOwnership::TransferHome { binding, .. } => Some(*binding),
            MapEntryOwnership::CountedShare(home) => Some(home.binding()),
            MapEntryOwnership::Value(MapValueSource::Local { binding, .. })
            | MapEntryOwnership::Value(MapValueSource::BorrowedHandle(binding))
            | MapEntryOwnership::Value(MapValueSource::MapLocal(binding)) => Some(*binding),
            MapEntryOwnership::Value(_)
            | MapEntryOwnership::NestedMap
            | MapEntryOwnership::NestedArray { .. } => None,
        }
    }
    pub(crate) fn value_source(&self) -> Option<&MapValueSource> {
        match &self.ownership {
            MapEntryOwnership::Value(value) => Some(value),
            MapEntryOwnership::TransferHome { .. }
            | MapEntryOwnership::CountedShare(_)
            | MapEntryOwnership::NestedMap
            | MapEntryOwnership::NestedArray { .. } => None,
        }
    }
    /// Sealed leaf sources for a `[...]` entry value; `None` otherwise.
    pub(crate) fn array_elements(&self) -> Option<&[ArrayElementSource]> {
        match &self.ownership {
            MapEntryOwnership::NestedArray { elements } => Some(elements),
            _ => None,
        }
    }
    /// Exact direct `MapLocal` roots for the bounded borrowed-array lane.
    /// Returning `None` shares the same sealed predicate as `store_class()`;
    /// callers must not reconstruct the classification from source names.
    pub(crate) fn borrowed_array_bindings(&self) -> Option<Box<[BindingRefV1]>> {
        if self.store_class() != MapEntryStoreClassV1::BorrowedArray {
            return None;
        }
        let elements = self.array_elements()?;
        Some(
            elements
                .iter()
                .map(|element| match element.value_source() {
                    Some(MapValueSource::MapLocal(binding)) => *binding,
                    _ => unreachable!("BorrowedArray classification drift"),
                })
                .collect(),
        )
    }
    pub(crate) fn displaced(&self) -> Option<&SourceExprSiteV1> {
        self.displaced.as_ref()
    }
}
