//! Compile-time declarations for an explicitly selected plugin loadset.
//! The same provider rows are available before the libraries are loaded.

use super::plugin_loader::seed_plugin_exports;
use crate::box_callable::model::{PluginCallableDeclarationV1, PluginValueTypeV1};
use crate::box_callable::{BoxCallableRegistry, BoxCallableRole};
use crate::config::nyash_toml_v2::NyashConfigV2;
use crate::runtime::plugin_loader_v2::PluginCallableExport;
use serde::Deserialize;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

pub(crate) fn resolve_plugin_toml() -> String {
    // Prefer hako.toml, fallback to nyash.toml (check CWD, then HAKO_ROOT)
    let cwd_hako = std::path::Path::new("hako.toml");
    if cwd_hako.exists() {
        return "hako.toml".to_string();
    }
    let cwd_ny = std::path::Path::new("nyash.toml");
    if cwd_ny.exists() {
        return "nyash.toml".to_string();
    }
    if let Some(root) = crate::config::env::hako_root() {
        let p = std::path::Path::new(&root).join("hako.toml");
        if p.exists() {
            return p.to_string_lossy().to_string();
        }
        let p2 = std::path::Path::new(&root).join("nyash.toml");
        if p2.exists() {
            return p2.to_string_lossy().to_string();
        }
    }
    "nyash.toml".to_string()
}

#[derive(Deserialize)]
struct ManifestImplementation {
    ffi_version: u32,
}

#[derive(Deserialize)]
struct ManifestProvides {
    boxes: Vec<String>,
}

#[derive(Deserialize)]
struct ManifestBox {
    type_id: u32,
    lifecycle: ManifestLifecycle,
    methods: BTreeMap<String, ManifestMethod>,
}

#[derive(Deserialize)]
struct ManifestLifecycle {
    birth: MethodId,
    fini: MethodId,
}

#[derive(Deserialize)]
struct MethodId {
    id: u32,
}

#[derive(Deserialize)]
struct ManifestMethod {
    id: u32,
    args: Vec<ManifestType>,
    returns: ManifestType,
}

#[derive(Deserialize)]
struct ManifestType {
    #[serde(rename = "type")]
    kind: String,
}

/// Load and validate the selected registration without opening any libraries.
pub fn selected_plugin_declarations_v1(config_path: &Path) -> Result<BoxCallableRegistry, String> {
    SelectedPluginConfigV1::load(config_path)?.declarations()
}

/// Keep the same registration snapshot from name eligibility through typed
/// registry issuance. Unselected code never opens the provider manifests.
pub(crate) struct SelectedPluginConfigV1 {
    path: PathBuf,
    config: NyashConfigV2,
    registration: toml::Value,
}

impl SelectedPluginConfigV1 {
    pub(crate) fn load(path: &Path) -> Result<Self, String> {
        let path = path
            .canonicalize()
            .map_err(|e| format!("plugin/loadset-config {}: {e}", path.display()))?;
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("plugin/loadset-config {}: {e}", path.display()))?;
        let config = NyashConfigV2::from_str(&text)
            .map_err(|e| format!("plugin/loadset-config {}: {e}", path.display()))?;
        let registration = toml::from_str(&text)
            .map_err(|e| format!("plugin/loadset-config {}: {e}", path.display()))?;
        Ok(Self {
            path,
            config,
            registration,
        })
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn declares_box(&self, name: &str) -> bool {
        self.config
            .libraries
            .values()
            .any(|library| library.boxes.iter().any(|item| item == name))
    }

    pub(crate) fn declarations(&self) -> Result<BoxCallableRegistry, String> {
        issue_declarations(&self.path, &self.config, &self.registration)
    }
}

fn issue_declarations(
    config_path: &Path,
    config: &NyashConfigV2,
    registration: &toml::Value,
) -> Result<BoxCallableRegistry, String> {
    let root = config_path
        .parent()
        .expect("a canonical config path has a parent");
    let mut libraries: Vec<_> = config.libraries.iter().collect();
    libraries.sort_unstable_by_key(|(provider, _)| *provider);
    let mut exports = Vec::new();
    let mut owners = BTreeMap::new();
    let mut type_ids = BTreeMap::new();
    for (provider, library) in libraries {
        let library_path = root.join(&library.path);
        let manifest = library_path.with_file_name("nyash_box.toml");
        let text = std::fs::read_to_string(&manifest)
            .map_err(|e| manifest_error(provider, &manifest, e))?;
        let mut document: BTreeMap<String, toml::Value> =
            toml::from_str(&text).map_err(|e| manifest_error(provider, &manifest, e))?;
        let provides: ManifestProvides = manifest_item(&mut document, "provides")
            .map_err(|e| manifest_error(provider, &manifest, e))?;
        let implementation: ManifestImplementation = manifest_item(&mut document, "implementation")
            .map_err(|e| manifest_error(provider, &manifest, e))?;

        for box_name in &library.boxes {
            let source = format!("{provider}/{box_name}");
            if let Some(previous) = owners.insert(box_name.clone(), source.clone()) {
                return Err(format!("plugin/ambiguous-box {previous}, {source}"));
            }
            if !provides.boxes.contains(box_name) {
                return Err(format!("plugin/manifest-box-missing {source}"));
            }
            let box_definition: ManifestBox = manifest_item(&mut document, box_name)
                .map_err(|e| manifest_error(provider, &manifest, e))?;
            let registered = config
                .get_box_config(provider, box_name, registration)
                .ok_or_else(|| format!("plugin/registration-missing {source}"))?;
            if registered.type_id != box_definition.type_id
                || registered.abi_version != implementation.ffi_version
                || registered.singleton
            {
                return Err(format!("plugin/registration-mismatch {source}"));
            }
            if let Some(previous) = type_ids.insert(box_definition.type_id, source.clone()) {
                return Err(format!(
                    "plugin/duplicate-type-id {}: {previous}, {source}",
                    box_definition.type_id
                ));
            }

            let mut append = |role, selector: &str, method_id, arguments, result| {
                exports.push(PluginCallableExport::Declared(
                    PluginCallableDeclarationV1 {
                        provider: provider.clone(),
                        library: library_path.clone(),
                        abi_version: implementation.ffi_version,
                        box_name: box_name.clone(),
                        type_id: box_definition.type_id,
                        role,
                        selector: selector.into(),
                        method_id,
                        arguments,
                        result,
                    },
                ));
            };
            let birth = box_definition.lifecycle.birth.id;
            let fini = box_definition.lifecycle.fini.id;
            let mut method_ids = HashSet::new();
            for (selector, id) in [("birth", birth), ("fini", fini)] {
                if !method_ids.insert(id)
                    || !registered.methods.get(selector).is_some_and(|method| {
                        method.method_id == id
                            && !method.returns_result
                            && method.args.as_ref().is_none_or(Vec::is_empty)
                    })
                {
                    return Err(format!(
                        "plugin/lifecycle-declaration-mismatch {source}.{selector}"
                    ));
                }
            }
            append(
                BoxCallableRole::Birth,
                "birth",
                birth,
                vec![],
                PluginValueTypeV1::OwnedHandle,
            );
            append(
                BoxCallableRole::Fini,
                "fini",
                fini,
                vec![],
                PluginValueTypeV1::Unit,
            );
            if registered.methods.len() != method_ids.len() + box_definition.methods.len() {
                return Err(format!("plugin/method-registration-set {source}"));
            }
            for (selector, method) in box_definition.methods {
                if matches!(selector.as_str(), "birth" | "fini")
                    || !method_ids.insert(method.id)
                    || !registered
                        .methods
                        .get(&selector)
                        .is_some_and(|row| row.method_id == method.id && !row.returns_result)
                {
                    return Err(format!(
                        "plugin/method-declaration-mismatch {source}.{selector}"
                    ));
                }
                if method.args.len() > usize::from(u8::MAX) {
                    return Err(format!("plugin/method-arity {source}.{selector}"));
                }
                let arguments = method
                    .args
                    .into_iter()
                    .map(|arg| value_type(&source, &selector, arg))
                    .collect::<Result<Vec<_>, _>>()?;
                if registered.methods[&selector]
                    .args
                    .as_ref()
                    .is_some_and(|registered_args| {
                        registered_args.len() != arguments.len()
                            || registered_args
                                .iter()
                                .zip(&arguments)
                                .any(|(registered, typed)| {
                                    !matches!(
                                        (registered.kind_str(), typed),
                                        ("i64", PluginValueTypeV1::I64)
                                    )
                                })
                    })
                {
                    return Err(format!(
                        "plugin/argument-registration-mismatch {source}.{selector}"
                    ));
                }
                if arguments.contains(&PluginValueTypeV1::Unit) {
                    return Err(format!("plugin/argument-type {source}.{selector}: unit"));
                }
                let result = value_type(&source, &selector, method.returns)?;
                append(
                    BoxCallableRole::Method,
                    &selector,
                    method.id,
                    arguments,
                    result,
                );
            }
        }
    }
    let mut registry = BoxCallableRegistry::new();
    seed_plugin_exports(&mut registry, exports.iter());
    Ok(registry)
}

fn value_type(
    source: &str,
    selector: &str,
    value: ManifestType,
) -> Result<PluginValueTypeV1, String> {
    match value.kind.as_str() {
        "i64" => Ok(PluginValueTypeV1::I64),
        "unit" => Ok(PluginValueTypeV1::Unit),
        other => Err(format!(
            "plugin/declaration-type {source}.{selector}: {other}"
        )),
    }
}

fn manifest_item<T: serde::de::DeserializeOwned>(
    document: &mut BTreeMap<String, toml::Value>,
    key: &str,
) -> Result<T, String> {
    document
        .remove(key)
        .ok_or_else(|| format!("missing {key}"))?
        .try_into::<T>()
        .map_err(|e| format!("{key}: {e}"))
}

fn manifest_error(provider: &str, manifest: &Path, error: impl std::fmt::Display) -> String {
    format!(
        "plugin/typed-manifest {provider} {}: {error}",
        manifest.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::box_callable::BoxCallableKey;

    const MANIFEST: &str = include_str!("../../../plugins/nyash-counter-plugin/nyash_box.toml");

    fn library(provider: &str, box_name: &str, prefix: &str) -> String {
        format!(
            r#"
[libraries.{provider}]
path = "{prefix}/plugin.so"
boxes = ["{box_name}"]
[libraries.{provider}.{box_name}]
type_id = 7
abi_version = 1
[libraries.{provider}.{box_name}.methods]
birth = {{ method_id = 0 }}
fini = {{ method_id = 4294967295 }}
inc = {{ method_id = 1 }}
get = {{ method_id = 2 }}
"#,
        )
    }

    #[test]
    fn typed_declarations_use_manifest_types_without_loading_library() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("nyash.toml");
        std::fs::write(&config, library("counter", "CounterBox", ".")).unwrap();
        std::fs::write(dir.path().join("nyash_box.toml"), MANIFEST).unwrap();
        let registry = selected_plugin_declarations_v1(&config).unwrap();
        assert_eq!(registry.len(), 4);
        for (role, name, id, result) in [
            (
                BoxCallableRole::Birth,
                "birth",
                0,
                PluginValueTypeV1::OwnedHandle,
            ),
            (
                BoxCallableRole::Fini,
                "fini",
                u32::MAX,
                PluginValueTypeV1::Unit,
            ),
            (BoxCallableRole::Method, "inc", 1, PluginValueTypeV1::I64),
            (BoxCallableRole::Method, "get", 2, PluginValueTypeV1::I64),
        ] {
            let key = BoxCallableKey::new("CounterBox", role, name, 0);
            let declaration = registry
                .get_entry(&key)
                .unwrap()
                .plugin_declaration
                .as_ref()
                .unwrap();
            assert_eq!(declaration.provider, "counter");
            assert_eq!(declaration.type_id, 7);
            assert_eq!(declaration.method_id, id);
            assert_eq!(declaration.result, result);
            assert!(declaration.library.is_absolute());
            assert!(!declaration.library.exists());
        }
    }

    #[test]
    fn selected_duplicate_ids_fail_before_library_loading() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("nyash.toml");
        std::fs::create_dir(dir.path().join("alternate")).unwrap();
        std::fs::write(dir.path().join("nyash_box.toml"), MANIFEST).unwrap();
        std::fs::write(
            dir.path().join("alternate/nyash_box.toml"),
            MANIFEST.replace("CounterBox", "AlternateBox"),
        )
        .unwrap();
        std::fs::write(
            &config,
            library("primary", "CounterBox", ".") + &library("second", "AlternateBox", "alternate"),
        )
        .unwrap();
        let error = selected_plugin_declarations_v1(&config).unwrap_err();
        assert_eq!(
            error,
            "plugin/duplicate-type-id 7: primary/CounterBox, second/AlternateBox"
        );
    }
}
