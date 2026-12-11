//! Method resolution system for plugin loader v2
//!
//! This module exposes metadata queries for plugin methods.

use crate::runtime::plugin_loader_v2::enabled::PluginLoaderV2;

impl PluginLoaderV2 {
    /// Check if a method returns a Result type
    pub fn method_returns_result(&self, box_type: &str, method_name: &str) -> bool {
        super::method_route_plan::resolve_method_call_plan(self, box_type, method_name, 0)
            .map(|plan| plan.returns_result)
            .unwrap_or(false)
    }
}
