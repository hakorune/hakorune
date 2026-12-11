//! Storage settings are decoded here. Each consumer admits the modes it can use.

#[path = "storage_mode_names.rs"]
mod names;

pub use names::{
    ARRAY_SLOT_DIRECT_ARRAY_I64_EXACT, ARRAY_SLOT_ENV, TYPED_OBJECT_DIRECT_SLOT_EXACT,
    TYPED_OBJECT_ENV,
};

pub fn typed_object_store_env() -> Result<String, std::env::VarError> {
    std::env::var(TYPED_OBJECT_ENV)
}

pub fn array_slot_store_env() -> Result<String, std::env::VarError> {
    std::env::var(ARRAY_SLOT_ENV)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypedObjectStore<'a> {
    SafeMutex,
    SingleThreadExact,
    PinnedArenaExact,
    DirectSlotExact,
    DirectV0(&'a str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypedObjectModeError {
    Unsupported,
    InvalidSelectors,
}

impl<'a> TypedObjectStore<'a> {
    pub fn from_name(value: Option<&'a str>) -> Result<Self, TypedObjectModeError> {
        match value {
            None | Some("" | names::TYPED_OBJECT_SAFE_MUTEX) => Ok(Self::SafeMutex),
            Some(names::TYPED_OBJECT_SINGLE_THREAD_EXACT) => Ok(Self::SingleThreadExact),
            Some(names::TYPED_OBJECT_PINNED_ARENA_EXACT) => Ok(Self::PinnedArenaExact),
            Some(names::TYPED_OBJECT_DIRECT_SLOT_EXACT) => Ok(Self::DirectSlotExact),
            Some(value) => {
                let Some((names::TYPED_OBJECT_DIRECT_V0, selectors)) = value.split_once(':') else {
                    return Err(TypedObjectModeError::Unsupported);
                };
                if selectors
                    .split(',')
                    .any(|name| name.is_empty() || name.trim() != name)
                {
                    return Err(TypedObjectModeError::InvalidSelectors);
                }
                Ok(Self::DirectV0(selectors))
            }
        }
    }

    /// Keeps malformed direct-placement requests on the dedicated refusal path.
    pub fn requests_direct_placement(value: Option<&str>) -> bool {
        value.is_some_and(|name| name.starts_with(names::TYPED_OBJECT_DIRECT_V0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArraySlotStore {
    SafeRwLock,
    SingleThreadExact,
    DirectArrayI64Exact,
}

impl ArraySlotStore {
    pub fn from_name(value: Option<&str>) -> Option<Self> {
        match value {
            None | Some("" | names::ARRAY_SLOT_SAFE_RWLOCK) => Some(Self::SafeRwLock),
            Some(names::ARRAY_SLOT_SINGLE_THREAD_EXACT) => Some(Self::SingleThreadExact),
            Some(names::ARRAY_SLOT_DIRECT_ARRAY_I64_EXACT) => Some(Self::DirectArrayI64Exact),
            Some(_) => None,
        }
    }
}
