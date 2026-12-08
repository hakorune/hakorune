//! Exact source calls selected from typed external declarations before ordinary New admission.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::Arc;

use crate::box_callable::model::{PluginCallableDeclarationV1, PluginValueTypeV1};
use crate::box_callable::providers::plugin_declarations::{
    resolve_plugin_toml, SelectedPluginConfigV1,
};
use crate::box_callable::{BoxCallableKey, BoxCallableRegistry, BoxCallableRole};
use crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticBatchV1;
use crate::mir::resolved_semantics::source_value_flow::SourceValueOriginV1;
use crate::mir::resolved_semantics::{BindingRefV1, SourceExprSiteV1, SourcePathSegmentV1};

pub(crate) type PluginSourceCallsV1 = BTreeMap<SourceExprSiteV1, PluginSourceCallV1>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PluginSourceCallV1 {
    pub(crate) config: Arc<PathBuf>,
    pub(crate) registry: Arc<BoxCallableRegistry>,
    pub(crate) declaration: Arc<PluginCallableDeclarationV1>,
    /// The exact Home acquired by this birth or borrowed by this method.
    pub(crate) binding: BindingRefV1,
    pub(crate) receiver_site: Option<SourceExprSiteV1>,
    pub(crate) fini: Arc<PluginCallableDeclarationV1>,
}

pub(super) fn issue_plugin_source_calls_v1(
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    eligible: impl Fn(u32) -> bool,
) -> Result<BTreeMap<u32, PluginSourceCallsV1>, String> {
    let mut by_slot = BTreeMap::new();
    if crate::config::env::disable_plugins() {
        return Ok(by_slot);
    }
    let mut config = None;
    let mut registry = None;
    let result = batch
        .try_for_each_lowering_input(|slot, input| {
            if !eligible(slot) {
                return ControlFlow::Continue(());
            }
            let function = input.function();
            let expressions = function.expression_source();
            let candidates: Vec<_> = expressions
                .initializers()
                .filter_map(|row| {
                    let site = row.initializer_site()?;
                    if !matches!(
                        site.node().segments(),
                        [
                            SourcePathSegmentV1::Body(_),
                            SourcePathSegmentV1::Initializer(_)
                        ]
                    ) {
                        return None;
                    }
                    let new = expressions.construction(site)?;
                    let name = new.class();
                    (!batch.ordinary_box_coverage().declares_box(name)
                        && !crate::box_trait::is_builtin_box(name))
                    .then_some((row, new))
                })
                .collect();
            if candidates.is_empty() {
                return ControlFlow::Continue(());
            }
            let Some((path, selected)) = config.get_or_insert_with(compilation_config) else {
                return ControlFlow::Continue(());
            };
            let mut calls = BTreeMap::new();
            for (initializer, new) in candidates {
                if !selected.declares_box(new.class()) {
                    continue;
                }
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
                let binding = initializer.binding();
                if function.declaration_binding(initializer.declaration_site()) != Some(binding) {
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
                        fini: Arc::new(fini.clone()),
                    },
                );
            }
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
                let supported_position = matches!(site.node().segments(),
                    [SourcePathSegmentV1::Body(_)]
                    | [SourcePathSegmentV1::Body(_), SourcePathSegmentV1::Initializer(_)]);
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
            by_slot.insert(slot, calls);
            ControlFlow::Continue(())
        })
        .map_err(|issue| format!("plugin/source-loan {issue:?}"))?;
    match result {
        ControlFlow::Continue(()) => Ok(by_slot),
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
