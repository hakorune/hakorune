//! The retained original scalar operation law, shared across expression purposes.
use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExpressionScalarOperationLoanV1 {
    pub(super) plan: Rc<ExpressionSourcePlanV1>,
    pub(super) node: usize,
    pub(super) positive_divisor: Option<i64>,
    pub(super) divisor_read: Option<super::super::CurrentScalarReadV1>,
}
impl ExpressionScalarOperationLoanV1 {
    /// The existing exact Local/root law; value-class qualification stays with
    /// its caller. This issues no physical append or derived reuse permission.
    pub(super) fn issue_root(
        source: Rc<ExpressionSourcePlanV1>,
        binary: &ResolvedBinaryExpressionSourceV1,
        positive_divisor: Option<i64>,
        divisor_read: Option<super::super::CurrentScalarReadV1>,
    ) -> Option<Rc<Self>> {
        Self::issue_node_v1(source, 0, binary, positive_divisor, divisor_read)
    }

    /// Retain the existing scalar integer law for one exact operation node in
    /// a complete expression. The expression root remains anchored to its
    /// original purpose; nested nodes never create a new source root.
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
        let root = source.nodes().first()?;
        let node = source.nodes().get(node_index)?;
        let original_value = match source.root() {
            crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::CallArgument {
                statement, call, ordinal,
            } if call.owner() == source.owner()
                && call.arguments().get(*ordinal as usize).is_some_and(|argument|
                    argument.ordinal() == *ordinal && argument.site() == root.site())
                && call.site().node().segments().starts_with(statement.node().segments()) => root.site(),
            crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::LocalInitializer { initializer, .. } => initializer.initializer_site()?,
            crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::Assignment { assignment }
                if assignment.form() == crate::mir::resolved_semantics::ResolvedAssignmentFormV1::Plain => assignment.value_site(),
            crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::Statement {
                role: crate::mir::resolved_value_profile::expression_root::StatementExpressionRoleV1::ReturnValue, value, ..
            } => value,
            crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::IfCondition { condition, .. }
            | crate::mir::resolved_value_profile::expression_plan::ExpressionPlanRootV1::LoopCondition { condition, .. }
                => condition,
            _ => return None,
        };
        if node.binary()? != binary || original_value != root.site() {
            return None;
        }
        let (_, needs_divisor) = Self::original_integer_operator_law_v1(binary.operator())?;
        if needs_divisor {
            let proven = Self::proven_positive_divisor_v1(&source, binary, divisor_read.as_ref());
            if proven.is_none() || proven != positive_divisor {
                return None;
            }
        } else if positive_divisor.is_some() || divisor_read.is_some() {
            return None;
        }

        let loan = Rc::new(Self {
            plan: Rc::clone(&source),
            node: node_index,
            positive_divisor,
            divisor_read,
        });
        Some(loan)
    }
    /// The divisor of a Div or Mod node when the source proves it positive:
    /// an Integer literal, or the exact Integer value of the current read.
    /// Selection, qualification and issue all ask this one question.
    pub(crate) fn proven_positive_divisor_v1(
        source: &ExpressionSourcePlanV1,
        binary: &crate::mir::resolved_semantics::ResolvedBinaryExpressionSourceV1,
        divisor_read: Option<&super::super::CurrentScalarReadV1>,
    ) -> Option<i64> {
        let read = divisor_read.map(|read| (read, source.owner()));
        Self::positive_divisor_v1(binary, read, |site| {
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
        function: &crate::mir::resolved_semantics::VerifiedResolvedFunctionV1,
        site: &crate::mir::resolved_semantics::SourceExprSiteV1,
    ) -> Option<i64> {
        let source = function.expression_source();
        let binary = source.binary(site)?;
        if !Self::original_integer_operator_law_v1(binary.operator()).is_some_and(|(_, needs)| needs) {
            return None;
        }
        Self::positive_divisor_v1(binary, None, |site| match source.literal(site) {
            Some(ResolvedLiteralSourceV1::Integer(value)) => Some(*value),
            _ => None,
        })
    }
    /// The one positive-divisor decision: the exact Integer value of the
    /// current read of the divisor, else the divisor's Integer literal.
    fn positive_divisor_v1(
        binary: &crate::mir::resolved_semantics::ResolvedBinaryExpressionSourceV1,
        read: Option<(&super::super::CurrentScalarReadV1, FunctionOwnerIdV1)>,
        literal: impl Fn(&crate::mir::resolved_semantics::SourceExprSiteV1) -> Option<i64>,
    ) -> Option<i64> {
        let value = match read {
            Some((read, owner)) if read.read() == binary.rhs() && read.binding().owner() == owner => {
                read.exact_integer_value_v1()
            }
            Some(_) => None,
            None => literal(binary.rhs()),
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
        let (operator, needs_divisor) =
            Self::original_integer_operator_law_v1(self.binary().operator())?;
        (if needs_divisor {
            self.positive_divisor.is_some_and(|n| n > 0)
        } else {
            self.positive_divisor.is_none()
        })
        .then_some(operator)
    }

    /// New optional originals are pinned by completed semantic consumers;
    /// legacy scalar originals retain their existing mandatory correspondence.
    pub(crate) fn original_needs_consumer_receipt_v1(&self) -> bool {
        self.integer_operator_v1() == Some(crate::mir::BinaryOp::Add)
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
        self.plan.nodes()[self.node]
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
            && self
                .plan
                .nodes()
                .get(self.node)
                .and_then(|node| node.binary())
                == Some(source.binary()))
        .then_some(source)
    }
}
