//! Minimal NyashRuntime skeleton shared by interpreter and VM
//!
//! Focused on dependency inversion: core models + runtime services,
//! while execution strategies live in interpreter/VM layers.

use std::sync::{Arc, Mutex};

use crate::box_factory::builtin::BuiltinBoxFactory;
#[cfg(feature = "plugins")]
use crate::box_factory::plugin::PluginBoxFactory;
use crate::box_factory::{BoxFactory, UnifiedBoxRegistry};

/// Core runtime container for executing Nyash programs
pub struct NyashRuntime {
    /// Unified registry that can create any Box type
    pub box_registry: Arc<Mutex<UnifiedBoxRegistry>>,
    /// GC hooks (switchable runtime). Default is no-op.
    pub gc: Arc<dyn crate::runtime::gc::GcHooks>,
    /// Optional scheduler (single-thread by default is fine)
    pub scheduler: Option<Arc<dyn crate::runtime::scheduler::Scheduler>>,
}

impl NyashRuntime {
    /// Create a new runtime with defaults
    pub fn new() -> Self {
        Self {
            box_registry: create_default_registry(),
            gc: Arc::new(crate::runtime::gc::NullGc),
            scheduler: Some(Arc::new(
                crate::runtime::scheduler::SingleThreadScheduler::new(),
            )),
        }
    }
}

/// Builder for NyashRuntime allowing DI without globals (future-proof)
pub struct NyashRuntimeBuilder {
    box_registry: Option<Arc<Mutex<UnifiedBoxRegistry>>>,
    gc: Option<Arc<dyn crate::runtime::gc::GcHooks>>,
    scheduler: Option<Arc<dyn crate::runtime::scheduler::Scheduler>>,
}

impl NyashRuntimeBuilder {
    pub fn new() -> Self {
        Self {
            box_registry: None,
            gc: None,
            scheduler: None,
        }
    }

    /// Inject a prebuilt Box registry for diagnostic/minimal startup paths.
    pub fn with_box_registry(mut self, registry: Arc<Mutex<UnifiedBoxRegistry>>) -> Self {
        self.box_registry = Some(registry);
        self
    }

    pub fn build(self) -> NyashRuntime {
        let registry = self
            .box_registry
            .unwrap_or_else(|| create_default_registry());

        NyashRuntime {
            box_registry: registry,
            gc: self
                .gc
                .unwrap_or_else(|| Arc::new(crate::runtime::gc::NullGc)),
            scheduler: Some(self.scheduler.unwrap_or_else(|| {
                Arc::new(crate::runtime::scheduler::SingleThreadScheduler::new())
            })),
        }
    }
}

fn create_default_registry() -> Arc<Mutex<UnifiedBoxRegistry>> {
    let mut registry = UnifiedBoxRegistry::new();
    let mut factories: Vec<Arc<dyn BoxFactory>> = Vec::new();
    // Default: enable builtins unless explicitly building with feature "plugins-only"
    #[cfg(not(feature = "plugins-only"))]
    {
        factories.push(Arc::new(BuiltinBoxFactory::new()));
    }
    #[cfg(feature = "plugins")]
    {
        factories.push(Arc::new(PluginBoxFactory::new()));
    }
    registry.register_many(factories);
    Arc::new(Mutex::new(registry))
}

impl NyashRuntimeBuilder {
    /// Inject custom GC hooks (switchable runtime). Default is no-op.
    pub fn with_gc_hooks(mut self, gc: Arc<dyn crate::runtime::gc::GcHooks>) -> Self {
        self.gc = Some(gc);
        self
    }

}
