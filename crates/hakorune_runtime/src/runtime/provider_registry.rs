//! Provider registry: selects concrete providers for core resources (e.g. FileBox).
//! SSOT (Single Source of Truth) for provider selection via ProviderFactory registration.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::boxes::file::core_ro::CoreRoFileIo;
use crate::boxes::file::provider::FileIo;
use crate::config::provider_env;

// Policy/Mode are provided by config::provider_env (centralized)
pub use crate::config::provider_env::FileBoxMode;

/// Factory for creating providers for a specific Box type.
/// Note: Currently specialized for FileBox via `FileIo`.
/// The registry is structured as BoxName → [Factory], enabling future
/// extension to other Box kinds without changing the selection policy surface.
pub trait ProviderFactory: Send + Sync {
    fn box_name(&self) -> &str;
    fn create_provider(&self) -> Arc<dyn FileIo>;
    fn is_available(&self) -> bool;
    fn priority(&self) -> i32 {
        0 // Default priority (higher = preferred)
    }
}

/// Global registry of provider factories, grouped by Box name
static PROVIDER_FACTORIES: OnceLock<Mutex<HashMap<String, Vec<Arc<dyn ProviderFactory>>>>> =
    OnceLock::new();

/// Register a provider factory (called by builtin/dynamic loaders)
pub fn register_provider_factory(factory: Arc<dyn ProviderFactory>) {
    let registry = PROVIDER_FACTORIES.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = registry.lock().unwrap();
    let key = factory.box_name().to_string();
    guard.entry(key).or_default().push(factory);
}

/// Built‑in ring‑1 FileBox provider (core‑ro) — always available, lowest priority
struct CoreRoFileProviderFactory;

impl ProviderFactory for CoreRoFileProviderFactory {
    fn box_name(&self) -> &str {
        "FileBox"
    }
    fn create_provider(&self) -> Arc<dyn FileIo> {
        Arc::new(CoreRoFileIo::new())
    }
    fn is_available(&self) -> bool {
        true
    }
    fn priority(&self) -> i32 {
        -100
    } // ring‑1: lower than any plugin/provider
}

/// Ensure ring‑1 (core‑ro) provider is present in the registry
fn ensure_builtin_file_provider_registered() {
    let reg = PROVIDER_FACTORIES.get_or_init(|| Mutex::new(HashMap::new()));
    let mut guard = reg.lock().unwrap();
    let list = guard.entry("FileBox".to_string()).or_default();
    // keep ring‑1 present for safety; avoid duplicates by checking any core‑ro present by priority
    let has_core_ro = list.iter().any(|f| f.priority() <= -100);
    if !has_core_ro {
        list.push(Arc::new(CoreRoFileProviderFactory));
    }
}

/// Backward-compat public readers for existing callers (if any)
pub fn read_filebox_mode_from_env() -> FileBoxMode {
    provider_env::filebox_mode_from_env()
}
