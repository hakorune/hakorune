use std::collections::{BTreeMap, BTreeSet};

use crate::ast::{ASTNode, BinaryOperator, LiteralValue, UnaryOperator};
use crate::mir::builder::{
    CanonicalSameModuleCallableKeyV1, VerifiedSameModuleCallableDeclarationV1,
};
use crate::mir::dynamic_operator_contract::{
    issue_dynamic_operator_execution_envelope_v1, DynamicOperatorDomainV1, DynamicOperatorFamilyV1,
    DynamicOperatorValueClassV1,
};
use crate::mir::resolved_semantics::borrowed_integer_comparison::checked_borrowed_integer_order_v1;
use crate::mir::resolved_semantics::{
    ExprChildRoleV1, ResolvedBinaryOperatorV1, SourceExprSiteV1, SourcePathV1,
};
use crate::mir::source_call_target::VerifiedSourceStaticCallTargetCatalogV1;
use crate::mir::source_core_receiver::{SourceCoreReceiverFactV1, VerifiedSourceCoreReceiverV1};

use super::call_proof::CallProofContextV1;
use super::{NormalIntegerComparisonV1, NormalReturnValueV1 as NormalValue};

pub(super) struct ExpressionProofV1 {
    pub(super) admission: I64ExpressionFactV1,
    reaching: ReachingNormalValueV1,
    condition: Option<ConditionProofV1>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct ReachingNormalValueV1 {
    kind: NormalValue,
    original_formal: Option<u32>,
    comparison: Option<SourceExprSiteV1>,
}

impl ReachingNormalValueV1 {
    fn merge(&self, other: &Self) -> Option<Self> {
        let original_formal = self
            .original_formal
            .filter(|_| self.original_formal == other.original_formal);
        let kind = if self.kind == other.kind {
            self.kind
        } else if original_formal.is_some()
            && matches!(
                (self.kind, other.kind),
                (NormalValue::Borrowed, NormalValue::I64)
                    | (NormalValue::I64, NormalValue::Borrowed)
            )
        {
            // Both paths still hold the same argument. The unchecked path
            // prevents an I64 result, but the borrow can still be returned.
            NormalValue::Borrowed
        } else {
            return None;
        };
        let comparison = (kind == NormalValue::I64
            && original_formal.is_some()
            && self.comparison == other.comparison)
            .then(|| self.comparison.clone())
            .flatten();
        Some(Self {
            kind,
            original_formal,
            comparison,
        })
    }
}

type NormalBindingsV1 = BTreeMap<String, ReachingNormalValueV1>;

struct ConditionProofV1 {
    on_true: NormalBindingsV1,
    on_false: NormalBindingsV1,
}

impl ConditionProofV1 {
    fn from_bindings(bindings: &NormalBindingsV1) -> Self {
        Self {
            on_true: bindings.clone(),
            on_false: bindings.clone(),
        }
    }
}

fn merge_normal_bindings(mut left: NormalBindingsV1, right: &NormalBindingsV1) -> NormalBindingsV1 {
    left.retain(|name, value| {
        let Some(joined) = right.get(name).and_then(|other| value.merge(other)) else {
            return false;
        };
        *value = joined;
        true
    });
    left
}

impl From<I64ExpressionFactV1> for ExpressionProofV1 {
    fn from(admission: I64ExpressionFactV1) -> Self {
        Self {
            admission,
            reaching: ReachingNormalValueV1::default(),
            condition: None,
        }
    }
}

impl ExpressionProofV1 {
    fn with_normal(mut self, normal: NormalValue) -> Self {
        self.reaching = ReachingNormalValueV1 {
            kind: normal,
            original_formal: None,
            comparison: None,
        };
        self
    }

    pub(super) fn normal_kind(&self) -> NormalValue {
        self.reaching.kind
    }
}

use super::call_row::{
    CallableResultCallRowsV1, VerifiedCallableResultCallSiteV1, VerifiedCallableResultEvidenceV1,
};
use super::requirements::{union_requirements, RequirementSetV1};
use super::{
    CallableResultCatalogErrorV1, CallableResultUnavailableReasonV1,
    VerifiedCallableResultDispositionV1,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum I64ExpressionFactV1 {
    Exact(RequirementSetV1),
    /// A box value; its constructor arguments keep the exact-i64 operand requirements of their proofs.
    ExactNominalBox(String, RequirementSetV1),
    /// Source class and the original admission fact are independent. Retaining
    /// a class grants no call, input ABI, ownership or transfer permission.
    KnownValueClass {
        class: super::CallableSourceValueClassV1,
        admission: Box<I64ExpressionFactV1>,
    },
    ExactString,
    /// A Bool result keeps the exact-i64 operand requirements of its proof (R13).
    ExactBool(RequirementSetV1),
    KnownNonI64,
    Unknown(CallableResultUnavailableReasonV1),
    PendingDependency,
    Conflict,
}

impl I64ExpressionFactV1 {
    pub(super) fn admission_fact(&self) -> &Self {
        let mut fact = self;
        while let Self::KnownValueClass { admission, .. } = fact {
            fact = admission;
        }
        fact
    }
    pub(super) fn source_value_class(&self) -> Option<super::CallableSourceValueClassV1> {
        match self {
            Self::ExactNominalBox(class, _) => {
                Some(super::CallableSourceValueClassV1::NominalBox(class.clone()))
            }
            Self::KnownValueClass { class, .. } => Some(class.clone()),
            _ => None,
        }
    }
    pub(super) fn with_source_value_class(self, class: super::CallableSourceValueClassV1) -> Self {
        Self::KnownValueClass {
            class,
            admission: Box::new(self),
        }
    }
    pub(super) fn exact_empty() -> Self {
        Self::Exact(BTreeSet::new())
    }

    pub(super) fn merge_paths(left: &Self, right: &Self) -> Self {
        let merged = Self::merge_admission_paths(left.admission_fact(), right.admission_fact());
        match (left.source_value_class(), right.source_value_class()) {
            (Some(class), Some(other))
                if class == other && merged.source_value_class().as_ref() != Some(&class) =>
            {
                merged.with_source_value_class(class)
            }
            _ => merged,
        }
    }
    fn merge_admission_paths(left: &Self, right: &Self) -> Self {
        match (left, right) {
            (Self::PendingDependency, _) | (_, Self::PendingDependency) => Self::PendingDependency,
            (Self::Exact(left), Self::Exact(right)) => Self::Exact(union_requirements(left, right)),
            (
                Self::ExactNominalBox(left, left_requirements),
                Self::ExactNominalBox(right, right_requirements),
            ) if left == right => Self::ExactNominalBox(
                left.clone(),
                union_requirements(left_requirements, right_requirements),
            ),
            (Self::ExactString, Self::ExactString) => Self::ExactString,
            (Self::ExactBool(left), Self::ExactBool(right)) => {
                Self::ExactBool(union_requirements(left, right))
            }
            (Self::KnownNonI64, Self::KnownNonI64) => Self::KnownNonI64,
            (Self::Unknown(left), Self::Unknown(right)) if left == right => {
                Self::Unknown(left.clone())
            }
            _ => Self::Conflict,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ExpressionEnvironmentV1 {
    i64_bindings: BTreeMap<String, I64ExpressionFactV1>,
    normal_bindings: NormalBindingsV1,
    core_receiver_bindings: BTreeMap<String, SourceCoreReceiverFactV1>,
}

impl ExpressionEnvironmentV1 {
    pub(super) fn merge(left: &Self, right: &Self) -> Self {
        let i64_bindings = left
            .i64_bindings
            .iter()
            .filter_map(|(name, left_fact)| {
                right.i64_bindings.get(name).map(|right_fact| {
                    (
                        name.clone(),
                        I64ExpressionFactV1::merge_paths(left_fact, right_fact),
                    )
                })
            })
            .collect();
        let core_receiver_bindings = left
            .core_receiver_bindings
            .iter()
            .filter_map(|(name, left_fact)| {
                right
                    .core_receiver_bindings
                    .get(name)
                    .filter(|right_fact| *right_fact == left_fact)
                    .map(|_| (name.clone(), *left_fact))
            })
            .collect();
        let normal_bindings =
            merge_normal_bindings(left.normal_bindings.clone(), &right.normal_bindings);
        Self {
            i64_bindings,
            normal_bindings,
            core_receiver_bindings,
        }
    }

    pub(super) fn normal_integer_comparisons_v1(&self) -> Vec<NormalIntegerComparisonV1> {
        self.normal_bindings
            .values()
            .filter_map(|value| {
                let site = value.comparison.as_ref()?;
                let formal = value.original_formal?;
                (value.kind == NormalValue::I64).then(|| NormalIntegerComparisonV1 {
                    formal,
                    site: site.clone(),
                })
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    pub(super) fn binding_count(&self) -> usize {
        self.i64_bindings
            .len()
            .saturating_add(self.core_receiver_bindings.len())
    }
}

#[derive(Debug, Clone)]
pub(super) struct CallRowDraftStateV1<'targets> {
    rows: CallableResultCallRowsV1<'targets>,
    conflicts: BTreeSet<(CanonicalSameModuleCallableKeyV1, SourceExprSiteV1)>,
}

pub(super) struct ExpressionProofContextV1<'targets, 'catalog, 'rows> {
    current_key: &'catalog CanonicalSameModuleCallableKeyV1,
    environment: ExpressionEnvironmentV1,
    pub(super) call_proof: CallProofContextV1<'targets, 'catalog, 'rows>,
    call_rows: CallableResultCallRowsV1<'targets>,
    call_row_conflicts: BTreeSet<(CanonicalSameModuleCallableKeyV1, SourceExprSiteV1)>,
}

impl<'targets, 'catalog, 'rows> ExpressionProofContextV1<'targets, 'catalog, 'rows> {
    fn child_path(parent: &ASTNode, path: &SourcePathV1, role: ExprChildRoleV1) -> SourcePathV1 {
        path.child(
            role.segment_for(parent)
                .expect("[freeze:contract][source_path/callable_result_expr_role]"),
        )
    }

    pub(super) fn new(
        current_key: &'catalog CanonicalSameModuleCallableKeyV1,
        declaration: &VerifiedSameModuleCallableDeclarationV1,
        targets: &'targets VerifiedSourceStaticCallTargetCatalogV1<'catalog>,
        result_rows: &'rows BTreeMap<
            CanonicalSameModuleCallableKeyV1,
            VerifiedCallableResultDispositionV1,
        >,
        source_value_classes: &'rows BTreeMap<
            CanonicalSameModuleCallableKeyV1,
            super::CallableSourceValueClassV1,
        >,
    ) -> Result<Self, CallableResultCatalogErrorV1> {
        let mut i64_bindings = BTreeMap::new();
        let mut normal_bindings = BTreeMap::new();
        for (ordinal, name) in declaration.params().iter().enumerate() {
            use crate::mir::exact_trivial_scalar_abi::ExactTrivialScalarAbiV1 as Abi;
            let normal = match declaration
                .param_decls()
                .get(ordinal)
                .and_then(|param| param.declared_type_name.as_deref())
            {
                None => NormalValue::Borrowed,
                Some(annotation) => match Abi::classify(annotation) {
                    Some(Abi::I64) => NormalValue::I64,
                    Some(Abi::Bool) => NormalValue::Bool,
                    _ => NormalValue::Unknown,
                },
            };
            let ordinal = u32::try_from(ordinal).map_err(|_| {
                CallableResultCatalogErrorV1::CallArityOverflow {
                    caller: current_key.clone(),
                    arity: declaration.params().len(),
                }
            })?;
            normal_bindings.insert(
                name.clone(),
                ReachingNormalValueV1 {
                    kind: normal,
                    original_formal: (normal == NormalValue::Borrowed).then_some(ordinal),
                    comparison: None,
                },
            );
            i64_bindings.insert(name.clone(), I64ExpressionFactV1::Exact([ordinal].into()));
        }
        Ok(Self {
            current_key,
            environment: ExpressionEnvironmentV1 {
                i64_bindings,
                normal_bindings,
                core_receiver_bindings: BTreeMap::new(),
            },
            call_proof: CallProofContextV1::new(
                current_key,
                targets,
                result_rows,
                source_value_classes,
            ),
            call_rows: BTreeMap::new(),
            call_row_conflicts: BTreeSet::new(),
        })
    }

    pub(super) const fn environment(&self) -> &ExpressionEnvironmentV1 {
        &self.environment
    }

    pub(super) fn replace_environment(&mut self, environment: ExpressionEnvironmentV1) {
        self.environment = environment;
    }

    pub(super) fn binding(&self, name: &str) -> Option<&I64ExpressionFactV1> {
        self.environment.i64_bindings.get(name)
    }

    pub(super) fn publish_binding(&mut self, name: &str, fact: ExpressionProofV1) {
        self.environment
            .i64_bindings
            .insert(name.to_owned(), fact.admission);
        self.environment
            .normal_bindings
            .insert(name.to_owned(), fact.reaching);
    }

    pub(super) fn condition_environments(
        &self,
        proof: ExpressionProofV1,
    ) -> (ExpressionEnvironmentV1, ExpressionEnvironmentV1) {
        let mut on_true = self.environment.clone();
        let mut on_false = on_true.clone();
        if let Some(condition) = proof.condition {
            on_true.normal_bindings = condition.on_true;
            on_false.normal_bindings = condition.on_false;
        }
        (on_true, on_false)
    }

    fn retain_integer_operand(
        &mut self,
        operator: ResolvedBinaryOperatorV1,
        site: &SourcePathV1,
        left: &ExpressionProofV1,
        right: &ExpressionProofV1,
    ) {
        let (proof, tagged_on_left) = match (left.normal_kind(), right.normal_kind()) {
            (NormalValue::Borrowed, NormalValue::I64) => (left, true),
            (NormalValue::I64, NormalValue::Borrowed) => (right, false),
            _ => return,
        };
        let Some(origin) = proof.reaching.original_formal else {
            return;
        };
        let order = checked_borrowed_integer_order_v1(operator, tagged_on_left);
        let checked = if operator == ResolvedBinaryOperatorV1::Subtract && tagged_on_left {
            issue_dynamic_operator_execution_envelope_v1(DynamicOperatorDomainV1::new(
                DynamicOperatorFamilyV1::Sub,
                DynamicOperatorValueClassV1::Dynamic,
                DynamicOperatorValueClassV1::I64,
            ))
            .is_ok()
        } else {
            order.is_some()
        };
        if !checked {
            return;
        }
        for value in self.environment.normal_bindings.values_mut() {
            if value.kind == NormalValue::Borrowed && value.original_formal == Some(origin) {
                value.kind = NormalValue::I64;
                value.comparison = order.map(|_| site.expr());
            }
        }
    }

    pub(super) fn publish_core_receiver_binding(
        &mut self,
        name: &str,
        fact: Option<SourceCoreReceiverFactV1>,
    ) {
        if let Some(fact) = fact {
            self.environment
                .core_receiver_bindings
                .insert(name.to_owned(), fact);
        } else {
            self.environment.core_receiver_bindings.remove(name);
        }
    }

    pub(super) fn contains_binding(&self, name: &str) -> bool {
        self.environment.i64_bindings.contains_key(name)
    }

    pub(super) fn core_receiver_fact(
        &self,
        expression: &ASTNode,
    ) -> Option<SourceCoreReceiverFactV1> {
        if let Ok(proof) = VerifiedSourceCoreReceiverV1::verify(expression) {
            return Some(proof.fact());
        }
        let ASTNode::Variable { name, .. } = expression else {
            return None;
        };
        if matches!(self.binding(name), Some(I64ExpressionFactV1::ExactString)) {
            return Some(SourceCoreReceiverFactV1::ExactStringOnSuccess);
        }
        self.environment.core_receiver_bindings.get(name).copied()
    }

    pub(super) fn call_row_state(&self) -> CallRowDraftStateV1<'targets> {
        CallRowDraftStateV1 {
            rows: self.call_rows.clone(),
            conflicts: self.call_row_conflicts.clone(),
        }
    }

    pub(super) fn restore_call_row_state(&mut self, state: CallRowDraftStateV1<'targets>) {
        self.call_rows = state.rows;
        self.call_row_conflicts = state.conflicts;
    }

    pub(super) fn into_call_rows(self) -> CallableResultCallRowsV1<'targets> {
        self.call_rows
    }

    pub(super) fn prove_expression(
        &mut self,
        expression: &ASTNode,
        path: &SourcePathV1,
    ) -> Result<ExpressionProofV1, CallableResultCatalogErrorV1> {
        let proof: ExpressionProofV1 = match expression {
            ASTNode::Literal { value, .. } => {
                let normal = match value {
                    LiteralValue::Integer(_) => NormalValue::I64,
                    LiteralValue::TypedInteger {
                        declared_type_name, ..
                    } if crate::mir::exact_trivial_scalar_abi::ExactTrivialScalarAbiV1::classify(
                        declared_type_name,
                    )
                        == Some(
                            crate::mir::exact_trivial_scalar_abi::ExactTrivialScalarAbiV1::I64,
                        ) =>
                    {
                        NormalValue::I64
                    }
                    LiteralValue::Bool(_) => NormalValue::Bool,
                    LiteralValue::Null => NormalValue::Null,
                    _ => NormalValue::Unknown,
                };
                ExpressionProofV1::from(match value {
                LiteralValue::Integer(_) => I64ExpressionFactV1::exact_empty(),
                LiteralValue::TypedInteger {
                    declared_type_name, ..
                } if crate::mir::exact_trivial_scalar_abi::ExactTrivialScalarAbiV1::classify(
                    declared_type_name,
                )
                .is_some() =>
                {
                    I64ExpressionFactV1::exact_empty()
                }
                LiteralValue::Bool(_) => I64ExpressionFactV1::ExactBool(BTreeSet::new()),
                LiteralValue::String(_) => I64ExpressionFactV1::ExactString,
                LiteralValue::Null => I64ExpressionFactV1::KnownNonI64.with_source_value_class(super::CallableSourceValueClassV1::Null),
                LiteralValue::TypedInteger { .. }
                | LiteralValue::Float(_)
                | LiteralValue::Void => I64ExpressionFactV1::KnownNonI64,
                }).with_normal(normal)
            }
            ASTNode::Variable { name, .. } => {
                let mut value = ExpressionProofV1::from(self.binding(name).cloned().unwrap_or(
                    I64ExpressionFactV1::Unknown(CallableResultUnavailableReasonV1::UnboundLocal),
                ));
                value.reaching = self
                    .environment
                    .normal_bindings
                    .get(name)
                    .cloned()
                    .unwrap_or_default();
                value
            }
            ASTNode::UnaryOp {
                operator: UnaryOperator::Minus,
                operand,
                ..
            } => {
                let fact = self.prove_expression(
                    operand,
                    &Self::child_path(expression, path, ExprChildRoleV1::UnaryOperand),
                )?;
                let admission = fact.admission.admission_fact().clone();
                ExpressionProofV1::from(match admission {
                    I64ExpressionFactV1::Exact(_) | I64ExpressionFactV1::PendingDependency => {
                        admission
                    }
                    _ => I64ExpressionFactV1::Unknown(
                        CallableResultUnavailableReasonV1::UnknownExpression,
                    ),
                })
                .with_normal(if fact.normal_kind() == NormalValue::I64 {
                    NormalValue::I64
                } else {
                    NormalValue::Unknown
                })
            }
            ASTNode::UnaryOp {
                operator: UnaryOperator::Not,
                operand,
                ..
            } => {
                let fact = self.prove_expression(
                    operand,
                    &Self::child_path(expression, path, ExprChildRoleV1::UnaryOperand),
                )?;
                let mut result = ExpressionProofV1::from(bool_result(&[fact.admission]))
                    .with_normal(NormalValue::Bool);
                result.condition = fact.condition.map(|inner| ConditionProofV1 {
                    on_true: inner.on_false,
                    on_false: inner.on_true,
                });
                result
            }
            ASTNode::UnaryOp { .. } => I64ExpressionFactV1::KnownNonI64.into(),
            ASTNode::BinaryOp {
                operator,
                left,
                right,
                ..
            } => {
                let left_value = self.prove_expression(
                    left,
                    &Self::child_path(expression, path, ExprChildRoleV1::BinaryLeft),
                )?;
                if matches!(operator, BinaryOperator::And | BinaryOperator::Or) {
                    return self.prove_short_circuit(
                        expression,
                        path,
                        operator == &BinaryOperator::And,
                        left_value,
                        right,
                    );
                }
                let right_value = self.prove_expression(
                    right,
                    &Self::child_path(expression, path, ExprChildRoleV1::BinaryRight),
                )?;
                let resolved_operator = ResolvedBinaryOperatorV1::from(operator);
                self.retain_integer_operand(resolved_operator, path, &left_value, &right_value);
                let (left_kind, right_kind) = (left_value.normal_kind(), right_value.normal_kind());
                let (left_fact, right_fact) = (left_value.admission, right_value.admission);
                // Both subtrees have been visited. A known normal String result
                // never removes RHS evaluation or its final source call row.
                if matches!(left_fact, I64ExpressionFactV1::ExactString)
                    && resolved_operator.text_left_returns_text()
                {
                    return Ok(I64ExpressionFactV1::ExactString.into());
                }
                if matches!(
                    operator,
                    BinaryOperator::Add
                        | BinaryOperator::Subtract
                        | BinaryOperator::Multiply
                        | BinaryOperator::Divide
                        | BinaryOperator::Modulo
                ) {
                    ExpressionProofV1::from(combine_arithmetic(left_fact, right_fact)).with_normal(
                        if left_kind == NormalValue::I64 && right_kind == NormalValue::I64 {
                            NormalValue::I64
                        } else {
                            NormalValue::Unknown
                        },
                    )
                } else if matches!(
                    operator,
                    BinaryOperator::Equal
                        | BinaryOperator::NotEqual
                        | BinaryOperator::Less
                        | BinaryOperator::Greater
                        | BinaryOperator::LessEqual
                        | BinaryOperator::GreaterEqual
                ) {
                    ExpressionProofV1::from(bool_result(&[left_fact, right_fact]))
                        .with_normal(NormalValue::Bool)
                } else {
                    I64ExpressionFactV1::KnownNonI64.into()
                }
            }
            ASTNode::FunctionCall { arguments, .. } => {
                let _ = self.prove_arguments(expression, arguments, path)?;
                I64ExpressionFactV1::Unknown(
                    CallableResultUnavailableReasonV1::StaticCallTargetAuthorityUnavailable,
                )
                .into()
            }
            ASTNode::MethodCall {
                object,
                method,
                arguments,
                ..
            } => {
                // Receiver evaluation belongs to the same original expression
                // walk, before arguments. Preserve its nested call sites and
                // already-proven result rather than reclassifying only spelling.
                let receiver_result = self.prove_expression(
                    object,
                    &Self::child_path(expression, path, ExprChildRoleV1::Receiver),
                )?;
                let receiver_fact =
                    if matches!(receiver_result.admission, I64ExpressionFactV1::ExactString) {
                        Some(SourceCoreReceiverFactV1::ExactStringOnSuccess)
                    } else {
                        self.core_receiver_fact(object)
                    };
                let receiver_pending = matches!(
                    receiver_result.admission.admission_fact(),
                    I64ExpressionFactV1::PendingDependency
                );
                let arguments = self.prove_arguments(expression, arguments, path)?;
                let outcome = self.call_proof.prove_method_call(
                    path.expr(),
                    method,
                    &arguments,
                    receiver_fact,
                    receiver_pending,
                )?;
                let mut normal = NormalValue::Unknown;
                if let Some(row) = outcome.row {
                    // The verified Core contract fixes its Normal result independently
                    // of the legacy argument requirements. Static rows are prospective.
                    if matches!(row.evidence(), VerifiedCallableResultEvidenceV1::CoreStringMethod { contract, .. }
                        if contract.result_kind == crate::mir::core_method_result_kind::CoreMethodResultKindV1::I64Value)
                    {
                        normal = NormalValue::I64;
                    }
                    if !self.record_call_row(path.expr(), row) {
                        return Err(CallableResultCatalogErrorV1::DuplicateCallResultSite {
                            caller: self.current_key.clone(),
                            site: path.expr(),
                        });
                    }
                }
                ExpressionProofV1::from(outcome.fact).with_normal(normal)
            }
            ASTNode::BlockExpr {
                prelude_stmts,
                tail_expr,
                ..
            } if prelude_stmts.is_empty() => self.prove_expression(
                tail_expr,
                &Self::child_path(expression, path, ExprChildRoleV1::BlockExprTail),
            )?,
            ASTNode::New {
                class, arguments, ..
            } => {
                let mut requirements = BTreeSet::new();
                for fact in self.prove_arguments(expression, arguments, path)? {
                    if let I64ExpressionFactV1::Exact(current)
                    | I64ExpressionFactV1::ExactBool(current) = &fact
                    {
                        requirements = union_requirements(&requirements, current);
                    }
                }
                I64ExpressionFactV1::ExactNominalBox(class.clone(), requirements).into()
            }
            ASTNode::MapLiteral { .. } => I64ExpressionFactV1::KnownNonI64
                .with_source_value_class(super::CallableSourceValueClassV1::Map)
                .into(),
            ASTNode::ArrayLiteral { .. }
            | ASTNode::RecordLiteral { .. }
            | ASTNode::RecordUpdate { .. } => I64ExpressionFactV1::KnownNonI64.into(),
            _ => I64ExpressionFactV1::Unknown(
                CallableResultUnavailableReasonV1::UnsupportedExpressionKind,
            )
            .into(),
        };
        Ok(proof)
    }

    fn prove_short_circuit(
        &mut self,
        expression: &ASTNode,
        path: &SourcePathV1,
        is_and: bool,
        left: ExpressionProofV1,
        right: &ASTNode,
    ) -> Result<ExpressionProofV1, CallableResultCatalogErrorV1> {
        let left_condition = left
            .condition
            .unwrap_or_else(|| ConditionProofV1::from_bindings(&self.environment.normal_bindings));
        let bypass = if is_and {
            self.environment.normal_bindings = left_condition.on_true;
            left_condition.on_false
        } else {
            self.environment.normal_bindings = left_condition.on_false;
            left_condition.on_true
        };
        // Also visit the possible RHS so its original call rows are recorded.
        let right = self.prove_expression(
            right,
            &Self::child_path(expression, path, ExprChildRoleV1::BinaryRight),
        )?;
        let mut condition = right
            .condition
            .unwrap_or_else(|| ConditionProofV1::from_bindings(&self.environment.normal_bindings));
        if is_and {
            condition.on_false = merge_normal_bindings(bypass, &condition.on_false);
        } else {
            condition.on_true = merge_normal_bindings(bypass, &condition.on_true);
        }
        self.environment.normal_bindings =
            merge_normal_bindings(condition.on_true.clone(), &condition.on_false);
        let mut proof = ExpressionProofV1::from(bool_result(&[left.admission, right.admission]))
            .with_normal(NormalValue::Bool);
        proof.condition = Some(condition);
        Ok(proof)
    }

    fn prove_arguments(
        &mut self,
        parent: &ASTNode,
        arguments: &[ASTNode],
        path: &SourcePathV1,
    ) -> Result<Vec<I64ExpressionFactV1>, CallableResultCatalogErrorV1> {
        arguments
            .iter()
            .enumerate()
            .map(|(index, argument)| {
                self.prove_expression(
                    argument,
                    &Self::child_path(parent, path, ExprChildRoleV1::CallArgument(index as u32)),
                )
                .map(|proof| proof.admission)
            })
            .collect()
    }

    fn record_call_row(
        &mut self,
        site: SourceExprSiteV1,
        row: VerifiedCallableResultCallSiteV1<'targets>,
    ) -> bool {
        let key = (self.current_key.clone(), site);
        if self.call_row_conflicts.contains(&key) {
            return false;
        }
        match self.call_rows.get(&key) {
            None => {
                self.call_rows.insert(key, row);
                true
            }
            Some(existing) if existing.semantically_matches(&row) => true,
            Some(_) => {
                self.call_rows.remove(&key);
                self.call_row_conflicts.insert(key);
                false
            }
        }
    }
}

/// R4/R13: a comparison or logic result is Bool. It keeps the exact-i64 operand
/// requirements when every operand is a scalar proof; an operand that is not
/// (a String, an unknown) means the operands are not compared as exact i64, so
/// no requirement is kept. A pending operand keeps the result pending.
fn bool_result(operands: &[I64ExpressionFactV1]) -> I64ExpressionFactV1 {
    if operands.iter().any(|fact| {
        matches!(
            fact.admission_fact(),
            I64ExpressionFactV1::PendingDependency
        )
    }) {
        return I64ExpressionFactV1::PendingDependency;
    }
    let requirements = operands
        .iter()
        .map(super::call_substitution::scalar_requirements)
        .collect::<Option<Vec<_>>>()
        .map(|all| {
            all.into_iter()
                .fold(BTreeSet::new(), |acc, next| union_requirements(&acc, next))
        });
    I64ExpressionFactV1::ExactBool(requirements.unwrap_or_default())
}

fn combine_arithmetic(
    left: I64ExpressionFactV1,
    right: I64ExpressionFactV1,
) -> I64ExpressionFactV1 {
    match (
        left.admission_fact().clone(),
        right.admission_fact().clone(),
    ) {
        (I64ExpressionFactV1::PendingDependency, _)
        | (_, I64ExpressionFactV1::PendingDependency) => I64ExpressionFactV1::PendingDependency,
        (I64ExpressionFactV1::Exact(left), I64ExpressionFactV1::Exact(right)) => {
            I64ExpressionFactV1::Exact(union_requirements(&left, &right))
        }
        _ => I64ExpressionFactV1::Unknown(CallableResultUnavailableReasonV1::UnknownExpression),
    }
}
