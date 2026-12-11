//! Backend state and routing helpers for typed object storage.
//!
//! `typed_object_store` stays focused on the exported API surface. This module
//! owns the backend selection, object storage, and field routing details.

use std::cell::RefCell;
use std::sync::{Mutex, OnceLock};

use super::typed_object::{handle_to_index, TypedSlot, TypedSlotObject, TypedSlotStorage};
use super::typed_object_direct_slot_backend::{
    direct_slot_object_type_id, new_direct_slot_object, with_direct_slot_materialized_view,
    with_direct_slot_materialized_view_mut, with_direct_slot_object_mut,
};
use super::typed_object_pinned_arena::PinnedTypedObjectArena;
use crate::backend_env::{refuse_env_backend, try_cached_env_choice};
use hakorune_runtime::config::storage_modes::{
    typed_object_store_env, TypedObjectStore, TYPED_OBJECT_ENV,
};

#[path = "typed_object_store_residence.rs"]
mod residence;
#[path = "typed_object_store_dispatch.rs"]
mod dispatch;
pub(super) use dispatch::{pin_dispatch_receiver, DispatchReceiverPin};
pub(super) use residence::{get_object_residence_checked, install_object_residence_checked,
    replace_dynamic_field_checked, read_dynamic_field_checked, borrow_object_field_checked, take_dynamic_field_checked,
    install_map_field_checked, read_map_field_checked};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TypedObjectStoreBackend {
    SafeMutex,
    SingleThreadExact,
    PinnedArenaExact,
    DirectSlotExact,
}

enum ObjectBackendSelection {
    Backend(TypedObjectStoreBackend),
    PublishedDirect(Box<str>),
}

static BACKEND: OnceLock<ObjectBackendSelection> = OnceLock::new();
// Never shift or reuse a slot: negative handles encode its permanent index.
// Vacant metadata remains; taking a payload releases its field allocation only.
type IndexedObjects = Vec<Option<TypedSlotObject>>;
static SAFE_MUTEX_OBJECTS: OnceLock<Mutex<IndexedObjects>> = OnceLock::new();

thread_local! {
    static SINGLE_THREAD_OBJECTS: RefCell<IndexedObjects> = const { RefCell::new(Vec::new()) };
    static PINNED_ARENA_OBJECTS: RefCell<PinnedTypedObjectArena> = RefCell::new(PinnedTypedObjectArena::new());
}

pub(super) fn selected_backend() -> TypedObjectStoreBackend {
    const CONTEXT: &str = "typed-object-store/backend";
    match try_cached_env_choice(&BACKEND, typed_object_store_env, parse_backend) {
        Ok(ObjectBackendSelection::Backend(backend)) => *backend,
        Ok(ObjectBackendSelection::PublishedDirect(value)) => {
            refuse_env_backend(CONTEXT, TYPED_OBJECT_ENV, value)
        }
        Err(value) => refuse_env_backend(CONTEXT, TYPED_OBJECT_ENV, &value),
    }
}

fn parse_backend(value: Option<&str>) -> Option<ObjectBackendSelection> {
    let backend = match TypedObjectStore::from_name(value).ok()? {
        TypedObjectStore::SafeMutex => TypedObjectStoreBackend::SafeMutex,
        TypedObjectStore::SingleThreadExact => TypedObjectStoreBackend::SingleThreadExact,
        TypedObjectStore::PinnedArenaExact => TypedObjectStoreBackend::PinnedArenaExact,
        TypedObjectStore::DirectSlotExact => TypedObjectStoreBackend::DirectSlotExact,
        TypedObjectStore::DirectV0(_) => {
            return Some(ObjectBackendSelection::PublishedDirect(value?.into()));
        }
    };
    Some(ObjectBackendSelection::Backend(backend))
}

fn safe_mutex_objects() -> &'static Mutex<IndexedObjects> {
    SAFE_MUTEX_OBJECTS.get_or_init(|| Mutex::new(Vec::new()))
}

fn with_objects<R>(
    backend: TypedObjectStoreBackend,
    f: impl FnOnce(&IndexedObjects) -> R,
) -> Option<R> {
    match backend {
        TypedObjectStoreBackend::SafeMutex => {
            let objects = safe_mutex_objects().lock().ok()?;
            Some(f(&objects))
        }
        TypedObjectStoreBackend::SingleThreadExact => SINGLE_THREAD_OBJECTS
            .with(|objects| objects.try_borrow().ok().map(|objects| f(&objects))),
        TypedObjectStoreBackend::PinnedArenaExact | TypedObjectStoreBackend::DirectSlotExact => {
            None
        }
    }
}

fn with_objects_mut<R>(
    backend: TypedObjectStoreBackend,
    f: impl FnOnce(&mut IndexedObjects) -> R,
) -> Option<R> {
    match backend {
        TypedObjectStoreBackend::SafeMutex => {
            let mut objects = safe_mutex_objects().lock().ok()?;
            Some(f(&mut objects))
        }
        TypedObjectStoreBackend::SingleThreadExact => SINGLE_THREAD_OBJECTS.with(|objects| {
            objects
                .try_borrow_mut()
                .ok()
                .map(|mut objects| f(&mut objects))
        }),
        TypedObjectStoreBackend::PinnedArenaExact | TypedObjectStoreBackend::DirectSlotExact => {
            None
        }
    }
}

pub(super) fn with_field<R>(
    handle: i64,
    slot: usize,
    f: impl FnOnce(&TypedSlot) -> R,
) -> Option<R> {
    match selected_backend() {
        TypedObjectStoreBackend::PinnedArenaExact => PINNED_ARENA_OBJECTS.with(|objects| {
            let objects = objects.try_borrow().ok()?;
            objects.get_field(handle, slot).map(f)
        }),
        TypedObjectStoreBackend::DirectSlotExact => {
            with_direct_slot_materialized_view(handle, |object| {
                let field = object.fields.get(slot)?;
                Some(f(field))
            })
        }
        backend => {
            let idx = handle_to_index(handle)?;
            with_objects(backend, |objects| {
                let field = objects.get(idx)?.as_ref()?.fields.get(slot)?;
                Some(f(field))
            })?
        }
    }
}

pub(super) fn with_field_mut<R>(
    handle: i64,
    slot: usize,
    f: impl FnOnce(&mut TypedSlot) -> R,
) -> Option<R> {
    match selected_backend() {
        TypedObjectStoreBackend::PinnedArenaExact => PINNED_ARENA_OBJECTS.with(|objects| {
            let mut objects = objects.try_borrow_mut().ok()?;
            objects.get_field_mut(handle, slot).map(f)
        }),
        TypedObjectStoreBackend::DirectSlotExact => {
            with_direct_slot_materialized_view_mut(handle, |object| {
                let field = object.fields.get_mut(slot)?;
                Some(f(field))
            })
        }
        backend => {
            let idx = handle_to_index(handle)?;
            with_objects_mut(backend, |objects| {
                let field = objects.get_mut(idx)?.as_mut()?.fields.get_mut(slot)?;
                Some(f(field))
            })?
        }
    }
}

pub(super) fn typed_object_type_id(handle: i64) -> Option<i64> {
    match selected_backend() {
        TypedObjectStoreBackend::DirectSlotExact => direct_slot_object_type_id(handle),
        backend => {
            let idx = handle_to_index(handle)?;
            with_objects(backend, |objects| Some(objects.get(idx)?.as_ref()?.type_id))?
        }
    }
}

#[cfg(test)]
pub(super) fn with_exact_fields_mut<R>(
    handle: i64,
    f: impl FnOnce(&mut [TypedSlot]) -> R,
) -> Option<R> {
    match selected_backend() {
        TypedObjectStoreBackend::SafeMutex => None,
        TypedObjectStoreBackend::SingleThreadExact => SINGLE_THREAD_OBJECTS.with(|objects| {
            let mut objects = objects.try_borrow_mut().ok()?;
            let idx = handle_to_index(handle)?;
            let object = objects.get_mut(idx)?.as_mut()?;
            Some(f(&mut object.fields))
        }),
        TypedObjectStoreBackend::PinnedArenaExact => PINNED_ARENA_OBJECTS.with(|objects| {
            let mut objects = objects.try_borrow_mut().ok()?;
            objects.get_fields_mut(handle).map(f)
        }),
        TypedObjectStoreBackend::DirectSlotExact => {
            with_direct_slot_materialized_view_mut(handle, |object| Some(f(&mut object.fields)))
        }
    }
}

#[cfg(test)]
fn with_exact_fields_mut_len_at_least<R>(
    handle: i64,
    required_len: usize,
    f: impl FnOnce(&mut [TypedSlot]) -> R,
) -> Option<R> {
    with_exact_fields_mut(handle, |fields| {
        if fields.len() < required_len {
            return None;
        }
        Some(f(fields))
    })?
}

#[cfg(test)]
fn apply_exact_success_header(
    fields: &mut [TypedSlot],
    reason_idx: usize,
    ok_idx: usize,
    success_count_idx: usize,
) -> bool {
    if !fields[reason_idx].set_i64_exact(0) {
        return false;
    }
    if !fields[ok_idx].set_i64_exact(1) {
        return false;
    }
    if fields[success_count_idx]
        .rmw_add_exact_unsigned_u64(1)
        .is_none()
    {
        return false;
    }
    true
}

#[cfg(test)]
fn apply_exact_alloc_success_record(
    fields: &mut [TypedSlot],
    reason_idx: usize,
    ok_idx: usize,
    success_count_idx: usize,
    reusable_success_count_idx: usize,
    active_success_count_idx: usize,
    selected_kind: i64,
) -> bool {
    if !apply_exact_success_header(fields, reason_idx, ok_idx, success_count_idx) {
        return false;
    }
    match selected_kind {
        1 => {
            return fields[reusable_success_count_idx]
                .rmw_add_exact_unsigned_u64(1)
                .is_some();
        }
        2 => {
            return fields[active_success_count_idx]
                .rmw_add_exact_unsigned_u64(1)
                .is_some();
        }
        _ => {}
    }
    true
}

#[cfg(test)]
fn apply_exact_release_success_record(
    fields: &mut [TypedSlot],
    reason_idx: usize,
    ok_idx: usize,
    success_count_idx: usize,
) -> bool {
    apply_exact_success_header(fields, reason_idx, ok_idx, success_count_idx)
}

pub(super) fn new_typed_object(object: TypedSlotObject) -> Option<i64> {
    match selected_backend() {
        TypedObjectStoreBackend::PinnedArenaExact => {
            PINNED_ARENA_OBJECTS.with(|objects| objects.try_borrow_mut().ok()?.insert(object))
        }
        TypedObjectStoreBackend::DirectSlotExact => new_direct_slot_object(object),
        backend => with_objects_mut(backend, |objects| insert_indexed(objects, object))?,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum CheckedStorageError {
    ProfileMismatch,
    InvalidLayout,
    AllocationOrStorageUnavailable,
    ObjectOrFieldMismatch,
}

pub(super) fn check_indexed_profile(
    expected: TypedObjectStoreBackend,
) -> Result<(), CheckedStorageError> {
    if !matches!(
        expected,
        TypedObjectStoreBackend::SafeMutex | TypedObjectStoreBackend::SingleThreadExact
    ) {
        return Err(CheckedStorageError::ProfileMismatch);
    }
    let selected = try_cached_env_choice(&BACKEND, typed_object_store_env, parse_backend);
    let indexed = match selected {
        Ok(ObjectBackendSelection::Backend(backend)) => *backend,
        // Published direct layouts use separate payloads. The checked indexed
        // contract passes profile 1 for the unselected layouts.
        Ok(ObjectBackendSelection::PublishedDirect(_)) => TypedObjectStoreBackend::SafeMutex,
        _ => return Err(CheckedStorageError::ProfileMismatch),
    };
    if indexed != expected {
        return Err(CheckedStorageError::ProfileMismatch);
    }
    Ok(())
}

/// The caller projects the admitted definition; never consult the legacy layout
/// registry or fill missing fields. Uninstalled payload drops on every failure.
pub(super) fn new_checked_indexed(
    expected: TypedObjectStoreBackend,
    type_id: i64,
    layout: &[TypedSlotStorage],
) -> Result<i64, CheckedStorageError> {
    check_indexed_profile(expected)?;
    let count = i64::try_from(layout.len()).map_err(|_| CheckedStorageError::InvalidLayout)?;
    if super::typed_object::normalize_field_count(count).is_none()
        || layout.iter().any(|slot| !matches!(slot, TypedSlotStorage::I64 | TypedSlotStorage::Dynamic))
    {
        return Err(CheckedStorageError::InvalidLayout);
    }
    allocate_indexed(expected, type_id, layout.iter().copied(), None)
}

pub(super) fn new_checked_wire_indexed(
    expected: TypedObjectStoreBackend,
    type_id: i64,
    layout: &[u32],
    dispatch: Option<super::typed_object::DispatchResidence>,
) -> Result<i64, CheckedStorageError> {
    check_indexed_profile(expected)?;
    let count = i64::try_from(layout.len()).map_err(|_| CheckedStorageError::InvalidLayout)?;
    if super::typed_object::normalize_field_count(count).is_none()
        || layout
            .iter()
            .any(|tag| !matches!(*tag, 1 | 12))
    {
        return Err(CheckedStorageError::InvalidLayout);
    }
    allocate_indexed(expected, type_id, layout.iter().map(|tag| match *tag {
        1 => TypedSlotStorage::I64, 12 => TypedSlotStorage::Dynamic, _ => unreachable!(),
    }), dispatch)
}

fn allocate_indexed(
    backend: TypedObjectStoreBackend,
    type_id: i64,
    layout: impl ExactSizeIterator<Item = TypedSlotStorage>,
    dispatch: Option<super::typed_object::DispatchResidence>,
) -> Result<i64, CheckedStorageError> {
    let mut fields = Vec::new();
    fields
        .try_reserve_exact(layout.len())
        .map_err(|_| CheckedStorageError::AllocationOrStorageUnavailable)?;
    fields.extend(layout.map(TypedSlot::new));
    with_objects_mut(backend, |objects| {
        insert_indexed(objects, TypedSlotObject { type_id, fields, dispatch })
    })
        .flatten()
        .ok_or(CheckedStorageError::AllocationOrStorageUnavailable)
        .inspect(|_| crate::observe::object_storage_event(0, 0))
}

/// Expected definition type and slot are checked under the same storage guard.
/// A failed check leaves the object untouched; there is no numeric-handle repair.
pub(super) fn get_checked_indexed(
    expected: TypedObjectStoreBackend,
    handle: i64,
    type_id: i64,
    slot: usize,
) -> Result<i64, CheckedStorageError> {
    check_indexed_profile(expected)?;
    with_objects(expected, |objects| {
        let object = objects.get(handle_to_index(handle)?)?.as_ref()?;
        if object.type_id != type_id {
            return None;
        }
        let field = object.fields.get(slot)?;
        if field.storage != TypedSlotStorage::I64 {
            return None;
        }
        field.as_exact_signed_i64()
    })
    .flatten()
    .ok_or(CheckedStorageError::ObjectOrFieldMismatch)
}

/// Validate residence identity without cloning or taking the indexed payload.
/// The caller must separately supply the source transfer/end authorization.
pub(super) fn validate_checked_indexed_identity(
    expected: TypedObjectStoreBackend,
    handle: i64,
    type_id: i64,
) -> Result<(), CheckedStorageError> {
    check_indexed_profile(expected)?;
    with_objects(expected, |objects| {
        let object = objects.get(handle_to_index(handle)?)?.as_ref()?;
        (object.type_id == type_id).then_some(())
    })
    .ok_or(CheckedStorageError::AllocationOrStorageUnavailable)?
    .ok_or(CheckedStorageError::ObjectOrFieldMismatch)
}

/// Store under the same identity/profile checks as the exact read.
pub(super) fn set_checked_indexed(
    expected: TypedObjectStoreBackend,
    handle: i64,
    type_id: i64,
    slot: usize,
    value: i64,
) -> Result<(), CheckedStorageError> {
    check_indexed_profile(expected)?;
    let changed = with_objects_mut(expected, |objects| {
        let object = objects.get_mut(handle_to_index(handle)?)?.as_mut()?;
        if object.type_id != type_id {
            return None;
        }
        let field = object.fields.get_mut(slot)?;
        if field.storage != TypedSlotStorage::I64 {
            return None;
        }
        field.set_exact_signed_i64(value).then_some(())
    })
    .flatten();
    changed.ok_or(CheckedStorageError::ObjectOrFieldMismatch)
}

/// Source-level Reclaim/HomeRelease permission belongs to the published caller;
/// this checks only the admitted physical profile and exact storage identity.
pub(super) fn reclaim_checked_indexed(
    expected: TypedObjectStoreBackend,
    handle: i64,
    type_id: i64,
) -> Result<(), CheckedStorageError> {
    check_indexed_profile(expected)?;
    if reclaim_typed_object_storage(expected, handle, type_id) {
        Ok(())
    } else {
        Err(CheckedStorageError::ObjectOrFieldMismatch)
    }
}

fn insert_indexed(objects: &mut IndexedObjects, object: TypedSlotObject) -> Option<i64> {
    let handle = next_indexed_handle(objects.len())?;
    objects.try_reserve(1).ok()?;
    objects.push(Some(object));
    Some(handle)
}

fn next_indexed_handle(len: usize) -> Option<i64> {
    i64::try_from(len).ok()?.checked_add(1)?.checked_neg()
}

fn take_indexed(
    objects: &mut IndexedObjects,
    handle: i64,
    expected_type: i64,
) -> Option<TypedSlotObject> {
    let slot = objects.get_mut(handle_to_index(handle)?)?;
    let object = slot.as_ref()?;
    if object.type_id != expected_type
        || object.dispatch.as_ref().is_some_and(|dispatch| dispatch.pins != 0)
        || object.fields.iter().any(|field| matches!(&field.value,
            super::typed_object::TypedSlotValue::Dynamic(value) if !value.is_empty())) {
        return None;
    }
    slot.take()
}

fn detach_mutex(
    owner: &Mutex<IndexedObjects>,
    handle: i64,
    expected_type: i64,
) -> Option<TypedSlotObject> {
    // Poison does not invalidate Vec/Option memory. Only detach may recover;
    // ordinary access stays failed and poison is deliberately not cleared.
    let mut objects = owner
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    take_indexed(&mut objects, handle, expected_type)
}

fn detach_local(
    owner: &RefCell<IndexedObjects>,
    handle: i64,
    expected_type: i64,
) -> Option<TypedSlotObject> {
    let mut objects = owner.try_borrow_mut().ok()?;
    take_indexed(&mut objects, handle, expected_type)
}

/// Storage-only primitive. The future exact source/CFG consumer must authorize
/// unpublished reclamation or terminal structural release. This does not infer
/// Home ownership, recurse into numeric handles, or run fini. Local handles
/// require thread confinement; pinned/direct storage is not admitted here.
fn reclaim_typed_object_storage(
    backend: TypedObjectStoreBackend,
    handle: i64,
    expected_type: i64,
) -> bool {
    let detached = match backend {
        TypedObjectStoreBackend::SafeMutex => {
            detach_mutex(safe_mutex_objects(), handle, expected_type)
        }
        TypedObjectStoreBackend::SingleThreadExact => {
            SINGLE_THREAD_OBJECTS.with(|owner| detach_local(owner, handle, expected_type))
        }
        TypedObjectStoreBackend::PinnedArenaExact | TypedObjectStoreBackend::DirectSlotExact => {
            None
        }
    };
    let reclaimed = detached.is_some();
    // Both owner guards have ended. TypedSlotValue is inert scalar/handle data;
    // dropping this payload cannot discharge child Homes or invoke user code.
    drop(detached);
    if reclaimed { crate::observe::object_storage_event(0, 2); }
    reclaimed
}

#[cfg(test)]
pub(super) fn exact_slot_set4_i64(
    handle: i64,
    start_slot: usize,
    value0: i64,
    value1: i64,
    value2: i64,
    value3: i64,
) -> bool {
    if let Some(result) = with_direct_slot_object_mut(handle, |object| {
        object.exact_slot_set4_i64(start_slot, value0, value1, value2, value3)
    }) {
        return result;
    }
    let Some(end_slot) = start_slot.checked_add(4) else {
        return false;
    };
    with_exact_fields_mut_len_at_least(handle, end_slot, |fields| {
        if fields[start_slot..end_slot]
            .iter()
            .any(|field| field.storage != TypedSlotStorage::I64)
        {
            return false;
        }
        fields[start_slot].set_i64_exact(value0)
            && fields[start_slot + 1].set_i64_exact(value1)
            && fields[start_slot + 2].set_i64_exact(value2)
            && fields[start_slot + 3].set_i64_exact(value3)
    })
    .unwrap_or(false)
}

#[cfg(test)]
pub(super) fn exact_slot_record_alloc_success(handle: i64, selected_kind: i64) -> bool {
    if let Some(result) = with_direct_slot_object_mut(handle, |object| {
        object.exact_slot_record_alloc_success(selected_kind)
    }) {
        return result;
    }
    const LAST_REASON: usize = 2;
    const LAST_OK: usize = 3;
    const SUCCESS_COUNT: usize = 5;
    const REUSABLE_SUCCESS_COUNT: usize = 7;
    const ACTIVE_SUCCESS_COUNT: usize = 8;

    with_exact_fields_mut_len_at_least(handle, ACTIVE_SUCCESS_COUNT + 1, |fields| {
        apply_exact_alloc_success_record(
            fields,
            LAST_REASON,
            LAST_OK,
            SUCCESS_COUNT,
            REUSABLE_SUCCESS_COUNT,
            ACTIVE_SUCCESS_COUNT,
            selected_kind,
        )
    })
    .unwrap_or(false)
}

#[cfg(test)]
pub(super) fn exact_slot_record_release_success(handle: i64, page_id: i64, block_id: i64) -> bool {
    if let Some(result) = with_direct_slot_object_mut(handle, |object| {
        object.exact_slot_record_release_success(page_id, block_id)
    }) {
        return result;
    }
    const LAST_PAGE_ID: usize = 0;
    const LAST_BLOCK_ID: usize = 1;
    const LAST_REASON: usize = 2;
    const LAST_OK: usize = 3;
    const SUCCESS_COUNT: usize = 4;

    with_exact_fields_mut_len_at_least(handle, SUCCESS_COUNT + 1, |fields| {
        if !fields[LAST_PAGE_ID].set_i64_exact(page_id) {
            return false;
        }
        if !fields[LAST_BLOCK_ID].set_i64_exact(block_id) {
            return false;
        }
        apply_exact_release_success_record(fields, LAST_REASON, LAST_OK, SUCCESS_COUNT)
    })
    .unwrap_or(false)
}

pub(super) fn exact_slot_rmw_add_u64(handle: i64, slot: usize, delta: i64) -> Option<i64> {
    let delta = u128::try_from(delta).ok()?;
    if let Some(result) = with_direct_slot_object_mut(handle, |object| {
        object.rmw_add_exact_unsigned_u64(slot, delta)
    }) {
        return result;
    }
    with_field_mut(handle, slot, |field| {
        field.rmw_add_exact_unsigned_u64(delta)
    })?
}

#[cfg(test)]
#[path = "typed_object_indexed_storage_tests.rs"]
mod indexed_storage_tests;

#[cfg(test)]
#[path = "typed_object_map_identity_tests.rs"]
mod map_identity_tests;
