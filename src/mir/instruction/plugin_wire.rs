//! Shared declaration and operand projection for the two plugin JSON writers.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use hakorune_runtime::box_callable::model::{PluginCallableDeclarationV1, PluginValueTypeV1};
use hakorune_runtime::box_callable::BoxCallableRole;
use crate::mir::instruction::PluginInvokeV1;

pub(crate) fn declaration(row: &PluginCallableDeclarationV1) -> Result<Value, String> {
    let role = match row.role {
        BoxCallableRole::Birth => 1,
        BoxCallableRole::Method => 2,
        BoxCallableRole::Fini => 3,
        _ => return Err("plugin/role".into()),
    };
    let result = match row.result {
        PluginValueTypeV1::Unit => 0,
        PluginValueTypeV1::I64 => 1,
        PluginValueTypeV1::OwnedHandle => 2,
    };
    if !row.arguments.is_empty() {
        return Err("plugin/parameters".into());
    }
    Ok(json!({
        "provider": row.provider, "box": row.box_name, "selector": row.selector,
        "abi": row.abi_version, "type_id": row.type_id, "method_id": row.method_id,
        "role": role, "parameters": [], "result": result,
    }))
}

#[derive(Default)]
pub(crate) struct PluginWireDeclarations {
    calls: Vec<PluginInvokeV1>,
    rows: Vec<Value>,
}

impl PluginWireDeclarations {
    pub(crate) fn operation(&mut self, call: &PluginInvokeV1) -> Result<Value, String> {
        if !call.has_checked_signature() {
            return Err("plugin/signature".into());
        }
        let index = if let Some(index) = self.calls.iter().position(|existing| {
            existing.config == call.config && existing.declaration == call.declaration
        }) {
            index
        } else {
            let index = self.rows.len();
            self.rows.push(declaration(&call.declaration)?);
            self.calls.push(call.clone());
            index
        };
        Ok(json!({
            "kind": "plugin_invoke", "declaration": index, "role": self.rows[index]["role"],
            "receiver": call.receiver.map(|receiver| receiver.0), "arguments": [],
        }))
    }

    pub(crate) fn public_rows(&self) -> Result<&[Value], String> {
        if self.calls.iter().any(|call| !is_portable_provider(&call.declaration.provider)) {
            return Err("plugin/public-provider-identifier".into());
        }
        Ok(&self.rows)
    }

    pub(crate) fn selected_source(&self) -> Option<&PluginInvokeV1> {
        self.calls.first()
    }

    pub(in crate::mir) fn into_physical_rows(self) -> Result<Vec<Value>, String> {
        let mut hashes = BTreeMap::new();
        self.rows
            .into_iter()
            .zip(&self.calls)
            .map(|(mut row, call)| {
                let library = &call.declaration.library;
                let hash = match hashes.entry(library.as_path()) {
                    std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                    std::collections::btree_map::Entry::Vacant(entry) => {
                        let bytes = std::fs::read(library).map_err(|error| {
                            format!("plugin/artifact {}: {error}", call.declaration.provider)
                        })?;
                        entry.insert(format!("{:x}", Sha256::digest(bytes)))
                    }
                };
                row["config"] = json!(path(&call.config, "plugin/config-path")?);
                row["library"] = json!(path(library, "plugin/library-path")?);
                row["artifact_sha256"] = json!(hash);
                Ok(row)
            })
            .collect()
    }
}

pub(crate) fn is_portable_provider(name: &str) -> bool {
    let lowercase = name.to_ascii_lowercase();
    !name.is_empty()
        && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        && !matches!(name, "." | "..")
        && ![".so", ".dll", ".dylib"].iter().any(|suffix| lowercase.ends_with(suffix))
        && !lowercase.contains(".so.")
}

fn path<'a>(path: &'a Path, reason: &str) -> Result<&'a str, String> {
    path.to_str().ok_or_else(|| reason.to_owned())
}
