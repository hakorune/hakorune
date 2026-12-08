mod config;
mod error_reporter;
mod library;
mod metadata;
mod singletons;
mod specs;
mod util;

use super::host_bridge::BoxInvokeFn;
use super::types::{LoadedPluginV2, PluginBoxMetadata, PluginHandleInner};
use crate::bid::BidResult;
use crate::box_callable::BoxCallableRegistry;
use crate::box_trait::NyashBox;
use crate::config::nyash_toml_v2::{LibraryDefinition, NyashConfigV2};
pub(super) use specs::LoadedBoxSpec;
pub(super) use library::load_checked_library;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

pub struct PluginLoaderV2 {
    pub(super) plugins: RwLock<HashMap<String, Arc<LoadedPluginV2>>>,
    pub config: Option<NyashConfigV2>,
    pub(super) config_toml: Option<toml::Value>,
    pub(super) config_path: Option<String>,
    pub(super) singletons: RwLock<HashMap<(String, String), Arc<PluginHandleInner>>>,
    pub(super) box_specs: RwLock<HashMap<(String, String), LoadedBoxSpec>>,
}

impl PluginLoaderV2 {
    pub fn new() -> Self {
        Self {
            plugins: RwLock::new(HashMap::new()),
            config: None,
            config_toml: None,
            config_path: None,
            singletons: RwLock::new(HashMap::new()),
            box_specs: RwLock::new(HashMap::new()),
        }
    }

    pub fn load_config(&mut self, config_path: &str) -> BidResult<()> {
        config::load_config(self, config_path)
    }

    pub fn config_snapshot(&self) -> (Option<NyashConfigV2>, Option<toml::Value>, Option<String>) {
        (
            self.config.clone(),
            self.config_toml.clone(),
            self.config_path.clone(),
        )
    }

    pub fn load_all_plugins(&self) -> BidResult<()> {
        library::load_all_plugins(self)
    }

    pub fn load_plugin_direct(&self, lib_name: &str, lib_def: &LibraryDefinition) -> BidResult<()> {
        library::load_plugin(self, lib_name, lib_def)
    }

    pub fn box_invoke_fn_for_type_id(&self, type_id: u32) -> Option<BoxInvokeFn> {
        metadata::box_invoke_fn_for_type_id(self, type_id)
    }

    pub fn metadata_for_type_id(&self, type_id: u32) -> Option<PluginBoxMetadata> {
        metadata::metadata_for_type_id(self, type_id)
    }

    pub fn construct_existing_instance(
        &self,
        type_id: u32,
        instance_id: u32,
    ) -> Option<Box<dyn NyashBox>> {
        metadata::construct_existing_instance(self, type_id, instance_id)
    }

    pub fn ingest_box_specs_from_nyash_box(
        &self,
        lib_name: &str,
        box_names: &[String],
        nyash_box_toml_path: &std::path::Path,
    ) {
        specs::ingest_box_specs_from_nyash_box(self, lib_name, box_names, nyash_box_toml_path);
    }

    pub fn extern_call(
        &self,
        iface_name: &str,
        method_name: &str,
        args: &[Box<dyn NyashBox>],
    ) -> BidResult<Option<Box<dyn NyashBox>>> {
        super::extern_functions::extern_call(iface_name, method_name, args)
    }

    pub fn export_box_callables(&self) -> BidResult<Vec<super::PluginCallableExport>> {
        super::route_resolver::export_box_callable_contracts(self)
    }

    pub fn box_callable_registry_snapshot(&self) -> BidResult<BoxCallableRegistry> {
        super::box_callable_registry::build_snapshot(self)
    }

    pub fn box_callable_lifecycle_registry_snapshot_for_lib(
        &self,
        lib_name: &str,
        box_type: &str,
    ) -> BidResult<BoxCallableRegistry> {
        super::box_callable_registry::build_lifecycle_snapshot_for_lib(self, lib_name, box_type)
    }
}
