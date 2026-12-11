/*!
 * Backend module - Different execution backends for MIR
 */

// VM core types are always available
pub mod vm_types;
pub use vm_types::{VMError, VMValue};

// Core backend modules
pub mod runtime_type_tag; // Runtime type tag (entry classification)

#[cfg(feature = "wasm-backend")]
pub mod aot;
#[cfg(feature = "wasm-backend")]
pub mod wasm;
#[cfg(feature = "wasm-backend")]
pub mod wasm_v2;

#[cfg(feature = "wasm-backend")]
pub use aot::{AotBackend, AotConfig, AotError, AotStats};
#[cfg(feature = "wasm-backend")]
pub use wasm::{WasmBackend, WasmError};
