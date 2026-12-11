//! Shared route resolver for plugin loader v2.
//!
//! Keeps config/spec resolution policy in one place so bridge and
//! instance manager do not duplicate route logic.

use super::loader::PluginLoaderV2;
use super::PluginCallableExport;
use crate::bid::{BidError, BidResult};

#[cfg(test)]
#[derive(Clone, Debug)]
pub(super) struct MethodRouteContract {
    pub type_id: u32,
    pub method_id: u32,
    pub returns_result: bool,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct BirthRouteContract {
    pub type_id: u32,
    pub birth_id: u32,
    pub fini_id: Option<u32>,
}

pub(super) fn resolve_lib_box_for_type_id(
    loader: &PluginLoaderV2,
    type_id: u32,
) -> Option<(String, String)> {
    if let (Some(config), Some(toml_value)) = (loader.config.as_ref(), loader.config_toml.as_ref())
    {
        for (lib_name, lib_def) in &config.libraries {
            for box_name in &lib_def.boxes {
                if let Some(box_conf) = config.get_box_config(lib_name, box_name, toml_value) {
                    if box_conf.type_id == type_id {
                        return Some((lib_name.to_string(), box_name.to_string()));
                    }
                }
            }
        }
    }

    None
}

#[cfg(test)]
fn selected_library_name(loader: &PluginLoaderV2, box_type: &str) -> Option<String> {
    let cfg = loader.config.as_ref()?;
    let (_lib_name, _lib_def) = cfg.find_library_for_box(box_type)?;
    Some(_lib_name.to_string())
}

fn type_id_from_selected_lib(
    loader: &PluginLoaderV2,
    lib_name: &str,
    box_type: &str,
) -> BidResult<Option<u32>> {
    if let (Some(cfg), Some(toml_value)) = (loader.config.as_ref(), loader.config_toml.as_ref()) {
        if let Some(box_conf) = cfg.get_box_config(lib_name, box_type, toml_value) {
            return Ok(Some(box_conf.type_id));
        }
    }
    let map = loader.box_specs.read().map_err(|_| BidError::PluginError)?;
    Ok(map
        .get(&(lib_name.to_string(), box_type.to_string()))
        .and_then(|spec| spec.type_id))
}

#[cfg(test)]
pub(super) fn resolve_type_info(
    loader: &PluginLoaderV2,
    box_type: &str,
) -> BidResult<(String, u32)> {
    if let Some(lib_name) = selected_library_name(loader, box_type) {
        let type_id =
            type_id_from_selected_lib(loader, &lib_name, box_type)?.ok_or(BidError::InvalidType)?;
        return Ok((lib_name, type_id));
    }

    Err(BidError::InvalidType)
}

pub(super) fn resolve_method_id_for_lib(
    loader: &PluginLoaderV2,
    lib_name: &str,
    box_type: &str,
    method_name: &str,
) -> BidResult<u32> {
    if let (Some(cfg), Some(toml_value)) = (loader.config.as_ref(), loader.config_toml.as_ref()) {
        if let Some(bc) = cfg.get_box_config(lib_name, box_type, toml_value) {
            if let Some(method_spec) = bc.methods.get(method_name) {
                return Ok(method_spec.method_id);
            }
        }
    }

    let map = loader.box_specs.read().map_err(|_| BidError::PluginError)?;
    let key = (lib_name.to_string(), box_type.to_string());
    if let Some(spec) = map.get(&key) {
        if let Some(ms) = spec.methods.get(method_name) {
            return Ok(ms.method_id);
        }

    }

    Err(BidError::InvalidMethod)
}

pub(super) fn resolve_method_returns_result_for_lib(
    loader: &PluginLoaderV2,
    lib_name: &str,
    box_type: &str,
    method_name: &str,
) -> BidResult<bool> {
    if let (Some(cfg), Some(toml_value)) = (loader.config.as_ref(), loader.config_toml.as_ref()) {
        if let Some(bc) = cfg.get_box_config(lib_name, box_type, toml_value) {
            if let Some(method_spec) = bc.methods.get(method_name) {
                return Ok(method_spec.returns_result);
            }
        }
    }

    let map = loader.box_specs.read().map_err(|_| BidError::PluginError)?;
    let key = (lib_name.to_string(), box_type.to_string());
    if let Some(spec) = map.get(&key) {
        if let Some(ms) = spec.methods.get(method_name) {
            return Ok(ms.returns_result);
        }
    }

    Err(BidError::InvalidMethod)
}

pub(super) fn resolve_birth_and_fini_for_lib(
    loader: &PluginLoaderV2,
    lib_name: &str,
    box_type: &str,
) -> BidResult<(u32, Option<u32>)> {
    let mut birth_id = None;
    let mut fini_id = None;

    if let (Some(cfg), Some(toml_value)) = (loader.config.as_ref(), loader.config_toml.as_ref()) {
        if let Some(box_conf) = cfg.get_box_config(lib_name, box_type, toml_value) {
            birth_id = box_conf.methods.get("birth").map(|m| m.method_id);
            fini_id = box_conf.methods.get("fini").map(|m| m.method_id);
        }
    }

    if birth_id.is_none() || fini_id.is_none() {
        let map = loader.box_specs.read().map_err(|_| BidError::PluginError)?;
        let key = (lib_name.to_string(), box_type.to_string());
        if let Some(spec) = map.get(&key) {
            if birth_id.is_none() {
                if let Some(ms) = spec.methods.get("birth") {
                    birth_id = Some(ms.method_id);
                }
            }
            if fini_id.is_none() {
                fini_id = spec.fini_method_id;
            }
        }
    }

    let birth_id = birth_id.ok_or(BidError::InvalidMethod)?;
    Ok((birth_id, fini_id))
}

pub(super) fn resolve_type_and_fini_for_lib(
    loader: &PluginLoaderV2,
    lib_name: &str,
    box_type: &str,
    fallback_type_id: u32,
) -> BidResult<(u32, Option<u32>)> {
    let mut resolved_type =
        type_id_from_selected_lib(loader, lib_name, box_type)?.unwrap_or(fallback_type_id);
    let mut fini_id = None;

    if let (Some(cfg), Some(toml_value)) = (loader.config.as_ref(), loader.config_toml.as_ref()) {
        if let Some(box_conf) = cfg.get_box_config(lib_name, box_type, toml_value) {
            if resolved_type == fallback_type_id {
                resolved_type = box_conf.type_id;
            }
            fini_id = box_conf.methods.get("fini").map(|m| m.method_id);
        }
    }

    if fini_id.is_none() {
        let map = loader.box_specs.read().map_err(|_| BidError::PluginError)?;
        let key = (lib_name.to_string(), box_type.to_string());
        if let Some(spec) = map.get(&key) {
            if resolved_type == fallback_type_id {
                if let Some(tid) = spec.type_id {
                    resolved_type = tid;
                }
            }
            fini_id = spec.fini_method_id;
        }
    }

    Ok((resolved_type, fini_id))
}

#[cfg(test)]
pub(super) fn resolve_method_contract(
    loader: &PluginLoaderV2,
    box_type: &str,
    method_name: &str,
) -> BidResult<MethodRouteContract> {
    let (lib_name, type_id) = resolve_type_info(loader, box_type)?;
    let method_id = resolve_method_id_for_lib(loader, &lib_name, box_type, method_name)?;
    let returns_result =
        resolve_method_returns_result_for_lib(loader, &lib_name, box_type, method_name)
            .unwrap_or(false);
    Ok(MethodRouteContract {
        type_id,
        method_id,
        returns_result,
    })
}

#[cfg(test)]
pub(super) fn resolve_birth_contract(
    loader: &PluginLoaderV2,
    box_type: &str,
) -> BidResult<BirthRouteContract> {
    let (lib_name, type_id) = resolve_type_info(loader, box_type)?;
    let (birth_id, fini_id) = resolve_birth_and_fini_for_lib(loader, &lib_name, box_type)?;
    Ok(BirthRouteContract {
        type_id,
        birth_id,
        fini_id,
    })
}

pub(super) fn resolve_birth_contract_for_lib(
    loader: &PluginLoaderV2,
    lib_name: &str,
    box_type: &str,
) -> BidResult<BirthRouteContract> {
    let type_id =
        type_id_from_selected_lib(loader, lib_name, box_type)?.ok_or(BidError::InvalidType)?;
    let (birth_id, fini_id) = resolve_birth_and_fini_for_lib(loader, lib_name, box_type)?;
    Ok(BirthRouteContract {
        type_id,
        birth_id,
        fini_id,
    })
}

pub(super) fn export_box_callable_contracts(
    loader: &PluginLoaderV2,
) -> BidResult<Vec<PluginCallableExport>> {
    let mut out = Vec::new();

    if let (Some(config), Some(toml_value)) = (loader.config.as_ref(), loader.config_toml.as_ref())
    {
        for (lib_name, lib_def) in &config.libraries {
            for box_type in &lib_def.boxes {
                let Some(box_conf) = config.get_box_config(lib_name, box_type, toml_value) else {
                    continue;
                };
                export_lifecycle_contract_for_lib(loader, lib_name, box_type, &mut out)?;
                let mut methods: Vec<(&str, u8)> = box_conf
                    .methods
                    .iter()
                    .map(|(name, method)| {
                        let arity = method
                            .args
                            .as_ref()
                            .map(|args| args.len() as u8)
                            .unwrap_or(0);
                        (name.as_str(), arity)
                    })
                    .collect();
                methods.sort_by(|(name_a, _), (name_b, _)| name_a.cmp(name_b));
                for (method_name, arity) in methods {
                    if matches!(method_name, "birth" | "fini") {
                        continue;
                    }
                    export_method_contract_for_lib(
                        loader,
                        lib_name,
                        box_type,
                        method_name,
                        arity,
                        &mut out,
                    )?;
                }
            }
        }
        return Ok(out);
    }

    let map = loader.box_specs.read().map_err(|_| BidError::PluginError)?;
    let mut specs: Vec<_> = map.iter().collect();
    specs.sort_by(|((lib_a, box_a), _), ((lib_b, box_b), _)| {
        lib_a.cmp(lib_b).then_with(|| box_a.cmp(box_b))
    });
    for ((lib_name, box_type), spec) in specs {
        let Some(type_id) = spec.type_id else {
            continue;
        };
        let birth_id = spec.methods.get("birth").map(|method| method.method_id);
        if birth_id.is_some() || spec.fini_method_id.is_some() {
            out.push(PluginCallableExport::Lifecycle {
                lib_name: lib_name.clone(),
                box_type: box_type.clone(),
                type_id,
                birth_id,
                fini_id: spec.fini_method_id,
            });
        }
        let mut method_names: Vec<&str> = spec.methods.keys().map(String::as_str).collect();
        method_names.sort_unstable();
        for method_name in method_names {
            if matches!(method_name, "birth" | "fini") {
                continue;
            }
            let Some(method) = spec.methods.get(method_name) else {
                continue;
            };
            out.push(PluginCallableExport::Method {
                lib_name: lib_name.clone(),
                box_type: box_type.clone(),
                type_id,
                method_name: method_name.to_string(),
                arity: 0,
                method_id: method.method_id,
                returns_result: method.returns_result,
            });
        }
    }

    Ok(out)
}

fn export_lifecycle_contract_for_lib(
    loader: &PluginLoaderV2,
    lib_name: &str,
    box_type: &str,
    out: &mut Vec<PluginCallableExport>,
) -> BidResult<()> {
    let Ok(contract) = resolve_birth_contract_for_lib(loader, lib_name, box_type) else {
        return Ok(());
    };
    out.push(PluginCallableExport::Lifecycle {
        lib_name: lib_name.to_string(),
        box_type: box_type.to_string(),
        type_id: contract.type_id,
        birth_id: Some(contract.birth_id),
        fini_id: contract.fini_id,
    });
    Ok(())
}

fn export_method_contract_for_lib(
    loader: &PluginLoaderV2,
    lib_name: &str,
    box_type: &str,
    method_name: &str,
    arity: u8,
    out: &mut Vec<PluginCallableExport>,
) -> BidResult<()> {
    let type_id =
        type_id_from_selected_lib(loader, lib_name, box_type)?.ok_or(BidError::InvalidType)?;
    let method_id = resolve_method_id_for_lib(loader, lib_name, box_type, method_name)?;
    let returns_result =
        resolve_method_returns_result_for_lib(loader, lib_name, box_type, method_name)
            .unwrap_or(false);
    out.push(PluginCallableExport::Method {
        lib_name: lib_name.to_string(),
        box_type: box_type.to_string(),
        type_id,
        method_name: method_name.to_string(),
        arity,
        method_id,
        returns_result,
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::nyash_toml_v2::NyashConfigV2;
    use crate::runtime::plugin_loader_v2::enabled::PluginLoaderV2;
    use std::path::Path;

    fn seed_loader_with_spec() -> PluginLoaderV2 {
        let mut loader = PluginLoaderV2::new();
        let toml_str = r#"
[libraries]
[libraries.demo]
boxes = ["DemoBox"]
path = "./libdemo.so"

[libraries.demo.DemoBox]
type_id = 42

[libraries.demo.DemoBox.methods]
birth = { method_id = 1 }
fini = { method_id = 999 }
run = { method_id = 7, returns_result = true }
"#;
        loader.config = Some(NyashConfigV2::from_str(toml_str).expect("parse config"));
        loader.config_toml = Some(toml::from_str::<toml::Value>(toml_str).expect("parse raw toml"));
        loader
    }

    #[test]
    fn resolve_method_contract_from_specs() {
        let loader = seed_loader_with_spec();
        let got = resolve_method_contract(&loader, "DemoBox", "run").expect("method contract");
        assert_eq!(got.type_id, 42);
        assert_eq!(got.method_id, 7);
        assert!(got.returns_result);
    }

    #[test]
    fn resolve_birth_contract_from_specs() {
        let loader = seed_loader_with_spec();
        let got = resolve_birth_contract(&loader, "DemoBox").expect("birth contract");
        assert_eq!(got.type_id, 42);
        assert_eq!(got.birth_id, 1);
        assert_eq!(got.fini_id, Some(999));
    }

    #[test]
    fn export_box_callable_contracts_from_specs() {
        let loader = seed_loader_with_spec();
        let exports = export_box_callable_contracts(&loader).expect("callable exports");

        assert!(exports.contains(&PluginCallableExport::Lifecycle {
            lib_name: "demo".to_string(),
            box_type: "DemoBox".to_string(),
            type_id: 42,
            birth_id: Some(1),
            fini_id: Some(999),
        }));
        assert!(exports.contains(&PluginCallableExport::Method {
            lib_name: "demo".to_string(),
            box_type: "DemoBox".to_string(),
            type_id: 42,
            method_name: "run".to_string(),
            arity: 0,
            method_id: 7,
            returns_result: true,
        }));
    }

    #[test]
    fn resolve_birth_contract_for_lib_from_specs() {
        let loader = seed_loader_with_spec();
        let got =
            resolve_birth_contract_for_lib(&loader, "demo", "DemoBox").expect("birth contract");
        assert_eq!(got.type_id, 42);
        assert_eq!(got.birth_id, 1);
        assert_eq!(got.fini_id, Some(999));
    }

    fn loader_with_repository_plugin_specs() -> PluginLoaderV2 {
        let loader = PluginLoaderV2::new();
        let plugins = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
        for (library, box_type) in [("counter", "CounterBox"), ("string", "StringBox")] {
            let spec = plugins
                .join(format!("nyash-{library}-plugin"))
                .join("nyash_box.toml");
            loader.ingest_box_specs_from_nyash_box(library, &[box_type.to_string()], &spec);
        }
        loader
    }

    #[test]
    fn declared_method_ids_match_plugin_specs() {
        let loader = loader_with_repository_plugin_specs();
        for (library, box_type, method, id) in [
            ("counter", "CounterBox", "inc", 1),
            ("counter", "CounterBox", "get", 2),
            ("string", "StringBox", "length", 1),
            ("string", "StringBox", "toUtf8", 6),
        ] {
            assert_eq!(
                resolve_method_id_for_lib(&loader, library, box_type, method).unwrap(),
                id
            );
        }
    }

    #[test]
    fn declared_method_ids_reject_unknown_entries() {
        let loader = loader_with_repository_plugin_specs();
        for (library, box_type, method) in [
            ("string", "StringBox", "missing"),
            ("string", "UnknownBox", "length"),
            ("string", "StringBox", "concat"),
            ("string", "StringBox", "upper"),
        ] {
            assert!(matches!(
                resolve_method_id_for_lib(&loader, library, box_type, method),
                Err(BidError::InvalidMethod)
            ));
        }
    }
}
