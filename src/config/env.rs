//! Compiler and CLI environment settings.
//!
//! Runtime settings live in `hakorune_runtime::config::env`.
//! See `docs/reference/environment-variables.md` for variable ownership and defaults.

mod catalog;
mod dump;
pub mod joinir_dev;
pub mod stage1;

mod box_factory_flags;
mod builder_flags;
mod joinir_flags;
mod llvm_provider_flags;
mod macro_flags;
mod mir_flags;
mod parser_flags;
mod paths;
mod runner_flags;
mod selfhost_flags;
mod tokenizer_flags;
mod using_flags;
mod verification_flags;
mod vm_backend_flags;

pub use catalog::{env_vars, AppliesTo, EnvVarMeta};
pub use dump::rust_mir_dump_path;
pub use joinir_dev::*;
pub use stage1::*;

pub use box_factory_flags::*;
pub use builder_flags::*;
pub use joinir_flags::*;
pub use llvm_provider_flags::*;
pub use macro_flags::*;
pub use mir_flags::*;
pub use parser_flags::*;
pub use paths::*;
pub use runner_flags::*;
pub use selfhost_flags::*;
pub use tokenizer_flags::*;
pub use using_flags::*;
pub use verification_flags::*;
pub use vm_backend_flags::*;

use std::collections::BTreeMap;

#[derive(Debug, Clone, Default)]
pub struct NyashEnv {
    // ARCHIVED: JIT-related configuration moved to archive/jit-cranelift/ during Phase 15
    // pub jit: crate::jit::config::JitConfig,
    /// Arbitrary key-value overrides loaded from hako.toml [env]
    pub overrides: BTreeMap<String, String>,
}

impl NyashEnv {
    pub fn from_env() -> Self {
        Self {
            // ARCHIVED: JIT config during Phase 15
            // jit: crate::jit::config::JitConfig::from_env(),
            overrides: BTreeMap::new(),
        }
    }
    /// Apply current struct values into process environment
    pub fn apply_env(&self) {
        // ARCHIVED: JIT config during Phase 15
        // self.jit.apply_env();
        for (k, v) in &self.overrides {
            std::env::set_var(k, v);
        }
    }
}

// Global current env config (thread-safe)
use once_cell::sync::OnceCell;

static GLOBAL_ENV: OnceCell<std::sync::RwLock<NyashEnv>> = OnceCell::new();

pub fn current() -> NyashEnv {
    if let Some(lock) = GLOBAL_ENV.get() {
        if let Ok(cfg) = lock.read() {
            return cfg.clone();
        }
    }
    NyashEnv::from_env()
}

pub fn set_current(cfg: NyashEnv) {
    if let Some(lock) = GLOBAL_ENV.get() {
        if let Ok(mut w) = lock.write() {
            *w = cfg;
            return;
        }
    }
    let _ = GLOBAL_ENV.set(std::sync::RwLock::new(cfg));
}

/// Load overrides from hako.toml `[env]` table and apply them to process env.
///
/// Example:
/// [env]
/// NYASH_JIT_THRESHOLD = "1"
/// NYASH_CLI_VERBOSE = "1"
pub fn bootstrap_from_toml_env() {
    // Allow disabling hako.toml env bootstrapping for isolated smokes/CI
    if std::env::var("NYASH_SKIP_TOML_ENV").ok().as_deref() == Some("1") {
        return;
    }
    // Prefer hako.toml, fallback to nyash.toml
    let alt = if std::path::Path::new("hako.toml").exists() {
        "hako.toml"
    } else {
        "nyash.toml"
    };
    let path = alt;
    let content = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(_) => return,
    };
    let Ok(value) = toml::from_str::<toml::Value>(&content) else {
        return;
    };
    let Some(env_tbl) = value.get("env").and_then(|v| v.as_table()) else {
        return;
    };
    let mut overrides: BTreeMap<String, String> = BTreeMap::new();
    for (k, v) in env_tbl {
        if let Some(s) = v.as_str() {
            std::env::set_var(k, s);
            overrides.insert(k.clone(), s.to_string());
        } else if let Some(b) = v.as_bool() {
            let sv = if b { "1" } else { "0" };
            std::env::set_var(k, sv);
            overrides.insert(k.clone(), sv.to_string());
        } else if let Some(n) = v.as_integer() {
            let sv = n.to_string();
            std::env::set_var(k, &sv);
            overrides.insert(k.clone(), sv);
        }
    }
    // Merge into global
    let mut cur = current();
    cur.overrides.extend(overrides);
    set_current(cur);
}
