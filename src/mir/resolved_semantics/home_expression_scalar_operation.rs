//! The retained original scalar operation law, shared across expression purposes.
use super::*;
use crate::mir::resolved_semantics::{OwnedExprSiteV1, ResolvedAssignmentFormV1, ResolvedAssignmentSourceV1, ScalarOperationSiteV1};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExpressionScalarOperationLoanV1 {
    pub(super) plan: Rc<ExpressionSourcePlanV1>,
    /// The original binary node, or the enclosing assignment operation.
    pub(super) node: Option<usize>,
    pub(super) positive_divisor: Option<i64>,
    pub(super) divisor_read: Option<super::super::CurrentScalarReadV1>,
}
impl ExpressionScalarOperationLoanV1 {
    /// Retain the existing scalar integer law for one exact operation node in
    /// a complete expression, wherever that expression sits.
    pub(super) fn issue_node_v1(
        source: Rc<ExpressionSourcePlanV1>,
        node_index: usize,
        binary: &ResolvedBinaryExpressionSourceV1,
        positive_divisor: Option<i64>,
        divisor_read: Option<super::super::CurrentScalarReadV1>,
    ) -> Option<Rc<Self>> {
        if source.has_opaque_obligations() {
            return None;
        }
        let node = source.nodes().get(node_index)?;
        // Only an operator that owes a scalar source (Sub, Div, Mod) is issued.
        if node.binary()? != binary
            || !Self::operator_owes_scalar_source_v1(binary.operator())
        {
            return None;
        }
        let (_, needs_divisor) = Self::original_integer_operator_law_v1(binary.operator())?;
        if needs_divisor {
            let proven = Self::proven_positive_divisor_v1(&source, binary.rhs(), divisor_read.as_ref());
            if proven.is_none() || proven != positive_divisor {
                return None;
            }
        } else if positive_divisor.is_some() || divisor_read.is_some() {
            return None;
        }

        let loan = Rc::new(Self {
            plan: Rc::clone(&source),
            node: Some(node_index),
            positive_divisor,
            divisor_read,
        });
        Some(loan)
    }
    pub(super) fn issue_assignment_v1(
        evaluation: &CheckedExpressionEvaluationV1, assignment: &ResolvedAssignmentSourceV1,
    ) -> Result<Option<Rc<Self>>, &'static str> {
        let ResolvedAssignmentFormV1::Compound(operator) = assignment.form() else { return Ok(None) };
        let Some((_, needs_divisor)) = Self::original_integer_operator_law_v1(operator)
            .filter(|_| Self::operator_owes_scalar_source_v1(operator)) else { return Ok(None) };
        let source = evaluation.source();
        let divisor_read = match evaluation.references().get(&0) {
            Some(CheckedExpressionReferenceV1::Scalar(read)) => read.original_read()
                .filter(|read| read.exact_integer_value_v1().is_some()).cloned(),
            _ => None,
        };
        let positive_divisor = if needs_divisor {
            Some(Self::proven_positive_divisor_v1(source, assignment.rhs_site(), divisor_read.as_ref())
                .ok_or("scalar-original/divisor-unproven")?)
        } else {
            None
        };
        Ok(Some(Rc::new(Self {
            plan: Rc::clone(source), node: None, positive_divisor,
            divisor_read: positive_divisor.and(divisor_read),
        })))
    }

    pub(crate) fn site_v1(&self) -> ScalarOperationSiteV1 {
        match self.node {
            Some(node) => ScalarOperationSiteV1::Binary(OwnedExprSiteV1::new(
                self.owner(), self.plan.nodes()[node].site().clone(),
            )),
            None => ScalarOperationSiteV1::Assignment(self.owner(), self.statement().clone()),
        }
    }

    /// The divisor of a Div or Mod node when the source proves it positive:
    /// an Integer literal, or the exact Integer value of the current read.
    /// Selection, qualification and issue all ask this one question.
    pub(crate) fn proven_positive_divisor_v1(
        source: &ExpressionSourcePlanV1,
        rhs: &SourceExprSiteV1,
        divisor_read: Option<&super::super::CurrentScalarReadV1>,
    ) -> Option<i64> {
        let read = divisor_read.map(|read| (read, source.owner()));
        Self::positive_divisor_v1(rhs, read, |site| {
            source.nodes().iter().find_map(|node| {
                (node.site() == site)
                    .then(|| match node.source() {
                        ExpressionNodeSourceV1::Literal(ResolvedLiteralSourceV1::Integer(value)) => Some(*value),
                        _ => None,
                    })
                    .flatten()
            })
        })
    }
    /// The same proof, looked up by the site of a Div or Mod in the function's
    /// own resolved source, for a lane that retains no expression plan.
    pub(crate) fn proven_positive_divisor_at_v1(
        function: &crate::mir::resolved_semantics::VerifiedResolvedOwnerCoreV1,
        site: &crate::mir::resolved_semantics::SourceExprSiteV1,
    ) -> Option<i64> {
        let source = function.expression_source();
        let binary = source.binary(site)?;
        if !Self::original_integer_operator_law_v1(binary.operator()).is_some_and(|(_, needs)| needs) {
            return None;
        }
        Self::positive_divisor_v1(binary.rhs(), None, |site| match source.literal(site) {
            Some(ResolvedLiteralSourceV1::Integer(value)) => Some(*value),
            _ => None,
        })
    }
    /// The one positive-divisor decision: the exact Integer value of the
    /// current read of the divisor, else the divisor's Integer literal.
    fn positive_divisor_v1(
        rhs: &SourceExprSiteV1,
        read: Option<(&super::super::CurrentScalarReadV1, FunctionOwnerIdV1)>,
        literal: impl Fn(&crate::mir::resolved_semantics::SourceExprSiteV1) -> Option<i64>,
    ) -> Option<i64> {
        let value = match read {
            Some((read, owner)) if read.read() == rhs && read.binding().owner() == owner => {
                read.exact_integer_value_v1()
            }
            Some(_) => None,
            None => literal(rhs),
        };
        value.filter(|value| *value > 0)
    }
    /// Source operator law only; operand membership and execution stay with the qualifier.
    pub(crate) fn original_integer_operator_law_v1(
        operator: ResolvedBinaryOperatorV1,
    ) -> Option<(crate::mir::BinaryOp, bool)> {
        use crate::mir::BinaryOp;
        match operator {
            ResolvedBinaryOperatorV1::Add => Some((BinaryOp::Add, false)),
            ResolvedBinaryOperatorV1::Subtract => Some((BinaryOp::Sub, false)),
            ResolvedBinaryOperatorV1::Divide => Some((BinaryOp::Div, true)),
            ResolvedBinaryOperatorV1::Modulo => Some((BinaryOp::Mod, true)),
            _ => None,
        }
    }
    /// A Sub, or an operation whose law needs a divisor (Div, Mod), is
    /// written only with a scalar source loan; Add keeps its own lanes.
    pub(crate) fn operator_owes_scalar_source_v1(operator: ResolvedBinaryOperatorV1) -> bool {
        matches!(
            Self::original_integer_operator_law_v1(operator),
            Some((crate::mir::BinaryOp::Sub, _) | (_, true))
        )
    }
    /// The same law, with this retained source's positive-divisor proof.
    pub(crate) fn integer_operator_v1(&self) -> Option<crate::mir::BinaryOp> {
        let resolved = match self.node {
            Some(_) => self.binary().operator(),
            None => match self.plan.root() {
                ExpressionPlanRootV1::Assignment { assignment } => match assignment.form() {
                    ResolvedAssignmentFormV1::Compound(operator) => operator,
                    _ => return None,
                },
                _ => return None,
            },
        };
        let (operator, needs_divisor) = Self::original_integer_operator_law_v1(resolved)?;
        (if needs_divisor {
            self.positive_divisor.is_some_and(|n| n > 0)
        } else {
            self.positive_divisor.is_none()
        })
        .then_some(operator)
    }


    pub(crate) fn plan(&self) -> &Rc<ExpressionSourcePlanV1> {
        &self.plan
    }
    pub(crate) fn owner(&self) -> FunctionOwnerIdV1 {
        self.plan.owner()
    }
    pub(crate) fn statement(&self) -> &SourceStmtSiteV1 {
        self.plan.root().statement()
    }
    pub(crate) fn initializer(&self) -> Option<&ResolvedInitializerRelationV1> {
        self.plan.root().initializer()
    }
    pub(crate) fn binary(&self) -> &ResolvedBinaryExpressionSourceV1 {
        self.plan.nodes()[self.node.expect("original expression node")]
            .binary()
            .expect("qualified original binary node")
    }
    pub(crate) fn positive_divisor(&self) -> Option<i64> {
        self.positive_divisor
    }
}

impl CheckedExpressionOperationLoanV1 {
    /// Lend the SAME scalar law to ordinary append/SSA/final correspondence.
    pub(crate) fn scalar_source_v1(&self) -> Option<&Rc<ExpressionScalarOperationLoanV1>> {
        let CheckedExpressionOperationProofV1::Scalar(source) = &self.proof else {
            return None;
        };
        (Rc::ptr_eq(source.plan(), &self.plan)
            && source.node == Some(self.node))
        .then_some(source)
    }
}
