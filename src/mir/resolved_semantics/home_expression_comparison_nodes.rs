//! One source-derived comparison plan; physical writers bind its ordered operands.
//! This conversion owns representation selection, never source admission or MIR validation.
use super::*;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
use crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ComparisonExecutionKindV1 {
    Scalar(super::super::super::SourceScalarKind),
    DynamicScalarEquality { dynamic_left: bool },
    Null,
    /// The operand classes alone decide whether they are equal.
    KnownEquality { equal: bool },
    /// Two live Homes compare by object identity (BoxRef `==`).
    ObjectIdentity,
    Text,
    /// The recursive comparison writer checks the original borrowed formal.
    BorrowedInteger,
    /// An opaque integer extraction needs the original carrier orientation;
    /// otherwise the existing checked Text operation supplies the Bool directly.
    Checked {
        integer_carrier_left: Option<bool>,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ComparisonExecutionPlanV1 {
    operator: crate::mir::CompareOp,
    operands: Option<[usize; 2]>,
    kind: ComparisonExecutionKindV1,
}
impl ComparisonExecutionPlanV1 {
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn observed_null_v1(
        operator: crate::mir::CompareOp,
        operands: [usize; 2],
    ) -> Option<Self> {
        matches!(
            operator,
            crate::mir::CompareOp::Eq | crate::mir::CompareOp::Ne
        )
        .then_some(Self {
            operator,
            operands: Some(operands),
            kind: ComparisonExecutionKindV1::Null,
        })
    }

    pub(crate) fn operator(self) -> crate::mir::CompareOp {
        self.operator
    }
    pub(crate) fn mir_operator_v1(self) -> crate::mir::CompareOp {
        match self.kind {
            ComparisonExecutionKindV1::DynamicScalarEquality { dynamic_left } =>
                crate::mir::CompareOp::DynamicScalarEquality {
                    negated: self.operator == crate::mir::CompareOp::Ne,
                    dynamic_left,
                },
            _ => self.operator,
        }
    }

    pub(crate) fn operands(self) -> Option<[usize; 2]> {
        self.operands
    }
    pub(crate) fn kind(self) -> ComparisonExecutionKindV1 {
        self.kind
    }
    pub(crate) fn requires_fault_frame(self) -> bool {
        matches!(self.kind, ComparisonExecutionKindV1::Checked { .. })
    }
}

impl CheckedExpressionEvaluationV1 {
    /// The only execution-form conversion. Immutable source laws and exact
    /// operand evidence are required together; neither MIR nor ABI chooses a form.
    pub(crate) fn comparison_plan_v1(
        &self,
        node: usize,
    ) -> Result<Option<ComparisonExecutionPlanV1>, &'static str> {
        use crate::mir::dynamic_operator_contract::{
            DynamicOperatorFaultV1 as Fault, DynamicOperatorNormalResultV1 as Normal,
            DynamicOperatorSuspensionV1 as Suspension, DynamicOperatorValueClassV1 as Class,
        };
        use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1 as Value;
        use ComparisonExecutionKindV1 as Kind;
        let Some(binary) = self.source.nodes().get(node).and_then(|row| row.binary()) else {
            return Ok(None);
        };
        let Some(operator) = binary.operator().compare_op() else {
            return Ok(None);
        };
        let mut loans = self.operations.iter().filter(|loan| loan.node() == node);
        let Some(loan) = loans.next() else {
            return Ok(None);
        };
        let error = "bool-condition/text-comparison-source";
        if loans.next().is_some() || !Rc::ptr_eq(loan.source(), &self.source) {
            return Err(error);
        }
        let index = |site| {
            self.source
                .nodes()
                .iter()
                .position(|row| row.site() == site)
                .ok_or(error)
        };
        let operands = [index(binary.lhs())?, index(binary.rhs())?];
        let plan = |kind| {
            Some(ComparisonExecutionPlanV1 {
                operator,
                operands: Some(operands),
                kind,
            })
        };
        if loan.nullable_field_null_v1().is_some()
            || loan.nullable_null_v1().is_some()
            || loan.nullable_alias_null_v1().is_some()
            || loan.direct_null_v1().is_some()
        {
            return Ok(plan(Kind::Null));
        }
        if let Some((_, equal)) = loan.known_equality_v1() {
            return Ok(plan(Kind::KnownEquality { equal }));
        }
        if loan.object_identity_v1().is_some() {
            return Ok(plan(Kind::ObjectIdentity));
        }
        let Some(envelope) = loan.single_envelope() else {
            return Ok(None);
        };
        let domain = envelope.domain();
        if envelope.normal_result() != Normal::TrivialBool
            || crate::mir::resolved_value_profile::expression_class::comparison_operator_family_v1(
                binary.operator(),
            ) != Some(domain.family())
        {
            return Err(error);
        }
        let exact = match (domain.left(), domain.right()) {
            (Class::I64, Class::I64) => Some((
                Value::I64,
                Kind::Scalar(super::super::super::SourceScalarKind::Integer),
            )),
            (Class::Bool, Class::Bool) => Some((
                Value::Bool,
                Kind::Scalar(super::super::super::SourceScalarKind::Bool),
            )),
            (Class::String, Class::String) => Some((Value::String, Kind::Text)),
            _ => None,
        };
        if let Some((class, kind)) = exact {
            if envelope.fault() != Fault::NoSourceFault
                || envelope.suspension() != Suspension::NonSuspending
                || envelope.lifecycle().is_some()
                || operands.iter().any(|&node| {
                    self.class(node) != Some(ExpressionLeafClassV1::Value(class))
                        || self.transfers_node(node)
                })
            {
                return Err(error);
            }
            return Ok(plan(kind));
        }
        if matches!(
            (domain.left(), domain.right()),
            (Class::Dynamic, Class::Null) | (Class::Null, Class::Dynamic)
        ) {
            if operator != crate::mir::CompareOp::Eq
                || envelope.fault() != Fault::NoSourceFault
                || envelope.suspension() != Suspension::NonSuspending
                || envelope.lifecycle().is_some()
                || operands
                    .iter()
                    .filter(|&&node| {
                        matches!(
                            self.source.nodes()[node].source(),
                            ExpressionNodeSourceV1::Literal(
                                super::super::super::ResolvedLiteralSourceV1::Null
                            )
                        )
                    })
                    .count()
                    != 1
            {
                return Err(error);
            }
            return Ok(plan(Kind::Null));
        }
        use crate::mir::CompareOp::{Eq, Ge, Gt, Le, Lt, Ne};
        match (domain.left(), domain.right(), operator) {
            (Class::Dynamic, Class::I64 | Class::Bool, Eq | Ne)
            | (Class::I64 | Class::Bool, Class::Dynamic, Eq | Ne) => {
                if envelope.fault() != Fault::MalformedCarrierBeforeResultNoOperandMutationNoRebind
                    || envelope.suspension() != Suspension::NonSuspending
                    || envelope.lifecycle().is_some()
                    || operands.iter().any(|&node| self.transfers_node(node))
                {
                    return Err(error);
                }
                return Ok(plan(Kind::DynamicScalarEquality { dynamic_left: domain.left() == Class::Dynamic }));
            }
            _ => {}
        }
        let carrier_left = match (domain.left(), domain.right(), operator) {
            (Class::Dynamic, Class::I64, Lt | Gt | Le | Ge) => Some(true),
            (Class::I64, Class::Dynamic, Lt | Gt | Le | Ge) => Some(false),
            _ => None,
        };
        if let Some(carrier_left) = carrier_left {
            let [left, right] = operands;
            let (carrier, integer) = if carrier_left {
                (left, right)
            } else {
                (right, left)
            };
            if let Some(CheckedExpressionReferenceV1::DynamicEntry(read)) = self.references.get(&carrier) {
                if read.integer_order().is_some_and(|proof| {
                    proof.site().site() == self.source.nodes()[node].site()
                        && proof.tagged_on_left() == carrier_left
                        && proof.matches_order_read(&self.source, self.source.nodes()[carrier].site(), read.requirement().formal().1)
                }) {
                    return Ok(plan(Kind::BorrowedInteger));
                }
            }
            return Ok(self
                .has_checked_integer_carrier_v1(carrier, integer)
                .then(|| {
                    plan(Kind::Checked {
                        integer_carrier_left: Some(carrier_left),
                    })
                })
                .flatten());
        }
        // The Text compare borrows either carrier; two carriers only test equality.
        if matches!(
            (domain.left(), domain.right(), operator),
            (Class::String, Class::Dynamic, _) | (Class::Dynamic, Class::String, _)
                | (Class::Dynamic, Class::Dynamic, Eq | Ne)
        ) {
            return Ok(plan(Kind::Checked {
                integer_carrier_left: None,
            }));
        }
        Ok(None)
    }
    /// A checked integer view borrows the original live carrier. A Call's
    /// owned Normal result retains its own expression cleanup obligation.
    fn has_checked_integer_carrier_v1(&self, carrier: usize, integer: usize) -> bool {
        use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1 as Class;
        let carrier_node = &self.source.nodes()[carrier];
        let borrowed = self.borrowed_dynamic_carrier_read_v1(carrier)
            && matches!(carrier_node.source(), ExpressionNodeSourceV1::Reference(_));
        let acquired = self.owned_result_nodes().contains(&carrier)
            && self.calls.iter().any(|call| call.site().site() == carrier_node.site()
                && call.dynamic_invocation_result_lifecycle_v1().is_some());
        (borrowed || acquired)
            && self.class(carrier) == Some(ExpressionLeafClassV1::Value(Class::Dynamic))
            && self.class(integer) == Some(ExpressionLeafClassV1::Value(Class::I64))
            && !self.transfers_node(carrier)
            && !self.transfers_node(integer)
            && matches!(self.source.nodes()[integer].source(), ExpressionNodeSourceV1::Reference(_)
                | ExpressionNodeSourceV1::Literal(super::super::ResolvedLiteralSourceV1::Integer(_)))
    }
}

impl CheckedExpressionEvaluationV1 {
    /// Checked Core reads borrow their local receiver through the shared path
    /// read. Frame-free reads keep their existing comparison route.
    fn comparison_core_uses_path_read_v1(
        core: &crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1,
    ) -> bool {
        core.local_receiver_v1().is_some() && core.source().target().frame_free_read_law_v1().is_none()
    }

    /// A `null` literal that a null comparison reads.
    pub(crate) fn is_compared_null_v1(&self, node: usize) -> bool {
        matches!(self.source.nodes()[node].source(), ExpressionNodeSourceV1::Literal(
                super::super::ResolvedLiteralSourceV1::Null))
            && self.operations().iter().any(|loan| {
                self.comparison_plan_v1(loan.node()).ok().flatten().is_some_and(|plan| {
                    plan.kind() == ComparisonExecutionKindV1::Null
                        && plan.operands().is_some_and(|operands| operands.contains(&node))
                })
            })
    }

    /// A `null` literal no one reads: the comparison over it is a constant.
    /// Lower never materializes it.
    pub(crate) fn is_unread_null_v1(&self, node: usize) -> bool {
        matches!(self.source.nodes()[node].source(), ExpressionNodeSourceV1::Literal(
                super::super::ResolvedLiteralSourceV1::Null))
            && self.operations().iter().any(|loan| loan.constant_operands_v1()
                .is_some_and(|operands| operands.contains(&node)))
    }

    pub(super) fn is_checked_local_core_receiver_v1(&self, node: usize) -> bool {
        self.cores.iter().any(|(&call, core)| {
            core.matches_plan(&self.source, call)
                && Self::comparison_core_uses_path_read_v1(core)
                && core.source().source().receiver_site() == self.source.nodes()[node].site()
        })
    }
    pub(super) fn comparison_input_order_v1(
        &self,
        comparison: usize,
        allow_dynamic_call: bool,
    ) -> Option<Vec<usize>> {
        let plan = self.comparison_plan_v1(comparison).ok()??;
        let root = self.source.nodes().get(comparison)?;
        let prefix = root.site().node().segments();
        let computed_scalar = allow_dynamic_call
            && matches!(plan.kind(), ComparisonExecutionKindV1::Scalar(_))
            && self.cores.iter().any(|(&node, core)| {
                self.source.nodes()[node]
                    .site()
                    .node()
                    .segments()
                    .starts_with(prefix)
                    && core.matches_plan(&self.source, node)
                    && core.scalar_read_result_class_v1().is_some()
            });
        let owns_comparison_input = matches!(plan.kind(), ComparisonExecutionKindV1::DynamicScalarEquality { .. }
            | ComparisonExecutionKindV1::Null)
            && plan.operands()?.iter().any(|node| self.owned_result_nodes().contains(node));
        if !computed_scalar && !owns_comparison_input
            && !matches!(plan.kind(), ComparisonExecutionKindV1::Text | ComparisonExecutionKindV1::KnownEquality { .. })
            && !(allow_dynamic_call
                && matches!(
                    plan.kind(),
                    ComparisonExecutionKindV1::Checked {
                        integer_carrier_left: None
                    }
                ))
        {
            return None;
        }
        let order: Vec<_> = self
            .order
            .iter()
            .copied()
            .filter(|node| {
                *node != comparison
                    && self.source.nodes()[*node]
                        .site()
                        .node()
                        .segments()
                        .starts_with(prefix)
                    && (!allow_dynamic_call
                        || !self.transfers_node(*node)
                        || self.is_checked_local_core_receiver_v1(*node))
            })
            .collect();
        // Eager Core projection needs ordinary receiver values. Identity-owned
        // receivers retain their existing field/operation writer and descent.
        if computed_scalar
            && order
                .iter()
                .filter_map(|node| self.cores.get(node))
                // A Core call that borrows its receiver by the one
                // shared path read never reads it as an ordinary receiver value.
                .filter(|core| !Self::comparison_core_uses_path_read_v1(core))
                .any(|core| {
                    self.source
                        .nodes()
                        .iter()
                        .position(|node| node.site() == core.source().source().receiver_site())
                        .is_none_or(|receiver| {
                            self.node_is_identity(receiver)
                                || self.transfers_node(receiver)
                                || !order.contains(&receiver)
                        })
                })
        {
            return None;
        }
        if allow_dynamic_call {
            let dynamic_positions: Vec<_> = order
                .iter()
                .enumerate()
                .filter_map(|(position, node)| {
                    self.calls
                        .iter()
                        .any(|call| {
                            call.site().site() == self.source.nodes()[*node].site()
                                && call.dynamic_invocation_result_lifecycle_v1().is_some()
                        })
                        .then_some(position)
                })
                .collect();
            if dynamic_positions.len() > 1
                || dynamic_positions.first().is_some_and(|position| {
                    order[*position + 1..].iter().any(|node| {
                        !matches!(
                            self.source.nodes()[*node].source(),
                            ExpressionNodeSourceV1::Reference(_)
                                | ExpressionNodeSourceV1::Literal(
                                    super::super::ResolvedLiteralSourceV1::String(_)
                                        | super::super::ResolvedLiteralSourceV1::Integer(_)
                                        | super::super::ResolvedLiteralSourceV1::Bool(_)
                                        | super::super::ResolvedLiteralSourceV1::Null
                                )
                        )
                    })
                })
            {
                return None;
            }
        }
        for &node in &order {
            let original = &self.source.nodes()[node];
            // Its Core call reads it by the shared path read (see above).
            if self.is_checked_local_core_receiver_v1(node) {
                continue;
            }
            if self.transfers_node(node)
                || self.node_is_identity(node)
                || !matches!(original.children(), crate::mir::resolved_value_profile::expression_children::ExpressionChildrenV1::Known(children)
                    if children.iter().all(|child| child.reach == crate::mir::resolved_value_profile::expression_children::ExpressionChildReachV1::Always))
            {
                return None;
            }
            match original.source() {
                ExpressionNodeSourceV1::Reference(_) | ExpressionNodeSourceV1::Literal(
                    super::super::ResolvedLiteralSourceV1::Integer(_) | super::super::ResolvedLiteralSourceV1::String(_)
                        | super::super::ResolvedLiteralSourceV1::Bool(_) | super::super::ResolvedLiteralSourceV1::Null) => {},
                ExpressionNodeSourceV1::MethodCall
                    if self.cores.get(&node).is_some_and(|core| core.matches_plan(&self.source, node))
                        || allow_dynamic_call && self.calls.iter().any(|call|
                            call.site().site() == self.source.nodes()[node].site()
                                && call.dynamic_invocation_result_lifecycle_v1().is_some()) => {},
                ExpressionNodeSourceV1::Binary(binary) if binary.operator() == crate::mir::resolved_semantics::ResolvedBinaryOperatorV1::Add
                    && (self.class(node) == Some(ExpressionLeafClassV1::Value(
                        crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::I64))
                        || allow_dynamic_call && self.operations().iter().any(|loan| {
                            loan.node() == node
                                && Rc::ptr_eq(loan.source(), self.source())
                                && matches!(loan.normal_result_v1(), Some(
                                    crate::mir::dynamic_operator_contract::DynamicOperatorNormalResultV1::OwnedStringValue
                                        | crate::mir::dynamic_operator_contract::DynamicOperatorNormalResultV1::SelfContainedNonAliasingDynamicCarrier))
                        })) => {},
                _ => return None,
            }
        }
        (!order.is_empty()).then_some(order)
    }
}

impl ComparisonExecutionPlanV1 {
    /// Retain the old representation for original comparisons whose
    /// raw execution owner cannot yet lend the exact carrier.
    pub(crate) fn original_null_v1(
        source: &crate::mir::resolved_semantics::ResolvedExpressionSourceInventoryV1,
        site: &crate::mir::resolved_semantics::SourceExprSiteV1,
    ) -> Option<Self> {
        let binary = source.binary(site)?;
        let operator = binary.operator().compare_op()?;
        let is_null = |site| {
            matches!(
                source.literal(site),
                Some(crate::mir::resolved_semantics::ResolvedLiteralSourceV1::Null)
            )
        };
        (matches!(
            operator,
            crate::mir::CompareOp::Eq | crate::mir::CompareOp::Ne
        ) && (is_null(binary.lhs()) ^ is_null(binary.rhs())))
        .then_some(Self {
            operator,
            operands: None,
            kind: ComparisonExecutionKindV1::Null,
        })
    }

    pub(crate) fn instruction_v1(
        self,
        dst: crate::mir::ValueId,
        lhs: crate::mir::ValueId,
        rhs: crate::mir::ValueId,
    ) -> Option<crate::mir::MirInstruction> {
        match self.kind {
            ComparisonExecutionKindV1::KnownEquality { equal } => Some(crate::mir::MirInstruction::Const {
                dst,
                value: crate::mir::ConstValue::Bool(equal != (self.operator == crate::mir::CompareOp::Ne)),
            }),
            ComparisonExecutionKindV1::Null => Some(crate::mir::MirInstruction::NullCompare {
                dst,
                op: self.operator,
                lhs,
                rhs,
            }),
            ComparisonExecutionKindV1::DynamicScalarEquality { .. } => Some(crate::mir::MirInstruction::Compare {
                dst,
                op: self.mir_operator_v1(),
                lhs,
                rhs,
            }),
            ComparisonExecutionKindV1::Scalar(_) | ComparisonExecutionKindV1::ObjectIdentity => Some(crate::mir::MirInstruction::Compare {
                dst,
                op: self.operator,
                lhs,
                rhs,
            }),
            _ => None,
        }
    }
}
