//! Target-compiled runtime ABI descriptor reader.
//!
//! This module owns only extraction and structural validation.  Target/session
//! equality is deliberately deferred to the lifecycle invocation owner.

use crate::mir::PublishedLifecycleRuntimeRequirementsV1;
use hakorune_runtime::abi::fault_abi_v1::{
    NYRT_ARRAY_OWNED_PROFILE_COUNTED_MAP_V1, NYRT_MAP_COUNTED_ARCHIVE_SECTION_V1,
};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const MAGIC: &[u8; 8] = b"NYRTABI2";
const RECORD_SIZE: usize = 236;
const TARGET_CAPACITY: usize = 128;
const SECTION_NAME: &str = ".nyash.runtime_abi.v2";

/// Target-compiled field values and opaque detached-End outcome storage.
/// These physical sizes grant no source/storage capability.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct ObjectFieldAbiDescriptorV1 {
    pub(crate) revision: u32,
    pub(crate) value_size: u32,
    pub(crate) value_align: u32,
    pub(crate) outcome_size: u32,
    pub(crate) outcome_align: u32,
    pub(crate) end_descriptor_size: u32,
    pub(crate) end_descriptor_align: u32,
}

impl ObjectFieldAbiDescriptorV1 {
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != 32 { return Err("invalid object field ABI record size".into()); }
        let words: Vec<_> = bytes.chunks_exact(4).map(|word|
            u32::from_le_bytes(word.try_into().expect("four-byte word"))).collect();
        if words[0] != 32 || words[1] != 1 || [(words[2], words[3]),
            (words[4], words[5]), (words[6], words[7])].iter().any(|&(size, align)|
                size == 0 || !align.is_power_of_two() || size % align != 0) {
            return Err("unsupported object field ABI layout".into());
        }
        Ok(Self { revision: words[1], value_size: words[2], value_align: words[3],
            outcome_size: words[4], outcome_align: words[5],
            end_descriptor_size: words[6], end_descriptor_align: words[7] })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RuntimeAbiDescriptorV2 {
    pub(crate) target_triple: String,
    pub(crate) endian: u32,
    pub(crate) pointer_width: u32,
    pub(crate) fault_abi_version: u32,
    pub(crate) status_abi_version: u32,
    pub(crate) diagnostic_size: u32,
    pub(crate) diagnostic_align: u32,
    pub(crate) diagnostic_site_offset: u32,
    pub(crate) diagnostic_details_offset: u32,
    pub(crate) diagnostic_message_offset: u32,
    pub(crate) frame_size: u32,
    pub(crate) frame_align: u32,
    pub(crate) frame_primary_offset: u32,
    pub(crate) frame_suppressed_offset: u32,
    pub(crate) map_size: u32,
    pub(crate) map_align: u32,
    pub(crate) map_revision: u32,
    pub(crate) key_size: u32,
    pub(crate) key_align: u32,
    pub(crate) key_revision: u32,
    pub(crate) outcome_size: u32,
    pub(crate) outcome_align: u32,
    pub(crate) outcome_revision: u32,
}

/// One selected runtime archive plus its target-compiled ABI facts.  This is
/// invocation-owned physical input, not a semantic or backend receipt.
#[derive(Clone, Debug)]
pub(crate) struct LifecycleRuntimeSessionV1 {
    runtime_archive: PathBuf,
    archive_reader: Arc<Mutex<RuntimeArchive>>,
    descriptor: RuntimeAbiDescriptorV2,
    field_descriptor: Option<ObjectFieldAbiDescriptorV1>,
    counted_map_array_profile: bool,
    counted_map_residence: bool,
}

impl LifecycleRuntimeSessionV1 {
    pub(crate) fn select(runtime_archive: PathBuf) -> Result<Self, String> {
        let mut archive_reader = RuntimeArchive::open(&runtime_archive)?;
        let records = ArchiveRecords::read(&mut archive_reader)?;
        let (descriptor, field_descriptor) = records.runtime_abi(&runtime_archive)?;
        records.entry_abi()?;
        require_checked_map_symbols(&mut archive_reader, &runtime_archive, field_descriptor.is_some())?;
        if descriptor.target_triple != "x86_64-unknown-linux-gnu" {
            return Err(format!(
                "lifecycle runtime archive {} targets unsupported {}",
                runtime_archive.display(),
                descriptor.target_triple
            ));
        }
        Ok(Self {
            runtime_archive,
            archive_reader: Arc::new(Mutex::new(archive_reader)),
            descriptor,
            field_descriptor,
            counted_map_array_profile: matches!(records.owned_array_profiles.as_slice(), [true]),
            counted_map_residence: matches!(records.counted_map_residences.as_slice(), [true]),
        })
    }

    pub(super) fn require_input(
        &self,
        requirements: PublishedLifecycleRuntimeRequirementsV1,
        fault_abi_version: u32,
    ) -> Result<(), String> {
        if self.descriptor.target_triple != "x86_64-unknown-linux-gnu"
            || self.descriptor.pointer_width != 8
            || self.descriptor.endian != 1
            || self.descriptor.fault_abi_version != fault_abi_version
            || self.descriptor.status_abi_version != 1
            || [
                self.descriptor.diagnostic_size,
                self.descriptor.diagnostic_align,
                self.descriptor.diagnostic_site_offset,
                self.descriptor.diagnostic_details_offset,
                self.descriptor.diagnostic_message_offset,
                self.descriptor.frame_size,
                self.descriptor.frame_align,
                self.descriptor.frame_primary_offset,
                self.descriptor.frame_suppressed_offset,
            ] != [48, 8, 8, 16, 32, 448, 8, 16, 64]
        {
            return Err("lifecycle input/runtime session mismatch".into());
        }
        match requirements {
            PublishedLifecycleRuntimeRequirementsV1::TypedObject {
                storage_profile: 1 | 2,
            } => Ok(()),
            PublishedLifecycleRuntimeRequirementsV1::TypedObject { .. } => {
                Err("lifecycle input has unsupported object storage profile".into())
            }
            PublishedLifecycleRuntimeRequirementsV1::NativeArray => {
                let mut archive = self.archive_reader.lock().expect("runtime archive reader poisoned");
                validate_native_array_symbols(&mut archive, &self.runtime_archive)
            }
        }
    }

    pub(super) fn require_counted_map_array(&self) -> Result<(), String> {
        if self.counted_map_array_profile {
            Ok(())
        } else {
            Err(format!(
                "[freeze:contract][lifecycle-runtime/counted-map-array-profile] archive {} does not advertise the required profile",
                self.runtime_archive.display()
            ))
        }
    }

    pub(super) fn require_counted_map_residence(&self) -> Result<(), String> {
        if !self.counted_map_residence {
            return Err(format!(
                "[freeze:contract][lifecycle-runtime/counted-map-residence] archive {} does not advertise the required install/read pair",
                self.runtime_archive.display()
            ));
        }
        let mut reader = self.archive_reader.lock().expect("runtime archive reader poisoned");
        map_symbols::require_counted_residence_symbols(&mut reader, &self.runtime_archive)
    }

    pub(crate) fn runtime_archive(&self) -> &Path {
        &self.runtime_archive
    }
    pub(crate) fn descriptor(&self) -> &RuntimeAbiDescriptorV2 {
        &self.descriptor
    }
    pub(crate) fn field_descriptor(&self) -> Option<ObjectFieldAbiDescriptorV1> {
        self.field_descriptor
    }
}

#[path = "runtime_archive_reader.rs"]
mod archive_reader;
use archive_reader::RuntimeArchive;
#[path = "runtime_map_symbols.rs"]
mod map_symbols;
use map_symbols::require_checked_map_symbols;

const NATIVE_ARRAY_SYMBOLS: [&str; 6] = [
    "nyash.array.checked_new_v1",
    "nyash.array.checked_claim_v1",
    "nyash.array.checked_append_i64_v1",
    "nyash.array.checked_append_bool_v1",
    "nyash.array.checked_append_f64_v1",
    "nyrt_handle_release_h",
];

fn validate_native_array_symbols(reader: &mut RuntimeArchive, archive: &Path) -> Result<(), String> {
    require_native_array_symbol_inventory(&reader.defined_symbol_rows(archive, &NATIVE_ARRAY_SYMBOLS)?)
}

#[cfg(test)]
fn require_native_array_symbols(archive: &Path) -> Result<(), String> {
    validate_native_array_symbols(&mut RuntimeArchive::open(archive)?, archive)
}

fn require_native_array_symbol_inventory(text: &str) -> Result<(), String> {
    let mut counts = [0usize; NATIVE_ARRAY_SYMBOLS.len()];
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.ends_with("]:") {
            continue;
        }
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() < 2 {
            return Err("malformed native Array symbol inventory".into());
        }
        let Some(index) = NATIVE_ARRAY_SYMBOLS
            .iter()
            .position(|symbol| *symbol == fields[0])
        else {
            continue;
        };
        // Undefined, local or data symbols cannot provide an exported function.
        if !matches!(fields[1], "T" | "W") || fields.len() < 3 {
            return Err(format!(
                "native Array runtime symbol is not a function definition: {}",
                fields[0]
            ));
        }
        counts[index] += 1;
    }
    for (symbol, count) in NATIVE_ARRAY_SYMBOLS.iter().zip(counts) {
        if count != 1 {
            return Err(format!(
                "native Array runtime requires one definition of {symbol}; found {count}"
            ));
        }
    }
    Ok(())
}

/// What one traversal of the selected archive finds. Each record is selected by
/// ELF section name, never by a byte-pattern scan. A decode failure is kept with
/// its member so each consumer rejects exactly as its own check did before the
/// two censuses shared a traversal.
struct ArchiveRecords {
    /// Per member that has a descriptor or field record, in archive order.
    descriptors: Vec<Result<(Option<RuntimeAbiDescriptorV2>, Option<ObjectFieldAbiDescriptorV1>), String>>,
    /// Per entry ABI record: whether it equals the supported one.
    entries: Vec<bool>,
    /// Whether each owned Array capability record matches the generated profile.
    owned_array_profiles: Vec<bool>,
    counted_map_residences: Vec<bool>,
}

impl ArchiveRecords {
    fn read(archive: &mut RuntimeArchive) -> Result<Self, String> {
        let mut records = Self {
            descriptors: Vec::new(),
            entries: Vec::new(),
            owned_array_profiles: Vec::new(),
            counted_map_residences: Vec::new(),
        };
        archive.visit_member_sections(
            [
                SECTION_NAME.as_bytes(), b".nyash.object_field_abi.v1",
                b".nyash.entry_abi.v1", b".nyash.array_owned_profile.v1",
                NYRT_MAP_COUNTED_ARCHIVE_SECTION_V1.as_bytes(),
            ],
            |[descriptor, field, entry, owned_array, counted_map]| {
                let descriptor = descriptor?;
                let member = (|| {
                    let descriptor = descriptor.as_deref().map(decode_descriptor).transpose()?;
                    let field = field?.as_deref().map(ObjectFieldAbiDescriptorV1::decode).transpose()?;
                    Ok((descriptor, field))
                })();
                if !matches!(member, Ok((None, None))) { records.descriptors.push(member); }
                if let Some(record) = entry? {
                    records.entries.push(record == b"NYENTRY1\x01\x00\x00\x00\x01\x00\x00\x00");
                }
                for (section, records) in [
                    (owned_array, &mut records.owned_array_profiles),
                    (counted_map, &mut records.counted_map_residences),
                ] {
                    match section {
                        Ok(None) => {},
                        Ok(Some(record)) => records.push(
                            record == NYRT_ARRAY_OWNED_PROFILE_COUNTED_MAP_V1.to_le_bytes(),
                        ),
                        Err(_) => records.push(false),
                    }
                }
                Ok(())
            },
        )?;
        Ok(records)
    }

    /// The one retained descriptor and the optional object field ABI.
    fn runtime_abi(&self, archive: &Path)
        -> Result<(RuntimeAbiDescriptorV2, Option<ObjectFieldAbiDescriptorV1>), String> {
        let (mut found, mut fields) = (Vec::new(), Vec::new());
        for member in &self.descriptors {
            let (descriptor, field) = member.clone()?;
            found.extend(descriptor);
            fields.extend(field);
        }
        if fields.len() > 1 { return Err("duplicate object field ABI sections".into()); }
        match found.len() {
            1 => Ok((found.remove(0), fields.pop())),
            0 => Err(format!(
                "runtime archive {} has no {SECTION_NAME} section",
                archive.display()
            )),
            _ => Err(format!(
                "runtime archive {} has duplicate {SECTION_NAME} sections",
                archive.display()
            )),
        }
    }

    /// The entry owner emits this contract independently of Fault layout.
    fn entry_abi(&self) -> Result<(), String> {
        if self.entries.contains(&false) {
            return Err("unsupported lifecycle entry ABI record".to_owned());
        }
        if self.entries.len() != 1 {
            return Err(format!(
                "lifecycle archive requires exactly one entry ABI record; found {}",
                self.entries.len()
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
fn read_runtime_abi_descriptors(archive: &Path)
    -> Result<(RuntimeAbiDescriptorV2, Option<ObjectFieldAbiDescriptorV1>), String> {
    ArchiveRecords::read(&mut RuntimeArchive::open(archive)?)?.runtime_abi(archive)
}

#[cfg(test)]
fn require_lifecycle_entry_abi(archive: &Path) -> Result<(), String> {
    ArchiveRecords::read(&mut RuntimeArchive::open(archive)?)?.entry_abi()
}

fn decode_descriptor(bytes: &[u8]) -> Result<RuntimeAbiDescriptorV2, String> {
    if bytes.len() != RECORD_SIZE {
        return Err("runtime ABI descriptor has unexpected length".to_owned());
    }
    if &bytes[..8] != MAGIC {
        return Err("runtime ABI descriptor has invalid magic".to_owned());
    }
    if u32_at(bytes, 8)? != RECORD_SIZE as u32 || u32_at(bytes, 12)? != 2 {
        return Err("runtime ABI descriptor has unsupported revision".to_owned());
    }
    let target_len = u32_at(bytes, 16)? as usize;
    if target_len == 0 || target_len >= TARGET_CAPACITY {
        return Err("runtime ABI descriptor has invalid target length".to_owned());
    }
    let target = std::str::from_utf8(&bytes[72..72 + target_len])
        .map_err(|_| "runtime ABI descriptor target is not UTF-8")?
        .to_owned();
    if bytes[72 + target_len..72 + TARGET_CAPACITY]
        .iter()
        .any(|byte| *byte != 0)
    {
        return Err("runtime ABI descriptor target padding is nonzero".to_owned());
    }
    let descriptor = RuntimeAbiDescriptorV2 {
        target_triple: target,
        endian: u32_at(bytes, 20)?,
        pointer_width: u32_at(bytes, 24)?,
        fault_abi_version: u32_at(bytes, 28)?,
        status_abi_version: u32_at(bytes, 32)?,
        diagnostic_size: u32_at(bytes, 36)?,
        diagnostic_align: u32_at(bytes, 40)?,
        diagnostic_site_offset: u32_at(bytes, 44)?,
        diagnostic_details_offset: u32_at(bytes, 48)?,
        diagnostic_message_offset: u32_at(bytes, 52)?,
        frame_size: u32_at(bytes, 56)?,
        frame_align: u32_at(bytes, 60)?,
        frame_primary_offset: u32_at(bytes, 64)?,
        frame_suppressed_offset: u32_at(bytes, 68)?,
        map_size: u32_at(bytes, 200)?,
        map_align: u32_at(bytes, 204)?,
        map_revision: u32_at(bytes, 208)?,
        key_size: u32_at(bytes, 212)?,
        key_align: u32_at(bytes, 216)?,
        key_revision: u32_at(bytes, 220)?,
        outcome_size: u32_at(bytes, 224)?,
        outcome_align: u32_at(bytes, 228)?,
        outcome_revision: u32_at(bytes, 232)?,
    };
    if descriptor.endian != 1
        || !matches!(descriptor.pointer_width, 4 | 8)
        || descriptor.fault_abi_version != 1
        || descriptor.status_abi_version != 1
        || descriptor.diagnostic_size == 0
        || descriptor.frame_size == 0
        || !descriptor.diagnostic_align.is_power_of_two()
        || !descriptor.frame_align.is_power_of_two()
        || descriptor.diagnostic_site_offset >= descriptor.diagnostic_size
        || descriptor.diagnostic_details_offset >= descriptor.diagnostic_size
        || descriptor.diagnostic_message_offset >= descriptor.diagnostic_size
        || descriptor.frame_primary_offset >= descriptor.frame_size
        || descriptor.frame_suppressed_offset >= descriptor.frame_size
    {
        return Err("runtime ABI descriptor has inconsistent layout values".to_owned());
    }
    for (size, align, revision) in [
        (
            descriptor.map_size,
            descriptor.map_align,
            descriptor.map_revision,
        ),
        (
            descriptor.key_size,
            descriptor.key_align,
            descriptor.key_revision,
        ),
        (
            descriptor.outcome_size,
            descriptor.outcome_align,
            descriptor.outcome_revision,
        ),
    ] {
        if size == 0 || !align.is_power_of_two() || size % align != 0 || revision != 1 {
            return Err("runtime ABI descriptor has inconsistent opaque layout".into());
        }
    }
    Ok(descriptor)
}

fn c_string_at(bytes: &[u8], offset: usize) -> Result<&str, String> {
    let rest = bytes
        .get(offset..)
        .ok_or("runtime descriptor ELF name offset is invalid")?;
    let end = rest
        .iter()
        .position(|byte| *byte == 0)
        .ok_or("runtime descriptor ELF name is unterminated")?;
    std::str::from_utf8(&rest[..end])
        .map_err(|_| "runtime descriptor ELF name is not UTF-8".to_owned())
}
fn u16_at(bytes: &[u8], offset: usize) -> Result<u16, String> {
    let value = bytes
        .get(offset..offset + 2)
        .ok_or("runtime descriptor is truncated")?;
    Ok(u16::from_le_bytes([value[0], value[1]]))
}
fn u32_at(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let value = bytes
        .get(offset..offset + 4)
        .ok_or("runtime descriptor is truncated")?;
    Ok(u32::from_le_bytes(
        value.try_into().expect("fixed four-byte slice"),
    ))
}
fn u64_at(bytes: &[u8], offset: usize) -> Result<u64, String> {
    let value = bytes
        .get(offset..offset + 8)
        .ok_or("runtime descriptor is truncated")?;
    Ok(u64::from_le_bytes(
        value.try_into().expect("fixed eight-byte slice"),
    ))
}

#[cfg(test)]
#[path = "runtime_abi_descriptor_tests.rs"]
mod tests;
