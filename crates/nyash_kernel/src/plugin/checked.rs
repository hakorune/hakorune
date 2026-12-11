//! Checked native plugin ingress. Fault recording belongs to the calling MIR Invoke.
use hakorune_runtime::box_callable::model::PluginValueTypeV1;
use hakorune_runtime::runtime::plugin_loader_v2::checked::{
    invoke, CheckedPluginFault, CheckedRequest, CheckedRole,
};
use std::{path::Path, slice, str};

#[repr(C)]
pub struct NyrtPluginSliceV1 {
    bytes: *const u8,
    length: u32,
}

impl NyrtPluginSliceV1 {
    unsafe fn text(&self) -> Option<&str> {
        if self.bytes.is_null() || self.length == 0 {
            return None;
        }
        str::from_utf8(unsafe { slice::from_raw_parts(self.bytes, self.length as usize) }).ok()
    }
}

#[repr(C)]
pub struct NyrtPluginValueV1 {
    kind: u32,
    reserved: u32,
    payload: i64,
}

#[repr(C)]
pub struct NyrtPluginDeclarationV1 {
    provider: NyrtPluginSliceV1,
    library: NyrtPluginSliceV1,
    config: NyrtPluginSliceV1,
    box_name: NyrtPluginSliceV1,
    selector: NyrtPluginSliceV1,
    artifact_sha256: NyrtPluginSliceV1,
    abi_version: u32,
    type_id: u32,
    role: u32,
    method_id: u32,
    parameter_kinds: *const u32,
    parameter_count: u32,
    result_kind: u32,
}

/// # Safety
/// Non-null inputs must point to readable declarations and byte slices.
/// A non-null out pointer must be writable for one value and not alias the inputs.
#[no_mangle]
pub unsafe extern "C" fn nyrt_plugin_invoke_checked_v1(
    declaration: *const NyrtPluginDeclarationV1,
    receiver: i64,
    arguments: *const NyrtPluginValueV1,
    argument_count: u32,
    out: *mut NyrtPluginValueV1,
) -> u32 {
    use CheckedPluginFault as Fault;
    let Some(declaration) = (unsafe { declaration.as_ref() }) else {
        return Fault::Arguments as u32;
    };
    if argument_count != 0
        || !arguments.is_null()
        || declaration.parameter_count != 0
        || !declaration.parameter_kinds.is_null()
    {
        return Fault::Arguments as u32;
    }
    let (role, receiver, kind) = match (declaration.role, receiver, out.is_null()) {
        (0, 0, true) => (CheckedRole::Prepare, None, PluginValueTypeV1::OwnedHandle),
        (1, 0, false) => (CheckedRole::Birth, None, PluginValueTypeV1::OwnedHandle),
        (2, h, false) if h > 0 => (CheckedRole::Method, Some(h as u64), PluginValueTypeV1::I64),
        (3, h, false) if h > 0 => (
            CheckedRole::Release,
            Some(h as u64),
            PluginValueTypeV1::Unit,
        ),
        (2 | 3, h, false) if h <= 0 => return Fault::Receiver as u32,
        _ => return Fault::Arguments as u32,
    };
    let kind_tag = match kind {
        PluginValueTypeV1::Unit => 0,
        PluginValueTypeV1::I64 => 1,
        PluginValueTypeV1::OwnedHandle => 2,
    };
    if kind_tag != declaration.result_kind {
        return Fault::Arguments as u32;
    }
    let inputs = unsafe {
        (
            declaration.provider.text(),
            declaration.library.text(),
            declaration.config.text(),
            declaration.box_name.text(),
            declaration.selector.text(),
            declaration.artifact_sha256.text(),
        )
    };
    let (Some(provider), Some(library), Some(config), Some(box_name), Some(selector), Some(digest)) =
        inputs
    else {
        return Fault::Arguments as u32;
    };
    let request = CheckedRequest {
        provider,
        library: Path::new(library),
        config: Path::new(config),
        box_name,
        selector,
        artifact_sha256: digest,
        abi_version: declaration.abi_version,
        type_id: declaration.type_id,
        method_id: declaration.method_id,
        role,
        result: kind,
        receiver,
    };
    match invoke(request) {
        Ok(payload) => {
            if !out.is_null() {
                unsafe {
                    out.write(NyrtPluginValueV1 {
                        kind: kind_tag,
                        reserved: 0,
                        payload,
                    })
                };
            }
            0
        }
        Err(status) => {
            if role == CheckedRole::Prepare {
                eprintln!(
                    "[plugin/selected] {provider}/{box_name} status={}",
                    status as u32
                );
            }
            status as u32
        }
    }
}
