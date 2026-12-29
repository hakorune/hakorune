//! emission: MIR命令の薄い発行箱（仕様不変）。
//! - constant.rs: Const発行を一箇所に集約
//! - compare.rs: Compare命令の薄い発行
//! - branch.rs: Branch/Jump 発行の薄い関数
//! - phi.rs: PHI挿入の薄いラッパー（builder context extraction）
//! - phi_lifecycle.rs: PHI lifecycle SSOT（Reserve→Define→Populate→Finalize）
//!

pub mod branch;
pub mod compare;
pub(super) mod compare_type;
pub mod constant;
pub(crate) mod constant_type;
pub(in crate::mir::builder) mod phi; // Phase 272 P0.2 Refactoring
pub(in crate::mir) mod phi_lifecycle; // PHI lifecycle SSOT
#[cfg(test)]
mod phi_lifecycle_tests;
#[cfg(test)]
pub(in crate::mir) use phi_lifecycle_tests::closed_loop_without_carriers;
#[cfg(test)]
mod value_origin_caller_tests;
pub(in crate::mir::builder) mod value_lifecycle; // Value lifecycle contract (typed → defined)
pub(in crate::mir::builder) mod value_lifecycle_definition;
