// Compatibility re-export surface after the runner folder recut.
// bench module removed with vm-legacy
pub mod macro_child;
pub mod mir;
pub use crate::runner::product::llvm;
pub use crate::runner::product::wasm;

// Shared helpers extracted from common.rs (in progress)
pub mod common_util;
