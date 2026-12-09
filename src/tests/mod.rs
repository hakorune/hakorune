pub mod helpers;

pub mod box_tests;
pub mod host_reverse_slot;
pub mod macro_tests;
pub mod mir;
pub mod nyash_abi_basic;
pub mod namingbox_static_method_id; // Phase 21.7++ Phase 1: StaticMethodId structure tests
pub mod parser;
pub mod plugin_hygiene;
pub mod sugar;
pub mod typebox_tlv_diff;

// Phase 34-2: JoinIR Frontend (AST→JoinIR) and related components

// Phase 40-3: array_ext.filter A/B test
pub mod phase40_array_ext_filter_test;

// Phase 256 P1.5: Select instruction minimal test
pub mod phase256_select_minimal_test;
