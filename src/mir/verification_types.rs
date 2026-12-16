/*!
 * Verification types (extracted from verification.rs)
 */

use super::{BasicBlockId, ValueId};

/// Verification error types
#[derive(Debug, Clone, PartialEq)]
pub enum VerificationError {
    UndefinedValue {
        value: ValueId,
        block: BasicBlockId,
        instruction_index: usize,
    },
    MultipleDefinition {
        value: ValueId,
        first_block: BasicBlockId,
        second_block: BasicBlockId,
    },
    InvalidPhi {
        phi_value: ValueId,
        block: BasicBlockId,
        reason: String,
    },
    UnreachableBlock {
        block: BasicBlockId,
    },
    ControlFlowError {
        block: BasicBlockId,
        reason: String,
    },
    DominatorViolation {
        value: ValueId,
        use_block: BasicBlockId,
        def_block: BasicBlockId,
    },
    MergeUsesPredecessorValue {
        value: ValueId,
        merge_block: BasicBlockId,
        pred_block: BasicBlockId,
    },
    InvalidWeakRefSource {
        weak_ref: ValueId,
        block: BasicBlockId,
        instruction_index: usize,
        reason: String,
    },
    InvalidBarrierPointer {
        ptr: ValueId,
        block: BasicBlockId,
        instruction_index: usize,
        reason: String,
    },
    SuspiciousBarrierContext {
        block: BasicBlockId,
        instruction_index: usize,
        note: String,
    },
    UnsupportedLegacyInstruction {
        block: BasicBlockId,
        instruction_index: usize,
        name: String,
    },
    MissingCheckpointAroundAwait {
        block: BasicBlockId,
        instruction_index: usize,
        position: &'static str,
    },
    /// PHI-off strict policy violation (edge-copy rules)
    EdgeCopyStrictViolation {
        block: BasicBlockId,
        value: ValueId,
        pred_block: Option<BasicBlockId>,
        reason: String,
    },
    /// Ret-block purity violation: side-effecting instruction present before return
    RetBlockSideEffect {
        block: BasicBlockId,
        instruction_index: usize,
        name: String,
    },
    /// String direct-kernel legality / consumer rule violation
    StringKernelPlanViolation {
        value: ValueId,
        reason: String,
    },
    /// Rune contract metadata violation before backend export/use.
    RuneContractViolation {
        block: BasicBlockId,
        instruction_index: usize,
        contract: String,
        instruction: String,
        reason: String,
    },
    /// InlinePlan verifier violation before any backend may rely on strict inline.
    InlinePlanViolation {
        function: String,
        tag: String,
        block: Option<BasicBlockId>,
        instruction_index: Option<usize>,
        reason: String,
    },
    /// Exact numeric field assignment verifier violation.
    ExactNumericRangeViolation {
        function: String,
        block: BasicBlockId,
        instruction_index: usize,
        box_name: String,
        field: String,
        declared_type_name: String,
        value: i128,
        min: i128,
        max: i128,
        reason: String,
    },
    /// Exact numeric field assignment needs a runtime range check that is not
    /// represented yet.
    ExactNumericDynamicCheckRequired {
        function: String,
        block: BasicBlockId,
        instruction_index: usize,
        box_name: String,
        field: String,
        declared_type_name: String,
        value: ValueId,
        producer: String,
        reason: String,
    },
    /// Exact numeric field assignment is statically valid but the current MIR
    /// does not carry the verifier proof required to elide its runtime check.
    ExactNumericContractProofMissing {
        function: String,
        block: BasicBlockId,
        instruction_index: usize,
        box_name: String,
        field: String,
        declared_type_name: String,
        value: ValueId,
        reason: String,
    },
    /// hako_alloc page lifecycle surface violation before lifecycle consumers may
    /// rely on the frozen M207 vocabulary.
    HakoAllocPageLifecycleInvariantViolation {
        owner: String,
        reason: String,
    },
    /// Module-level metadata row invariant violation before backend
    /// consumers may rely on layout or static data plans.
    ModuleMetadataInvariantViolation {
        key: &'static str,
        owner: String,
        reason: String,
    },
    /// The final ownership walk proved that an ordinary object Home acquired
    /// in `function` is still held at a reachable exit.
    ProvenOwnershipViolation {
        function: String,
        value: ValueId,
        acquired: BasicBlockId,
        exit: BasicBlockId,
        fault: bool,
        reason: &'static str,
    },
    /// FastMemory MemOp / region side-table contract violation before any
    /// backend may consume the fastmem dialect.
    FastMemContractViolation {
        function: String,
        block: Option<BasicBlockId>,
        instruction_index: Option<usize>,
        region: Option<u32>,
        contract: Option<String>,
        reason: String,
    },
}

impl std::fmt::Display for VerificationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VerificationError::UndefinedValue {
                value,
                block,
                instruction_index,
            } => {
                write!(
                    f,
                    "Undefined value {} used in block {} at instruction {}",
                    value, block, instruction_index
                )
            }
            VerificationError::MultipleDefinition {
                value,
                first_block,
                second_block,
            } => {
                write!(
                    f,
                    "Value {} defined multiple times: first in block {}, again in block {}",
                    value, first_block, second_block
                )
            }
            VerificationError::InvalidPhi {
                phi_value,
                block,
                reason,
            } => {
                write!(
                    f,
                    "Invalid phi function {} in block {}: {}",
                    phi_value, block, reason
                )
            }
            VerificationError::UnreachableBlock { block } => {
                write!(f, "Unreachable block {}", block)
            }
            VerificationError::ControlFlowError { block, reason } => {
                write!(f, "Control flow error in block {}: {}", block, reason)
            }
            VerificationError::DominatorViolation {
                value,
                use_block,
                def_block,
            } => {
                write!(
                    f,
                    "Value {} used in block {} but defined in non-dominating block {}",
                    value, use_block, def_block
                )
            }
            VerificationError::MergeUsesPredecessorValue {
                value,
                merge_block,
                pred_block,
            } => {
                write!(
                    f,
                    "Merge block {} uses predecessor-defined value {} from block {} without Phi",
                    merge_block, value, pred_block
                )
            }
            VerificationError::InvalidWeakRefSource {
                weak_ref,
                block,
                instruction_index,
                reason,
            } => {
                write!(
                    f,
                    "Invalid WeakRef source {} in block {} at {}: {}",
                    weak_ref, block, instruction_index, reason
                )
            }
            VerificationError::InvalidBarrierPointer {
                ptr,
                block,
                instruction_index,
                reason,
            } => {
                write!(
                    f,
                    "Invalid Barrier pointer {} in block {} at {}: {}",
                    ptr, block, instruction_index, reason
                )
            }
            VerificationError::SuspiciousBarrierContext {
                block,
                instruction_index,
                note,
            } => {
                write!(
                    f,
                    "Suspicious Barrier context in block {} at {}: {}",
                    block, instruction_index, note
                )
            }
            VerificationError::UnsupportedLegacyInstruction {
                block,
                instruction_index,
                name,
            } => {
                write!(
                    f,
                    "Unsupported legacy instruction '{}' in block {} at {} (enable rewrite passes)",
                    name, block, instruction_index
                )
            }
            VerificationError::MissingCheckpointAroundAwait {
                block,
                instruction_index,
                position,
            } => {
                write!(
                    f,
                    "Missing {} checkpoint around await in block {} at instruction {}",
                    position, block, instruction_index
                )
            }
            VerificationError::EdgeCopyStrictViolation {
                block,
                value,
                pred_block,
                reason,
            } => {
                if let Some(pb) = pred_block {
                    write!(
                        f,
                        "EdgeCopyStrictViolation for value {} at merge block {} from pred {}: {}",
                        value, block, pb, reason
                    )
                } else {
                    write!(
                        f,
                        "EdgeCopyStrictViolation for value {} at merge block {}: {}",
                        value, block, reason
                    )
                }
            }
            VerificationError::RetBlockSideEffect {
                block,
                instruction_index,
                name,
            } => {
                write!(
                    f,
                    "RetBlockSideEffect: side-effecting '{}' at block {} before return (instr #{})",
                    name, block, instruction_index
                )
            }
            VerificationError::StringKernelPlanViolation { value, reason } => {
                write!(
                    f,
                    "StringKernelPlanViolation for value {}: {}",
                    value, reason
                )
            }
            VerificationError::RuneContractViolation {
                block,
                instruction_index,
                contract,
                instruction,
                reason,
            } => {
                write!(
                    f,
                    "RuneContractViolation contract={} instruction={} at block {} instruction {}: {}",
                    contract, instruction, block, instruction_index, reason
                )
            }
            VerificationError::InlinePlanViolation {
                function,
                tag,
                block,
                instruction_index,
                reason,
            } => {
                if let (Some(block), Some(instruction_index)) = (block, instruction_index) {
                    write!(
                        f,
                        "InlinePlanViolation tag={} function={} at block {} instruction {}: {}",
                        tag, function, block, instruction_index, reason
                    )
                } else {
                    write!(
                        f,
                        "InlinePlanViolation tag={} function={}: {}",
                        tag, function, reason
                    )
                }
            }
            VerificationError::ExactNumericRangeViolation {
                function,
                block,
                instruction_index,
                box_name,
                field,
                declared_type_name,
                value,
                min,
                max,
                reason,
            } => {
                write!(
                    f,
                    "[mir/verify:numeric_range] function={} at block {} instruction {} field={}.{} declared_type={} value={} range={}..={} reason={}",
                    function,
                    block,
                    instruction_index,
                    box_name,
                    field,
                    declared_type_name,
                    value,
                    min,
                    max,
                    reason
                )
            }
            VerificationError::ExactNumericDynamicCheckRequired {
                function,
                block,
                instruction_index,
                box_name,
                field,
                declared_type_name,
                value,
                producer,
                reason,
            } => {
                write!(
                    f,
                    "[mir/verify:numeric_dynamic_check_required] function={} at block {} instruction {} field={}.{} declared_type={} value={} producer={} reason={}",
                    function,
                    block,
                    instruction_index,
                    box_name,
                    field,
                    declared_type_name,
                    value,
                    producer,
                    reason
                )
            }
            VerificationError::ExactNumericContractProofMissing {
                function,
                block,
                instruction_index,
                box_name,
                field,
                declared_type_name,
                value,
                reason,
            } => {
                write!(
                    f,
                    "[mir/verify:type_contract_proof_missing] function={} at block {} instruction {} field={}.{} declared_type={} value={} reason={}",
                    function,
                    block,
                    instruction_index,
                    box_name,
                    field,
                    declared_type_name,
                    value,
                    reason
                )
            }
            VerificationError::HakoAllocPageLifecycleInvariantViolation { owner, reason } => {
                write!(
                    f,
                    "[mir/verify:hako_alloc_page_lifecycle] owner={} reason={}",
                    owner, reason
                )
            }
            VerificationError::ModuleMetadataInvariantViolation { key, owner, reason } => {
                write!(
                    f,
                    "[mir/verify:module_metadata] key={} owner={} reason={}",
                    key, owner, reason
                )
            }
            VerificationError::ProvenOwnershipViolation { function, value, acquired, exit, fault, reason } => write!(
                f,
                "[freeze:contract][ownership/proven-exit-violation] function={function} value={value} acquired={acquired} exit={exit} outcome={} reason={reason}",
                if *fault { "fault" } else { "normal" }
            ),
            VerificationError::FastMemContractViolation {
                function,
                block,
                instruction_index,
                region,
                contract,
                reason,
            } => {
                write!(
                    f,
                    "[mir/verify:fastmem] function={} block={} instruction={} region={} contract={} reason={}",
                    function,
                    block
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "none".to_string()),
                    instruction_index
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "none".to_string()),
                    region
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "none".to_string()),
                    contract.as_deref().unwrap_or("none"),
                    reason
                )
            }
        }
    }
}
