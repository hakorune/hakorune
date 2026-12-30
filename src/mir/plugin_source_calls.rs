//! Exact source calls selected from typed external declarations before ordinary New admission.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::Arc;

use hakorune_runtime::box_callable::model::{PluginCallableDeclarationV1, PluginValueTypeV1};
use hakorune_runtime::box_callable::providers::plugin_declarations::{
    resolve_plugin_toml, SelectedPluginConfigV1,
};
use hakorune_runtime::box_callable::{BoxCallableKey, BoxCallableRegistry, BoxCallableRole};
use crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticBatchV1;
use crate::mir::resolved_semantics::source_value_flow::SourceValueOriginV1;
use crate::mir::resolved_semantics::{BindingRefV1, SourceExprSiteV1, SourcePathSegmentV1};

use crate::parser::{ParserOrdinaryBoxSourceCoverageV1, ParserOrdinaryBoxSourceRowV1};

#[derive(Debug)]
pub(crate) enum NewSourceTargetV1 {
    Ordinary(ParserOrdinaryBoxSourceRowV1),
    SelectedExternal,
    Static,
    Builtin,
    Missing { can_select_external: bool },
    Duplicate,
}

impl NewSourceTargetV1 {
    pub(crate) fn from_declarations(coverage: &ParserOrdinaryBoxSourceCoverageV1, class: &str) -> Self {
        if coverage.declares_static_box(class) {
            return Self::Static;
        }
        match coverage.row_for(class) {
            Ok(Some(row)) => Self::Ordinary(row.clone()),
            Err(_) => Self::Duplicate,
            Ok(None) if coverage.declares_non_ordinary_box(class) => Self::Missing { can_select_external: false },
            Ok(None) if hakorune_runtime::box_trait::is_builtin_box(class) => Self::Builtin,
            Ok(None) => Self::Missing { can_select_external: true },
        }
    }
}

pub(crate) type NewSourceTargetsV1 = BTreeMap<SourceExprSiteV1, NewSourceTargetV1>;

pub(crate) type PluginSourceCallsV1 = BTreeMap<SourceExprSiteV1, PluginSourceCallV1>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PluginSourceCallV1 {
    pub(crate) config: Arc<PathBuf>,
    pub(crate) registry: Arc<BoxCallableRegistry>,
    pub(crate) declaration: Arc<PluginCallableDeclarationV1>,
    /// The exact Home acquired by this birth or borrowed by this method.
    pub(crate) binding: BindingRefV1,
    pub(crate) receiver_site: Option<SourceExprSiteV1>,
    pub(crate) write: Option<PluginResultWriteV1>,
    pub(crate) fini: Arc<PluginCallableDeclarationV1>,
}

impl PluginSourceCallV1 {
    /// A birth's Fault cleanup belongs to the birth alone; a method's is shared Home cleanup.
    pub(crate) fn owns_fault_cleanup(&self) -> bool {
        self.receiver_site.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PluginResultWriteV1 {
    pub(crate) binding: BindingRefV1,
    pub(crate) target: Option<SourceExprSiteV1>,
}

impl From<crate::mir::resolved_semantics::ResolvedLocalWriteV1<'_>> for PluginResultWriteV1 {
    fn from(write: crate::mir::resolved_semantics::ResolvedLocalWriteV1<'_>) -> Self {
        Self { binding: write.binding, target: write.replacement.map(|row| row.target_site().clone()) }
    }
}

pub(super) fn issue_local_new_targets_v1(
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    eligible: impl Fn(u32) -> bool,
) -> Result<(BTreeMap<u32, NewSourceTargetsV1>, BTreeMap<u32, PluginSourceCallsV1>), String> {
    let mut targets_by_slot = BTreeMap::new();
    let mut calls_by_slot = BTreeMap::new();
    let plugins_enabled = !hakorune_runtime::config::env::disable_plugins();
    let coverage = batch.ordinary_box_coverage();
    let mut config = None;
    let mut registry = None;
    let result = batch
        .try_for_each_lowering_input(|slot, input| {
            let function = input.core();
            let expressions = function.expression_source();
            let mut targets = NewSourceTargetsV1::new();
            let mut calls = PluginSourceCallsV1::new();
            let writes: BTreeMap<_, _> = function.local_value_writes(input.body_shape())
                .filter(|write| write.is_direct_root()).map(|write| (write.value, write)).collect();
            for write in writes.values().copied() {
                let Some(new) = expressions.construction(write.value) else { continue };
                let name = new.class();
                let target = NewSourceTargetV1::from_declarations(coverage, name);
                let selected = (plugins_enabled && eligible(slot)
                    && matches!(target, NewSourceTargetV1::Missing { can_select_external: true }))
                    .then(|| config.get_or_insert_with(compilation_config).as_ref())
                    .flatten()
                    .filter(|(_, selected)| selected.declares_box(name));
                let Some((path, selected)) = selected else {
                    targets.insert(write.value.clone(), target);
                    continue;
                };
                targets.insert(write.value.clone(), NewSourceTargetV1::SelectedExternal);
                let registry =
                    match registry.get_or_insert_with(|| selected.declarations().map(Arc::new)) {
                        Ok(registry) => registry,
                        Err(error) => return ControlFlow::Break(error.clone()),
                    };
                let site = new.site();
                if !new.arguments().is_empty() || !new.field_initializers().is_empty() {
                    return ControlFlow::Break(format!(
                        "plugin/unsupported-birth {} at {site:?}",
                        new.class()
                    ));
                }
                let binding = write.binding;
                if function.declaration_binding(write.declaration) != Some(binding) {
                    return ControlFlow::Break(format!("plugin/birth-binding at {site:?}"));
                }
                let find = |role, selector| lookup(registry, new.class(), role, selector);
                let (Some(declaration), Some(fini)) = (
                    find(BoxCallableRole::Birth, "birth"),
                    find(BoxCallableRole::Fini, "fini"),
                ) else {
                    return ControlFlow::Break(format!(
                        "plugin/missing-lifecycle {} at {site:?}",
                        new.class()
                    ));
                };
                calls.insert(
                    site.clone(),
                    PluginSourceCallV1 {
                        config: Arc::clone(path),
                        registry: Arc::clone(registry),
                        declaration: Arc::new(declaration.clone()),
                        binding,
                        receiver_site: None,
                        write: Some(write.into()),
                        fini: Arc::new(fini.clone()),
                    },
                );
            }
            targets_by_slot.insert(slot, targets);
            if calls.is_empty() {
                return ControlFlow::Continue(());
            }
            let Some(flow) = expressions.value_flow() else {
                return ControlFlow::Break("plugin/source-value-flow-missing".into());
            };
            for (site, method) in function.method_calls() {
                let Some((binding, read)) = flow.read_at(method.receiver_site()) else {
                    continue;
                };
                let Some(SourceValueOriginV1::Expression(origin)) = flow.origin(read) else {
                    continue;
                };
                let Some(birth) = calls.get(origin).filter(|birth| birth.binding == binding) else {
                    continue;
                };
                let name = &birth.declaration.box_name;
                let write = writes.get(site).copied().map(PluginResultWriteV1::from);
                let supported_position = write.is_some()
                    || matches!(site.node().segments(), [SourcePathSegmentV1::Body(_)]);
                let declaration = (method.arity() == 0 && supported_position)
                    .then(|| lookup(&birth.registry, name, BoxCallableRole::Method, method.selector()))
                    .flatten()
                    .filter(|row| row.result == PluginValueTypeV1::I64);
                let Some(declaration) = declaration else {
                    return ControlFlow::Break(format!(
                        "plugin/unsupported-method {}/{name}.{} at {site:?}",
                        birth.declaration.provider,
                        method.selector()
                    ));
                };
                calls.insert(
                    site.clone(),
                    PluginSourceCallV1 {
                        declaration: Arc::new(declaration.clone()),
                        receiver_site: Some(method.receiver_site().clone()),
                        write,
                        ..birth.clone()
                    },
                );
            }
            let receiver_sites: BTreeSet<_> = calls.values()
                .filter_map(|call| call.receiver_site.as_ref()).collect();
            let plugin_bindings: BTreeSet<_> = calls.values().map(|call| call.binding).collect();
            if let Some((site, _)) = function.variable_refs().find(|(site, reference)| {
                matches!(reference, crate::mir::resolved_semantics::ResolvedLexicalRefV1::Local(binding)
                    if plugin_bindings.contains(binding) && !receiver_sites.contains(site))
            }) {
                return ControlFlow::Break(format!("plugin/unsupported-handle-use at {site:?}"));
            }
            calls_by_slot.insert(slot, calls);
            ControlFlow::Continue(())
        })
        .map_err(|issue| format!("plugin/source-loan {issue:?}"))?;
    match result {
        ControlFlow::Continue(()) => Ok((targets_by_slot, calls_by_slot)),
        ControlFlow::Break(error) => Err(error),
    }
}

fn compilation_config() -> Option<(Arc<PathBuf>, SelectedPluginConfigV1)> {
    let config = SelectedPluginConfigV1::load(std::path::Path::new(&resolve_plugin_toml())).ok()?;
    Some((Arc::new(config.path().into()), config))
}

fn lookup<'a>(
    registry: &'a BoxCallableRegistry,
    name: &str,
    role: BoxCallableRole,
    selector: &str,
) -> Option<&'a PluginCallableDeclarationV1> {
    let key = BoxCallableKey::new(name, role, selector, 0);
    registry.get_entry(&key)?.plugin_declaration.as_ref()
}
