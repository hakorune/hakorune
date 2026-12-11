#![recursion_limit = "256"]

/*!
 Nyash Programming Language — Rust library crate.
 Provides parser, MIR, backends, runner, and supporting runtime.
*/

// Allow referring to this crate as `nyash_rust` from within the crate, matching external paths.
extern crate self as nyash_rust;

// WebAssembly support
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[path = "ast/mod.rs"]
pub mod ast; // using historical ast.rs
pub mod box_callable;
pub mod aggregate_storage_plan;
pub mod analysis;
pub mod array_receiver_representation_source;
pub mod boxes;
#[path = "core/channel_box.rs"]
pub mod channel_box;
pub mod core; // core models shared by backends
#[path = "core/environment.rs"]
pub mod environment;
#[path = "core/exception_box.rs"]
pub mod exception_box;
pub(crate) mod frontend_env;
pub mod frontend_host;
pub(crate) mod frontend_log;
#[path = "core/method_box.rs"]
pub mod method_box;
pub mod object_storage_plan;
pub mod parser; // using historical parser.rs
pub mod rune_profile_registry;
pub mod tokenizer;

// MIR (Mid-level Intermediate Representation)
pub mod mir;
// Backends
pub mod backend;
// JIT functionality archived to archive/jit-cranelift/
pub mod semantics; // Experimental MIR semantics facade; backend::mir_interpreter owns execution.

#[path = "benchmarks/mod.rs"]
pub mod benchmarks;

// Configuration system
pub mod config;

// CLI system
pub mod cli;

// Compiler-side host API
pub mod runtime;
// Unified Grammar scaffolding
pub mod grammar;
pub mod syntax; // syntax sugar config and helpers
                // Execution runner (CLI coordinator)
pub mod runner;
pub mod test_support;
pub mod stage1;
pub mod using; // using resolver scaffolding (Phase 15)

pub mod runner_plugin_init {
    pub use crate::runner::plugin_init::*;
}

// Host providers (extern bridge for Hako boxes)
pub mod host_providers;
// C‑ABI PoC shim (20.36/20.37)
pub mod abi {
    pub mod nyrt_shim;
    pub mod return_proof;
    pub mod runtime_decl_return_proof;
}

// Expose the macro engine module under a raw identifier; the source lives under `src/macro/`.
#[path = "macro/mod.rs"]
pub mod r#macro;

#[cfg(target_arch = "wasm32")]
#[path = "wasm_test/mod.rs"]
pub mod wasm_test;

#[cfg(test)]
pub mod tests;

// Re-export main types for easy access
pub use ast::{ASTNode, BinaryOperator, LiteralValue};
pub use channel_box::{ChannelBox, MessageBox};
pub use environment::{Environment, PythonCompatEnvironment};
pub use method_box::{BoxType, EphemeralInstance, FunctionDefinition, MethodBox};
pub use parser::{NyashParser, ParseError};
pub use tokenizer::{NyashTokenizer, Token, TokenType};

// WASM support to be reimplemented with VM/LLVM backends
