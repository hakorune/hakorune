//! Shared test-only fixtures for MIR lifecycle boundary tests.

#[path = "test_support/ast_tests.rs"]
pub(crate) mod ast;
#[path = "test_support/ir_tests.rs"]
pub(crate) mod ir;
pub(crate) use ir::{lifecycle_json, ordered_lifecycle_instructions, published_function};
#[path = "test_support/source_sites_tests.rs"]
pub(crate) mod source_sites;
#[path = "test_support/function_tests.rs"]
mod function_tests;
pub(crate) use function_tests::{function, pure_function, pure_signature, signature};

#[path = "test_support/callable_source_tests.rs"]
mod callable_source_tests;
pub(crate) use callable_source_tests::{
    assert_script_program_parity, assert_script_source_parity,
    callable_source, callable_source_without_macros, callable_source_without_macros_with_config,
};

use super::a_prime_i64_physical_receipt::{
    APrimeI64BackendFamilyV1, APrimeI64CallArgumentReceiptV1, APrimeI64CallEdgeReceiptV1,
    APrimeI64LaneV1, APrimeI64ParameterReceiptV1, APrimeI64PhysicalReceiptV1,
    APrimeI64ReturnReceiptV1, A_PRIME_I64_FORMAL_PARAMETER_COUNT,
};
use super::checked_callout::CheckedCallOutSiteIdV1;
use super::{BasicBlockId, ValueId};

// Pin both sides of the qualified skip_ws forwarding call to the same source revision (079b2de6cb).
pub(crate) const SKIP_WS_STRING_HELPERS: &str =
    include_str!("test_fixtures/parser_skip_ws/string_helpers.hako");
pub(crate) const SKIP_WS_PARSER_STRING_UTILS: &str =
    include_str!("test_fixtures/parser_skip_ws/parser_string_utils_box.hako");

pub(crate) fn a_prime_receipt() -> APrimeI64PhysicalReceiptV1 {
    APrimeI64PhysicalReceiptV1::seal_for_test(
        APrimeI64BackendFamilyV1::Llvm,
        A_PRIME_I64_FORMAL_PARAMETER_COUNT,
        vec![
            APrimeI64ParameterReceiptV1 {
                role: "pos".into(),
                formal_parameter_index: 1,
                value_id: ValueId::new(11),
                lane: APrimeI64LaneV1::ImmediateI64,
            },
            APrimeI64ParameterReceiptV1 {
                role: "end".into(),
                formal_parameter_index: 2,
                value_id: ValueId::new(12),
                lane: APrimeI64LaneV1::ImmediateI64,
            },
        ],
        vec![
            APrimeI64CallEdgeReceiptV1 {
                site_id: CheckedCallOutSiteIdV1::from_test(0),
                role: "substring".into(),
                target_fingerprint: "substring/2".into(),
                receiver_role: "src".into(),
                receiver_value_id: ValueId::new(10),
                receiver_lane: APrimeI64LaneV1::OpaqueHandle,
                arguments: vec![
                    APrimeI64CallArgumentReceiptV1 {
                        ordinal: 0,
                        role: "start".into(),
                        value_id: ValueId::new(12),
                        lane: APrimeI64LaneV1::ImmediateI64,
                    },
                    APrimeI64CallArgumentReceiptV1 {
                        ordinal: 1,
                        role: "end".into(),
                        value_id: ValueId::new(13),
                        lane: APrimeI64LaneV1::ImmediateI64,
                    },
                ],
                result_value_id: ValueId::new(20),
                result_lane: APrimeI64LaneV1::OpaqueHandle,
            },
            APrimeI64CallEdgeReceiptV1 {
                site_id: CheckedCallOutSiteIdV1::from_test(1),
                role: "index_of".into(),
                target_fingerprint: "indexOf/1".into(),
                receiver_role: "pred_chars".into(),
                receiver_value_id: ValueId::new(14),
                receiver_lane: APrimeI64LaneV1::OpaqueHandle,
                arguments: vec![APrimeI64CallArgumentReceiptV1 {
                    ordinal: 0,
                    role: "ch".into(),
                    value_id: ValueId::new(20),
                    lane: APrimeI64LaneV1::OpaqueHandle,
                }],
                result_value_id: ValueId::new(21),
                result_lane: APrimeI64LaneV1::ImmediateI64,
            },
        ],
        vec![
            APrimeI64ReturnReceiptV1 {
                site: "inner".into(),
                block: BasicBlockId::new(2),
                value_id: ValueId::new(30),
                lane: APrimeI64LaneV1::ImmediateI64,
            },
            APrimeI64ReturnReceiptV1 {
                site: "outer".into(),
                block: BasicBlockId::new(3),
                value_id: ValueId::new(31),
                lane: APrimeI64LaneV1::ImmediateI64,
            },
        ],
    )
    .expect("valid A-prime test fixture")
}

pub(crate) fn callable_source_request(source: &str, path: &str) -> super::NormalCompileRequestV1 {
    use crate::mir::NormalCompileRequestV1;
    use crate::runner::modes::common_util::normal_callable::{
        materialize_normal_callable_program_with_identity_v1,
        NormalCallableMaterializationOutcomeV1,
    };

    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let NormalCallableMaterializationOutcomeV1::SourceBacked(source) =
        materialize_normal_callable_program_with_identity_v1(
            source,
            crate::parser::ParserBuildConfig::default(),
            path,
        )
        .expect("materialize callable source")
    else {
        panic!("fixture must use the source-backed entry");
    };
    NormalCompileRequestV1::for_mir_mode_callable_source(source, Some(path), Default::default())
}
