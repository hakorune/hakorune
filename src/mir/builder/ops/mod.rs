//! Operator Building Orchestrator Module
//!
//! **Purpose**: Coordinate operator lowering through specialized submodules
//!
//! ## Architecture Overview
//!
//! This module serves as the orchestrator for all operator-level MIR building,
//! delegating to specialized semantic modules and live associated-input
//! descent owners organized by single responsibility:
//!
//! ```text
//! ops/ (587 lines → 1,098 lines with documentation)
//! ├── mod.rs                              - Orchestrator with wrapper methods
//! ├── binary_expression_descent.rs        - Associated-input ordinary Binary descent
//! ├── converters.rs            (105 lines)  - AST → MIR operator conversion
//! ├── arithmetic.rs            (287 lines)  - Arithmetic ops (Add, Sub, Mul, etc.)
//! ├── comparison.rs            (130 lines)  - Comparison ops (Eq, Lt, Ge, etc.)
//! ├── logical_shortcircuit.rs  (169 lines)  - Logical ops (&&, ||)
//! └── unary.rs                 (211 lines)  - Unary ops (-, !, ~)
//! ```
//!
//! ## Design Pattern: Owner + Delegation
//!
//! The raw expression dispatcher partitions source operators before entering
//! this module's associated-input owners. Completion then delegates to the
//! specialized semantic modules:
//!
//! 1. **Raw/default partition**: `ASTNode::BinaryOp` selects ordinary or
//!    short-circuit descent exactly once.
//! 2. **Associated-input owners**: demand children in the family-specific
//!    order.
//! 3. **Semantic completion**: arithmetic, comparison, and short-circuit
//!    owners emit the MIR result.
//!
//! ## Module Responsibilities
//!
//! ### 1. converters.rs - AST → MIR Conversion
//! - **Purpose**: Pure AST → MIR operator enum conversion
//! - **Key Functions**:
//!   - `convert_binary_operator` - BinaryOperator → BinaryOpType
//!   - `convert_unary_operator` - String → UnaryOp
//! - **No side effects**: Pure conversion only
//!
//! ### 2. arithmetic.rs - Arithmetic Operations
//! - **Purpose**: Handle arithmetic binary operations
//! - **Operations**: Add, Sub, Mul, Div, Mod, Shl, Shr, BitAnd, BitOr, BitXor
//! - **Key Features**:
//!   - Direct MIR routing for the complete arithmetic family
//!   - Type facts classification (String vs Integer for Add)
//!   - Core-13 pure expansion (ssot::binop_lower)
//! - **Phase Context**: Phase 2.11 Core-13 pure BinOp
//!
//! ### 3. comparison.rs - Comparison Operations
//! - **Purpose**: Handle comparison operations
//! - **Operations**: Eq, Ne, Lt, Le, Gt, Ge
//! - **Key Features**:
//!   - Direct MIR comparison routing
//!   - IntegerBox cast detection and TypeOp insertion
//!   - LocalSSA finalization (ensure_local_ssa)
//! - **Phase Context**: Phase 2.11 Core-13 pure Compare
//!
//! ### 4. logical_shortcircuit.rs - Logical Operations
//! - **Purpose**: Logical short-circuit evaluation
//! - **Operations**: && (And), || (Or)
//! - **Key Features**:
//!   - 3-predecessor merge (skip/rhs_true/rhs_false)
//!   - Variable map snapshotting and merging
//!   - PHI construction for result value
//!   - Control-flow lowering (not simple BinOp!)
//! - **Phase Context**: Phase 142 JoinIR suffix router integration
//!
//! ### 5. unary.rs - Unary Operations
//! - **Purpose**: Handle unary operations
//! - **Operations**: - (Neg), ! (Not), ~ (BitNot)
//! - **Key Features**:
//!   - Direct MIR unary routing
//!   - Core-13 pure expansion:
//!     - Neg: `Sub 0-x`
//!     - Not: `Compare Eq x-false`
//!     - BitNot: `XOR x-(-1)`
//! - **Phase Context**: Phase 2.11 Core-13 pure UnaryOp
//!
//! ## Benefits of This Architecture
//!
//! 1. **Single Responsibility**: Each module has one operator domain
//! 2. **Improved Testability**: Independent module testing
//! 3. **Better Maintainability**: Changes isolated to responsible module
//! 4. **Enhanced Discoverability**: Clear naming and navigation
//! 5. **Type Safety**: Type facts integration clearly isolated
//!
//! ## Similar Patterns in Codebase
//!
//! This follows the same pattern as:
//! - `lifecycle.rs` - Orchestrator + 4 specialized modules (623 → 4 files)
//! - `stmts.rs` - Orchestrator + 5 specialized modules (681 → 5 files)
//! - All part of Phase 29bq+ cleanliness campaign
//!
//! ## Integration Points
//!
//! - **Called by**: MirBuilder expression building
//! - **Calls**: Specialized operator builders in submodules
//! - **Type Facts**: arithmetic.rs and comparison.rs integrate with type_facts module
//! - **JoinIR**: logical_shortcircuit.rs creates control-flow with PHI nodes
//!
//! ## Phase Context
//!
//! - **Phase 29bq+**: Cleanliness campaign - large file modularization
//! - **Refactoring**: 587-line ops.rs → 5 specialized modules
//! - **Preserved**: All Phase comments, functionality, Core-13 pure expansion

use super::ValueId;
use crate::ast::BinaryOperator;

pub(super) mod arithmetic;
mod binary_expression_descent;
pub(in crate::mir::builder) use binary_expression_descent::{
    drive_ordinary_binary_expression_v1, BinaryExpressionDescentPortV1, ComparisonSourceV1, RawLegacyBinaryInputV1,
};
#[cfg(test)]
mod binary_expression_descent_tests;
#[cfg(test)]
mod binary_expression_raw_tests;
pub(super) mod comparison;
pub(in crate::mir) use crate::mir::function::integer_comparison_record::CompletedOrdinaryComparisonV1;
pub(super) mod converters;
pub(super) mod logical_shortcircuit;
pub(in crate::mir::builder) use logical_shortcircuit::ShortCircuitSourceSlotsV1;
pub(in crate::mir) use logical_shortcircuit::CompletedLogicalShortCircuitV1;
mod short_circuit_expression_descent;
pub(in crate::mir::builder) use short_circuit_expression_descent::{
    drive_short_circuit_expression_v1, RawLegacyShortCircuitInputV1,
    ShortCircuitExpressionDescentPortV1,
};
#[cfg(test)]
mod short_circuit_expression_descent_tests;
#[cfg(test)]
mod short_circuit_expression_raw_tests;
pub(super) mod unary;
use converters::BinaryOpType;
pub(in crate::mir::builder) use unary::{
    lower_prepared_raw_unary_with_port_v1, PreparedRawUnaryV1,
};

impl super::MirBuilder {
    pub(in crate::mir::builder) fn build_binary_op_from_values(
        &mut self,
        operator: BinaryOperator,
        lhs_raw: ValueId,
        rhs_raw: ValueId,
    ) -> Result<ValueId, String> {
        self.build_binary_op_from_values_recorded(operator, lhs_raw, rhs_raw)
            .map(|completed| completed.value())
    }

    pub(in crate::mir) fn build_binary_op_from_values_recorded(
        &mut self,
        operator: BinaryOperator,
        lhs_raw: ValueId,
        rhs_raw: ValueId,
    ) -> Result<CompletedOrdinaryBinaryV1, String> {
        self.build_binary_op_with_divisor_proof_recorded(operator, lhs_raw, rhs_raw, None)
    }

    /// The same lane with Resolve's positive-divisor proof for this site,
    /// when it issued one (`proven_positive_divisor_at_v1`).
    pub(in crate::mir) fn build_binary_op_with_divisor_proof_recorded(
        &mut self,
        operator: BinaryOperator,
        lhs_raw: ValueId,
        rhs_raw: ValueId,
        divisor_proof: Option<i64>,
    ) -> Result<CompletedOrdinaryBinaryV1, String> {
        let mir_op = converters::convert_binary_operator(operator.clone())?;
        self.refuse_settled_operand_kinds_v1(&operator, lhs_raw, rhs_raw)?;

        match mir_op {
            // An Integer Div or Mod is written only with Resolve's proof of a
            // positive divisor: the scalar source loan's, or the proof this
            // lane received for its site. An operand whose type fact is Float
            // is not under the Integer operator law.
            BinaryOpType::Arithmetic(crate::mir::BinaryOp::Div | crate::mir::BinaryOp::Mod)
                if divisor_proof.is_none() && ![lhs_raw, rhs_raw].iter().any(|value| {
                    self.function_state.type_ctx.get_type(*value) == Some(&crate::mir::MirType::Float)
                }) =>
            {
                Err("[freeze:contract][scalar-original/divisor-unproven]".to_owned())
            }
            // Arithmetic operations
            BinaryOpType::Arithmetic(op) => {
                let lhs = crate::mir::builder::ssa::local::try_arg(self, lhs_raw)?;
                let rhs = crate::mir::builder::ssa::local::try_arg(self, rhs_raw)?;
                arithmetic::build_arithmetic_op_recorded(self, op, lhs, rhs)
                    .map(CompletedOrdinaryBinaryV1::Arithmetic)
            }
            // Comparison operations
            BinaryOpType::Comparison(op) => self
                .build_comparison_op_recorded(op, lhs_raw, rhs_raw, None, [None, None])
                .map(CompletedOrdinaryBinaryV1::Comparison),
        }
    }

    /// The one place this lane, which emits a raw operation, asks the operator
    /// law. Both kinds must be settled: a value the builder has no kind for
    /// passes.
    fn refuse_settled_operand_kinds_v1(
        &self,
        operator: &BinaryOperator,
        lhs: ValueId,
        rhs: ValueId,
    ) -> Result<(), String> {
        use crate::mir::dynamic_operator_contract::{
            operator_law_v1, BinaryRuleV1, OperandKindV1 as Kind, OperatorLawV1, OperatorUseV1,
        };
        use crate::mir::MirType;
        let kind = |value| match self.function_state.type_ctx.get_type(value)? {
            MirType::Integer => Some(Kind::I64),
            MirType::Float => Some(Kind::Float),
            MirType::Bool => Some(Kind::Bool),
            MirType::String => Some(Kind::String),
            MirType::Box(name) if name == "StringBox" => Some(Kind::String),
            MirType::Void => Some(Kind::Null),
            _ => None,
        };
        let (Some(left), Some(right)) = (kind(lhs), kind(rhs)) else {
            return Ok(());
        };
        let op = crate::mir::resolved_semantics::ResolvedBinaryOperatorV1::from(operator);
        // The language's own type errors.
        let type_error = operator_law_v1(OperatorUseV1::Binary(op.rule_v1(), left, right))
            == OperatorLawV1::TypeError;
        // Not a language error: this lane cannot compare two kinds. The raw
        // compare would compare words and no constant is made for it here. A
        // Float operand is left to the Float execution refusal at output.
        let words_differ = op.rule_v1() == BinaryRuleV1::Equality
            && left != right && left != Kind::Float && right != Kind::Float;
        if !type_error && !words_differ {
            return Ok(());
        }
        Err(format!(
            "[freeze:contract][operator/operand-domain-unsupported] operator={op:?} lhs={left:?} rhs={right:?}"
        ))
    }

    pub(in crate::mir) fn build_source_scalar_with_divisor_from_values_recorded(
        &mut self, operator: BinaryOperator, lhs_raw: ValueId, rhs_raw: ValueId,
        positive_divisor: Option<i64>,
    ) -> Result<(CompletedOrdinaryBinaryV1, [std::rc::Rc<super::ssa::local::LocalSsaPhysicalRelationV1>; 2]), String> {
        let op = match converters::convert_binary_operator(operator)? {
            BinaryOpType::Arithmetic(op @ (crate::mir::BinaryOp::Add | crate::mir::BinaryOp::Sub | crate::mir::BinaryOp::Div | crate::mir::BinaryOp::Mod)) => op,
            _ => return Err("[freeze:contract][scalar-original/operator]".into()),
        };
        if positive_divisor.is_some() && !matches!(op, crate::mir::BinaryOp::Div | crate::mir::BinaryOp::Mod) {
            return Err("[freeze:contract][scalar-original/divisor-operator]".into());
        }
        let (lhs, left_relation) = crate::mir::builder::ssa::local::checked_scalar_arg(self, lhs_raw)?;
        let (rhs, right_relation) = match positive_divisor {
            Some(value) => crate::mir::builder::ssa::local::checked_positive_divisor_arg(self, rhs_raw, value)?,
            None => crate::mir::builder::ssa::local::checked_scalar_arg(self, rhs_raw)?,
        };
        let completed = arithmetic::build_arithmetic_op_recorded(self, op, lhs, rhs)?;
        Ok((CompletedOrdinaryBinaryV1::Arithmetic(completed), [left_relation, right_relation]))
    }

    /// SAME arithmetic issuer with checked LocalSSA for a selected borrowed
    /// Mul. The caller retains the original source loan and append record.
    pub(in crate::mir::builder) fn build_borrowed_mul_from_values_recorded(
        &mut self,
        lhs_raw: ValueId,
        rhs_raw: ValueId,
    ) -> Result<CompletedOrdinaryBinaryV1, String> {
        let lhs = crate::mir::builder::ssa::local::checked_mul_arg(self, lhs_raw)?;
        let rhs = crate::mir::builder::ssa::local::checked_mul_arg(self, rhs_raw)?;
        arithmetic::build_arithmetic_op_recorded(self, crate::mir::BinaryOp::Mul, lhs, rhs)
            .map(CompletedOrdinaryBinaryV1::Arithmetic)
    }
}

/// Ordered Binary completion retains each operation's own append observation.
/// Arithmetic never fabricates a comparison observation or source proof.
#[derive(Debug)]
pub(in crate::mir) enum CompletedOrdinaryBinaryV1 {
    Arithmetic(arithmetic::CompletedOrdinaryArithmeticV1),
    Comparison(std::sync::Arc<CompletedOrdinaryComparisonV1>),
}
impl CompletedOrdinaryBinaryV1 {
    pub(in crate::mir) fn value(&self) -> ValueId {
        match self {
            Self::Arithmetic(completed) => completed.value,
            Self::Comparison(completed) => completed.value,
        }
    }
    pub(in crate::mir) fn comparison_original(
        &self,
    ) -> Option<&(crate::mir::BasicBlockId, crate::mir::MirInstruction)> {
        match self {
            Self::Comparison(completed) => Some(completed.original()),
            Self::Arithmetic(_) => None,
        }
    }
    pub(in crate::mir) fn arithmetic_original(
        &self,
    ) -> Option<&(crate::mir::BasicBlockId, crate::mir::MirInstruction)> {
        match self {
            Self::Arithmetic(completed) => completed.original(),
            Self::Comparison(_) => None,
        }
    }
}
