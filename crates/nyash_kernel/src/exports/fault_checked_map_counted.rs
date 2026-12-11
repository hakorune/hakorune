//! Counted Map residence admission and archive capability.
use super::*;
use hakorune_runtime::abi::fault_abi_v1::NYRT_ARRAY_OWNED_PROFILE_COUNTED_MAP_V1;

#[used]
#[link_section = hakorune_runtime::nyrt_map_counted_archive_section_v1!()]
static COUNTED_MAP_RESIDENCE: [u8; 4] = NYRT_ARRAY_OWNED_PROFILE_COUNTED_MAP_V1.to_le_bytes();

/// Install one independently acquired share of a counted Map. The containing
/// Map still uses the canonical checked Map profile. Only Normal transfers the
/// candidate; detached old payloads follow the existing outcome protocol.
#[export_name = hakorune_runtime::nyrt_map_counted_install_symbol_v1!()]
pub unsafe extern "C" fn install_residence(
    frame: *mut c_void,
    profile: u32,
    site: u64,
    map_ptr: *mut c_void,
    key_ptr: *mut c_void,
    candidate: i64,
    raw: *const super::super::checked_array::owned::Descriptor,
    out_ptr: *mut c_void,
) -> u32 {
    use super::super::checked_array::owned::{counted_map_type_id, Descriptor};

    if !raw.is_aligned() || !separate(&[
        (frame as usize, size_of::<FaultFrame>()),
        (map_ptr as usize, size_of::<MapStorage>()),
        (key_ptr as usize, size_of::<KeyStorage>()),
        (out_ptr as usize, size_of::<OutcomeStorage>()),
        (raw as usize, size_of::<Descriptor>()),
    ]) {
        return Status::InvalidContract as u32;
    }
    let descriptor = unsafe { &*raw };
    let Some(end) = descriptor.end else {
        return Status::InvalidContract as u32;
    };
    if descriptor.profile != NYRT_ARRAY_OWNED_PROFILE_COUNTED_MAP_V1
        || descriptor.type_id != counted_map_type_id()
        || descriptor.nullable != 0
    {
        return Status::InvalidContract as u32;
    }
    unsafe {
        install_candidate(frame, profile, site, map_ptr, key_ptr, out_ptr, || {
            checked_map_residence::prepare_counted_map(candidate, descriptor.type_id, end)
        })
    }
}
