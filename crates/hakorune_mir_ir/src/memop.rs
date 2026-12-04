use hakorune_mir_core::EffectMask;

/// Function-local FastMemory region metadata id.
///
/// Region truth lives outside the instruction stream. `MemOp` instructions
/// carry this id to point at their contract metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FastMemRegionId(pub u32);

impl FastMemRegionId {
    pub const INVALID: Self = Self(u32::MAX);

    pub const fn new(id: u32) -> Self {
        Self(id)
    }
}

/// Symbolic access ids preserved by FastMemory MemOps.
///
/// These ids are not executable truth. MIRBuilder records them so verifier /
/// contract code can resolve layout, field, and table plans before any backend
/// lowering. Lowering must not infer this information from operands.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MemOpAccess {
    pub layout_id: Option<String>,
    pub field_id: Option<String>,
    pub table_id: Option<String>,
}

impl MemOpAccess {
    pub fn field(field_id: impl Into<String>) -> Self {
        Self {
            field_id: Some(field_id.into()),
            ..Self::default()
        }
    }

    pub fn table(table_id: impl Into<String>) -> Self {
        Self {
            table_id: Some(table_id.into()),
            ..Self::default()
        }
    }
}

/// V0 memory fast-path operation dialect.
///
/// Semantic vocabulary, shape, and wire names live on this enum. Backend support
/// remains contract-driven.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MemOpKind {
    AddrOf,
    LogicalShr,
    BitAnd,
    Add,
    Sub,
    TableIndex,
    FieldLoad,
    FieldStore,
    CurrentAllocOwnerId,
    OwnerEq,
    LocalFreePush,
    LocalFreePop,
    FreeHeadPush,
    FreeHeadPop,
    AtomicRemoteHeadPush,
    AtomicRemoteHeadDrain,
    DrainRemoteListToLocal,
}

impl MemOpKind {
    pub const ALL: &'static [Self] = &[
        Self::AddrOf,
        Self::LogicalShr,
        Self::BitAnd,
        Self::Add,
        Self::Sub,
        Self::TableIndex,
        Self::FieldLoad,
        Self::FieldStore,
        Self::CurrentAllocOwnerId,
        Self::OwnerEq,
        Self::LocalFreePush,
        Self::LocalFreePop,
        Self::FreeHeadPush,
        Self::FreeHeadPop,
        Self::AtomicRemoteHeadPush,
        Self::AtomicRemoteHeadDrain,
        Self::DrainRemoteListToLocal,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            Self::AddrOf => "AddrOf",
            Self::LogicalShr => "LogicalShr",
            Self::BitAnd => "BitAnd",
            Self::Add => "Add",
            Self::Sub => "Sub",
            Self::TableIndex => "TableIndex",
            Self::FieldLoad => "FieldLoad",
            Self::FieldStore => "FieldStore",
            Self::CurrentAllocOwnerId => "CurrentAllocOwnerId",
            Self::OwnerEq => "OwnerEq",
            Self::LocalFreePush => "LocalFreePush",
            Self::LocalFreePop => "LocalFreePop",
            Self::FreeHeadPush => "FreeHeadPush",
            Self::FreeHeadPop => "FreeHeadPop",
            Self::AtomicRemoteHeadPush => "AtomicRemoteHeadPush",
            Self::AtomicRemoteHeadDrain => "AtomicRemoteHeadDrain",
            Self::DrainRemoteListToLocal => "DrainRemoteListToLocal",
        }
    }

    pub fn as_json_name(self) -> &'static str {
        match self {
            Self::AddrOf => "addr_of",
            Self::LogicalShr => "logical_shr",
            Self::BitAnd => "bit_and",
            Self::Add => "add",
            Self::Sub => "sub",
            Self::TableIndex => "table_index",
            Self::FieldLoad => "field_load",
            Self::FieldStore => "field_store",
            Self::CurrentAllocOwnerId => "current_alloc_owner_id",
            Self::OwnerEq => "owner_eq",
            Self::LocalFreePush => "local_free_push",
            Self::LocalFreePop => "local_free_pop",
            Self::FreeHeadPush => "free_head_push",
            Self::FreeHeadPop => "free_head_pop",
            Self::AtomicRemoteHeadPush => "atomic_remote_head_push",
            Self::AtomicRemoteHeadDrain => "atomic_remote_head_drain",
            Self::DrainRemoteListToLocal => "drain_remote_list_to_local",
        }
    }

    pub fn has_destination(self) -> bool {
        !matches!(
            self,
            Self::FieldStore
                | Self::LocalFreePush
                | Self::FreeHeadPush
                | Self::AtomicRemoteHeadPush
                | Self::DrainRemoteListToLocal
        )
    }

    pub fn operand_arity(self) -> usize {
        match self {
            Self::CurrentAllocOwnerId => 0,
            Self::AddrOf
            | Self::FieldLoad
            | Self::LocalFreePop
            | Self::FreeHeadPop
            | Self::AtomicRemoteHeadDrain => 1,
            Self::LogicalShr
            | Self::BitAnd
            | Self::Add
            | Self::Sub
            | Self::TableIndex
            | Self::FieldStore
            | Self::OwnerEq
            | Self::LocalFreePush
            | Self::FreeHeadPush
            | Self::AtomicRemoteHeadPush
            | Self::DrainRemoteListToLocal => 2,
        }
    }

    pub fn effect_mask(self) -> EffectMask {
        match self {
            Self::TableIndex | Self::FieldLoad => EffectMask::READ,
            Self::FieldStore
            | Self::LocalFreePush
            | Self::LocalFreePop
            | Self::FreeHeadPush
            | Self::FreeHeadPop
            | Self::AtomicRemoteHeadPush
            | Self::AtomicRemoteHeadDrain
            | Self::DrainRemoteListToLocal => EffectMask::WRITE,
            Self::AddrOf
            | Self::LogicalShr
            | Self::BitAnd
            | Self::Add
            | Self::Sub
            | Self::CurrentAllocOwnerId
            | Self::OwnerEq => EffectMask::PURE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MemOpKind;

    #[test]
    fn fastmem_v0_memop_kind_count_is_intentional() {
        assert_eq!(MemOpKind::ALL.len(), 17);
    }

    #[test]
    fn fastmem_v0_memop_kinds_are_named() {
        for kind in MemOpKind::ALL {
            assert!(!kind.display_name().is_empty());
            assert!(!kind.as_json_name().is_empty());
        }
    }
}
