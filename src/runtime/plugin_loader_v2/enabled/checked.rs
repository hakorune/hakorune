//! Checked execution of the exact external declarations selected for an artifact.
use super::host_bridge::{invoke_alloc_box, BoxInvokeFn};
use super::loader::{load_checked_library, PluginLoaderV2};
use super::types::{NyashTypeBoxFfi, PluginBoxV2, PluginHandleInner};
use crate::box_callable::model::{PluginCallableDeclarationV1, PluginValueTypeV1};
use crate::box_callable::providers::plugin_declarations::selected_plugin_declarations_v1;
use crate::box_callable::{BoxCallableKey, BoxCallableRegistry, BoxCallableRole};
use crate::box_trait::NyashBox;
use crate::config::nyash_toml_v2::LibraryDefinition;
use crate::runtime::{host_handles, plugin_ffi_common};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::ffi::{CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckedPluginFault {
    Arguments = 1,
    Artifact = 2,
    Declaration = 3,
    Receiver = 4,
    Method = 5,
    Result = 6,
    HostHandle = 7,
    Fini = 8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckedRole {
    Prepare,
    Birth,
    Method,
    Release,
}

pub struct CheckedRequest<'a> {
    pub provider: &'a str,
    pub config: &'a Path,
    pub library: &'a Path,
    pub artifact_sha256: &'a str,
    pub box_name: &'a str,
    pub selector: &'a str,
    pub abi_version: u32,
    pub type_id: u32,
    pub method_id: u32,
    pub role: CheckedRole,
    pub result: PluginValueTypeV1,
    pub receiver: Option<u64>,
}

pub fn artifact_sha256(path: &Path) -> Result<String, std::io::Error> {
    let bytes = std::fs::read(path)?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

struct LoadedTarget {
    invoke: BoxInvokeFn,
    fini_id: u32,
    provider: String,
    box_name: String,
    artifact_sha256: String,
}

struct CheckedLoadset {
    config: PathBuf,
    registry: BoxCallableRegistry,
    loader: PluginLoaderV2,
    targets: BTreeMap<u32, LoadedTarget>,
}

static SELECTED: OnceLock<Mutex<Option<CheckedLoadset>>> = OnceLock::new();

pub fn invoke(request: CheckedRequest<'_>) -> Result<i64, CheckedPluginFault> {
    use CheckedPluginFault as Fault;
    let mut state = SELECTED
        .get_or_init(|| Mutex::new(None))
        .lock()
        .map_err(|_| Fault::Declaration)?;
    if request.role == CheckedRole::Prepare && state.is_none() {
        let registry = selected_plugin_declarations_v1(request.config).map_err(|error| {
            eprintln!("[plugin/selected] {}: {error}", request.provider);
            Fault::Declaration
        })?;
        *state = Some(CheckedLoadset {
            config: request.config.into(),
            registry,
            loader: PluginLoaderV2::new(),
            targets: BTreeMap::new(),
        });
    }
    let state = state.as_mut().ok_or(Fault::Declaration)?;
    state.invoke(&request)
}

impl CheckedLoadset {
    fn invoke(&mut self, request: &CheckedRequest<'_>) -> Result<i64, CheckedPluginFault> {
        use CheckedPluginFault as Fault;
        let role = match request.role {
            CheckedRole::Prepare | CheckedRole::Birth => BoxCallableRole::Birth,
            CheckedRole::Method => BoxCallableRole::Method,
            CheckedRole::Release => BoxCallableRole::Fini,
        };
        let key = BoxCallableKey::new(request.box_name, role, request.selector, 0);
        let declaration = self
            .registry
            .get_entry(&key)
            .and_then(|entry| entry.plugin_declaration.as_ref())
            .ok_or(Fault::Declaration)?;
        if self.config != request.config
            || declaration.provider != request.provider
            || declaration.library != request.library
            || declaration.abi_version != request.abi_version
            || declaration.type_id != request.type_id
            || declaration.method_id != request.method_id
            || declaration.result != request.result
            || !declaration.arguments.is_empty()
        {
            return Err(Fault::Declaration);
        }
        if request.role == CheckedRole::Prepare {
            if !self.targets.contains_key(&request.type_id) {
                let target = self.prepare(request)?;
                self.targets.insert(request.type_id, target);
            }
        }
        let target = self
            .targets
            .get(&request.type_id)
            .ok_or(Fault::Declaration)?;
        if target.provider != request.provider
            || target.box_name != request.box_name
            || target.artifact_sha256 != request.artifact_sha256
        {
            return Err(Fault::Declaration);
        }
        match request.role {
            CheckedRole::Prepare => Ok(0),
            CheckedRole::Birth => target.birth(request.type_id, declaration.method_id),
            CheckedRole::Method => {
                target.method(request.type_id, request.receiver, declaration.method_id)
            }
            CheckedRole::Release => target.release(request.type_id, request.receiver),
        }
    }

    fn prepare(&self, request: &CheckedRequest<'_>) -> Result<LoadedTarget, CheckedPluginFault> {
        use CheckedPluginFault as Fault;
        // The physical manifest is fixed at link time. Never search another
        // directory or use a same-name artifact when the selected file is missing.
        if !request.library.is_absolute()
            || artifact_sha256(request.library).ok().as_deref() != Some(request.artifact_sha256)
        {
            return Err(Fault::Artifact);
        }
        let library = LibraryDefinition {
            boxes: vec![request.box_name.to_string()],
            path: request.library.to_str().ok_or(Fault::Artifact)?.into(),
        };
        let already_loaded = self
            .loader
            .plugins
            .read()
            .map_err(|_| Fault::Artifact)?
            .contains_key(request.provider);
        if !already_loaded {
            // Load the selected provider once, with every Box selected from that provider.
            let boxes = self
                .registry
                .iter_entries()
                .filter_map(|(_, entry)| {
                    let row = entry.plugin_declaration.as_ref()?;
                    (row.provider == request.provider && row.role == BoxCallableRole::Birth)
                        .then(|| row.box_name.clone())
                })
                .collect();
            load_checked_library(
                &self.loader,
                request.provider,
                &LibraryDefinition { boxes, ..library },
                request.library,
            )
            .map_err(|_| Fault::Artifact)?;
        }
        let plugins = self.loader.plugins.read().map_err(|_| Fault::Artifact)?;
        let loaded = plugins.get(request.provider).ok_or(Fault::Artifact)?;
        let symbol = CString::new(format!("nyash_typebox_{}", request.box_name))
            .map_err(|_| Fault::Declaration)?;
        // The existing loader owns the library for the lifetime of the loadset.
        let descriptor = unsafe {
            loaded
                ._lib
                .get::<&NyashTypeBoxFfi>(symbol.as_bytes_with_nul())
        }
        .map_err(|_| Fault::Declaration)?;
        let descriptor = *descriptor;
        if descriptor.abi_tag != 0x5459_4258
            || usize::from(descriptor.struct_size) < std::mem::size_of::<NyashTypeBoxFfi>()
            || u32::from(descriptor.version) != request.abi_version
            || descriptor.name.is_null()
            || unsafe { CStr::from_ptr(descriptor.name) }.to_bytes() != request.box_name.as_bytes()
        {
            return Err(Fault::Declaration);
        }
        let resolve = descriptor.resolve.ok_or(Fault::Declaration)?;
        let invoke = descriptor.invoke_id.ok_or(Fault::Declaration)?;
        let mut fini = None;
        for row in self
            .registry
            .iter_entries()
            .filter_map(|(_, entry)| entry.plugin_declaration.as_ref())
        {
            if row.provider != request.provider || row.box_name != request.box_name {
                continue;
            }
            verify_loaded_selector(row, resolve)?;
            if row.role == BoxCallableRole::Fini {
                fini = Some(row.method_id);
            }
        }
        Ok(LoadedTarget {
            invoke,
            fini_id: fini.ok_or(Fault::Declaration)?,
            provider: request.provider.into(),
            box_name: request.box_name.into(),
            artifact_sha256: request.artifact_sha256.into(),
        })
    }
}

fn verify_loaded_selector(
    row: &PluginCallableDeclarationV1,
    resolve: extern "C" fn(*const std::os::raw::c_char) -> u32,
) -> Result<(), CheckedPluginFault> {
    let selector =
        CString::new(row.selector.as_str()).map_err(|_| CheckedPluginFault::Declaration)?;
    if resolve(selector.as_ptr()) != row.method_id {
        return Err(CheckedPluginFault::Declaration);
    }
    Ok(())
}

impl LoadedTarget {
    fn birth(&self, type_id: u32, method_id: u32) -> Result<i64, CheckedPluginFault> {
        use CheckedPluginFault as Fault;
        let args = plugin_ffi_common::encode_empty_args();
        let (status, len, bytes) = invoke_alloc_box(self.invoke, method_id, 0, &args);
        if status != 0 {
            return Err(Fault::Method);
        }
        if len < 4 {
            return Err(Fault::Result);
        }
        let id = u32::from_le_bytes(bytes[..4].try_into().expect("fixed output buffer"));
        if id == 0 {
            return Err(Fault::Result);
        }
        let instance = Arc::new(PluginBoxV2 {
            box_type: self.box_name.clone(),
            inner: Arc::new(PluginHandleInner {
                type_id,
                invoke_fn: super::nyash_plugin_invoke_v2_shim,
                invoke_box_fn: Some(self.invoke),
                allow_compat_shim: false,
                instance_id: id,
                fini_method_id: Some(self.fini_id),
                checked: true,
                finalized: false.into(),
            }),
        });
        if len != 4 {
            // Drop owns reclamation once a successful native birth supplied an ID.
            return Err(Fault::Result);
        }
        let handle = host_handles::to_handle_arc(instance);
        if let Ok(value) = i64::try_from(handle) {
            return Ok(value);
        }
        host_handles::drop_handle(handle);
        Err(Fault::HostHandle)
    }

    fn matches(&self, object: &dyn NyashBox, type_id: u32) -> bool {
        object
            .as_any()
            .downcast_ref::<PluginBoxV2>()
            .is_some_and(|plugin| {
                plugin.inner.checked
                    && plugin.inner.type_id == type_id
                    && plugin.box_type == self.box_name
                    && plugin
                        .inner
                        .invoke_box_fn
                        .is_some_and(|f| std::ptr::fn_addr_eq(f, self.invoke))
                    && !plugin.is_finalized()
            })
    }

    fn method(
        &self,
        type_id: u32,
        receiver: Option<u64>,
        method_id: u32,
    ) -> Result<i64, CheckedPluginFault> {
        use CheckedPluginFault as Fault;
        let root = receiver
            .and_then(host_handles::get)
            .ok_or(Fault::Receiver)?;
        if !self.matches(root.as_ref(), type_id) {
            return Err(Fault::Receiver);
        }
        let plugin = root
            .as_any()
            .downcast_ref::<PluginBoxV2>()
            .ok_or(Fault::Receiver)?;
        let args = plugin_ffi_common::encode_empty_args();
        let (status, len, bytes) =
            invoke_alloc_box(self.invoke, method_id, plugin.instance_id(), &args);
        if status != 0 {
            return Err(Fault::Method);
        }
        decode_i32_result(bytes.get(..len).ok_or(Fault::Result)?)
    }

    fn release(&self, type_id: u32, receiver: Option<u64>) -> Result<i64, CheckedPluginFault> {
        use CheckedPluginFault as Fault;
        let root = receiver
            .and_then(|handle| {
                host_handles::take_checked_box(handle, |object| self.matches(object, type_id))
            })
            .ok_or(Fault::Receiver)?;
        let plugin = root
            .as_any()
            .downcast_ref::<PluginBoxV2>()
            .ok_or(Fault::Receiver)?;
        // All calls from the checked lane hold SELECTED. After consuming the
        // last slot no checked method can acquire a new borrow.
        if Arc::strong_count(&root) == 1 && Arc::strong_count(&plugin.inner) == 1 {
            if plugin.inner.finalize_once(false) != Some(0) {
                return Err(Fault::Fini);
            }
        }
        Ok(0)
    }
}

fn decode_i32_result(bytes: &[u8]) -> Result<i64, CheckedPluginFault> {
    let [1, 0, 1, 0, 2, 0, 4, 0, a, b, c, d] = bytes else {
        return Err(CheckedPluginFault::Result);
    };
    Ok(i64::from(i32::from_le_bytes([*a, *b, *c, *d])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_i32_requires_one_typed_value_and_preserves_zero_and_sign() {
        let mut wire = [1, 0, 1, 0, 2, 0, 4, 0, 0, 0, 0, 0];
        assert_eq!(decode_i32_result(&wire), Ok(0));
        wire[8..].copy_from_slice(&i32::MIN.to_le_bytes());
        assert_eq!(decode_i32_result(&wire), Ok(i64::from(i32::MIN)));
        assert_eq!(
            decode_i32_result(&wire[..11]),
            Err(CheckedPluginFault::Result)
        );
        wire[4] = 8;
        assert_eq!(decode_i32_result(&wire), Err(CheckedPluginFault::Result));
    }
}
