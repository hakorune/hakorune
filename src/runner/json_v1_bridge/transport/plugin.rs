//! Bind the portable declaration rows to the selected target without source.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;

use super::shape::{array, error, fields, id, string, transport_type};
use hakorune_runtime::box_callable::model::PluginCallableDeclarationV1;
use hakorune_runtime::box_callable::providers::plugin_declarations::{
    resolve_plugin_toml, SelectedPluginConfigV1,
};
use hakorune_runtime::box_callable::{BoxCallableKey, BoxCallableRegistry, BoxCallableRole};
use crate::mir::instruction::PluginInvokeV1;
use crate::mir::instruction::plugin_wire;
use crate::mir::{MirType, ValueId};

pub(super) fn value_type(value: &Value) -> Result<MirType, String> {
    if value["kind"] == "handle" {
        fields(value, &["kind", "box_type"], &[])?;
        let name = string(value, "box_type")?;
        if name.is_empty() {
            return Err(error("empty-handle-type"));
        }
        Ok(MirType::Box(name.to_owned()))
    } else {
        transport_type(value, true)
    }
}

pub(super) struct PluginTable {
    config: Arc<PathBuf>,
    registry: Arc<BoxCallableRegistry>,
    declarations: Vec<Arc<PluginCallableDeclarationV1>>,
    used: BTreeSet<usize>,
}

impl PluginTable {
    pub(super) fn bind(
        document: &Value,
        executable: bool,
        source: Option<&PluginInvokeV1>,
    ) -> Result<Option<Self>, String> {
        if document.get("plugin_declarations").is_none() {
            return Ok(None);
        }
        let rows = array(document, "plugin_declarations")?;
        if !executable || rows.is_empty() {
            return Err(error("plugin-declaration-table"));
        }
        let (config, registry) = if let Some(source) = source {
            (Arc::clone(&source.config), Arc::clone(&source.registry))
        } else {
            if hakorune_runtime::config::env::disable_plugins() {
                return Err(error("plugins-disabled"));
            }
            let selection = SelectedPluginConfigV1::load(Path::new(&resolve_plugin_toml()))?;
            (Arc::new(selection.path().to_path_buf()), Arc::new(selection.declarations()?))
        };
        let mut seen = BTreeSet::new();
        let mut declarations = Vec::with_capacity(rows.len());
        for row in rows {
            let provider = string(row, "provider")?;
            let box_name = string(row, "box")?;
            let selector = string(row, "selector")?;
            let role_id = id(row, "role")?;
            let role = match role_id {
                1 => BoxCallableRole::Birth,
                2 => BoxCallableRole::Method,
                3 => BoxCallableRole::Fini,
                _ => return Err(error("plugin-role")),
            };
            if !plugin_wire::is_portable_provider(provider)
                || !seen.insert((box_name, role_id, selector))
            {
                return Err(error("plugin-declaration-identity"));
            }
            let selected = registry.get_entry(&BoxCallableKey::new(box_name, role, selector, 0))
                .and_then(|entry| entry.plugin_declaration.as_ref())
                .ok_or_else(|| error("plugin-declaration-unselected"))?;
            if plugin_wire::declaration(selected)? != *row {
                return Err(error("plugin-declaration-mismatch"));
            }
            declarations.push(Arc::new(selected.clone()));
        }
        Ok(Some(Self { config, registry, declarations, used: BTreeSet::new() }))
    }

    pub(super) fn operation(&mut self, row: &Value) -> Result<PluginInvokeV1, String> {
        fields(row, &["kind", "declaration", "role", "receiver", "arguments"], &[])?;
        let index = id(row, "declaration")? as usize;
        let declaration = self.declarations.get(index)
            .ok_or_else(|| error("plugin-declaration-index"))?;
        let role = id(row, "role")?;
        let expected_role = match declaration.role {
            BoxCallableRole::Birth => 1,
            BoxCallableRole::Method => 2,
            BoxCallableRole::Fini => 3,
            _ => return Err(error("plugin-role")),
        };
        if role != expected_role || !array(row, "arguments")?.is_empty() {
            return Err(error("plugin-operation-signature"));
        }
        let call = PluginInvokeV1 {
            config: Arc::clone(&self.config),
            registry: Arc::clone(&self.registry),
            declaration: Arc::clone(declaration),
            receiver: if row["receiver"].is_null() { None } else { Some(ValueId::new(id(row, "receiver")?)) },
        };
        if !call.has_checked_signature() {
            return Err(error("plugin-operation-signature"));
        }
        self.used.insert(index);
        Ok(call)
    }

    pub(super) fn verify_used(&self) -> Result<(), String> {
        if self.used.len() != self.declarations.len() {
            return Err(error("plugin-declaration-unused"));
        }
        Ok(())
    }
}
