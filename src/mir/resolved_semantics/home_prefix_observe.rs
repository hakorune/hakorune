//! Read-only observation of stored locals: what a source site is allowed to read or move.
use super::super::{ComparisonExecutionPlanV1, LiveHomeV1, LocalCallObservationV1, LocalCallResultClassV1};
use super::*;
use crate::mir::resolved_value_profile::expression_plan::{
    ExpressionNodeSourceV1 as Node, ExpressionSourcePlanV1,
};

/// Resolve's ground for one equality with the literal `null`: the other
/// operand is never null, being an I64 or Bool literal or a Local whose
/// definition at this read is an I64 or Bool scalar. A borrowed Dynamic, a
/// nullable value or an untyped formal is never such an operand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NullComparisonEvidenceV1 {
    operator: crate::mir::CompareOp,
    null_on_left: bool,
    other: NonNullScalarOperandV1,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NonNullScalarOperandV1 {
    Literal(SourceScalarKind),
    CurrentRead(CurrentScalarReadV1),
}

impl NullComparisonEvidenceV1 {
    pub(crate) fn operator(&self) -> crate::mir::CompareOp {
        self.operator
    }
    pub(crate) fn null_on_left(&self) -> bool {
        self.null_on_left
    }
    pub(crate) fn other(&self) -> &NonNullScalarOperandV1 {
        &self.other
    }
    /// The equality rule for null and a non-null value: Eq is false, Ne is true.
    pub(crate) fn result(&self) -> bool {
        self.operator == crate::mir::CompareOp::Ne
    }
}

impl NonNullScalarOperandV1 {
    pub(crate) fn kind(&self) -> SourceScalarKind {
        match self {
            Self::Literal(kind) => *kind,
            Self::CurrentRead(read) => read.kind(),
        }
    }
}

/// The operands of a comparison with the literal `null`, by node index: the
/// side that holds null and the other operand. Neither or both null is none.
/// The plan observation and the evidence record read this one answer.
#[derive(Clone, Copy)]
struct NullOperandsV1 {
    left: usize,
    right: usize,
    null_on_left: bool,
}

impl NullOperandsV1 {
    fn of(source: &ExpressionSourcePlanV1) -> Option<Self> {
        use crate::mir::resolved_semantics::ResolvedLiteralSourceV1 as Literal;
        let binary = source.nodes().first()?.binary()?;
        let index = |site| source.nodes().iter().position(|node| node.site() == site);
        let (left, right) = (index(binary.lhs())?, index(binary.rhs())?);
        let null = |at: usize| matches!(source.nodes()[at].source(), Node::Literal(Literal::Null));
        let null_on_left = match (null(left), null(right)) {
            (true, false) => true,
            (false, true) => false,
            _ => return None,
        };
        Some(Self { left, right, null_on_left })
    }
    fn other(self) -> usize {
        if self.null_on_left { self.right } else { self.left }
    }
}

impl<'source> PrefixLocalFlow<'source> {
    /// Observe original operands for a raw Null comparison at this prefix.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn observe_raw_null_condition_v1(
        &self,
        source: &ExpressionSourcePlanV1,
        homes: &[LiveHomeV1],
        calls: &[LocalCallObservationV1],
        path_calls: &BTreeSet<OwnedExprSiteV1>,
    ) -> Option<ComparisonExecutionPlanV1> {
        use crate::mir::resolved_semantics::ResolvedLiteralSourceV1 as Literal;
        let binary = source.nodes().first()?.binary()?;
        let operands = NullOperandsV1::of(source)?;
        let (left, right) = (operands.left, operands.right);
        let node = (operands.other(), source.nodes()[operands.other()].source());
        match node.1 {
            Node::Literal(Literal::Integer(_) | Literal::Bool(_)) => {}
            Node::Reference(ResolvedLexicalRefV1::Local(binding))
                if self
                    .direct_local_read_v1(source.owner(), source.nodes()[node.0].site(), homes)
                    .is_some_and(|read| read.acquisition.is_none() || read.binding == *binding) => {}
            Node::Reference(ResolvedLexicalRefV1::Local(binding)) => {
                let nullable = self
                    .received_call_observation(*binding, calls, path_calls)
                    .is_some_and(|call| call.result() == LocalCallResultClassV1::Nullable);
                if !nullable
                    || homes
                        .iter()
                        .filter(|home| home.is_stable_binding(*binding))
                        .count()
                        != 1
                {
                    return None;
                }
            }
            _ => return None,
        }
        ComparisonExecutionPlanV1::observed_null_v1(
            binary.operator().compare_op()?,
            [left, right],
        )
    }

    /// Record the null-equality evidence of a whole condition at this
    /// prefix. A site walked again under a different ground keeps none.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn record_null_comparison_evidence_v1(
        &self,
        source: &ExpressionSourcePlanV1,
        calls: &[LocalCallObservationV1],
    ) {
        use crate::mir::resolved_semantics::ResolvedLiteralSourceV1 as Literal;
        let Some(evidence) = (|| {
            let binary = source.nodes().first()?.binary()?;
            let operator = binary.operator().compare_op()?;
            if !matches!(operator, crate::mir::CompareOp::Eq | crate::mir::CompareOp::Ne) {
                return None;
            }
            let operands = NullOperandsV1::of(source)?;
            let null_on_left = operands.null_on_left;
            let other = &source.nodes()[operands.other()];
            let other = match other.source() {
                Node::Literal(Literal::Integer(_)) => NonNullScalarOperandV1::Literal(SourceScalarKind::Integer),
                Node::Literal(Literal::Bool(_)) => NonNullScalarOperandV1::Literal(SourceScalarKind::Bool),
                Node::Reference(ResolvedLexicalRefV1::Local(_)) => {
                    NonNullScalarOperandV1::CurrentRead(self.current_scalar_read_v1(other.site(), calls)?)
                }
                _ => return None,
            };
            Some(NullComparisonEvidenceV1 { operator, null_on_left, other })
        })() else {
            return;
        };
        let site = source.nodes()[0].site().clone();
        let mut recorded = self.null_comparisons.borrow_mut();
        match recorded.get(&site) {
            None => {
                recorded.insert(site, Some(evidence));
            }
            Some(Some(previous)) if previous.operator == evidence.operator
                && previous.null_on_left == evidence.null_on_left
                && previous.other.kind() == evidence.other.kind() => {}
            Some(_) => {
                recorded.insert(site, None);
            }
        }
    }

    /// Record the Local class this prefix observes at each operand of a
    /// comparison whose nearest statement is `statement`. Resolve's comparison
    /// record reads it where the source alone leaves the Local open.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn record_comparison_operand_classes_v1(
        &self,
        statement: &SourceStmtSiteV1,
    ) {
        use crate::mir::dynamic_operator_contract::DynamicOperatorValueClassV1 as Class;
        let function = self.input.core();
        for binary in function.expression_source().binaries() {
            if function.source_site_inventory().containing_statement(binary.site()) != Some(statement)
                || crate::mir::resolved_value_profile::expression_class::comparison_operator_family_v1(
                    binary.operator(),
                ).is_none()
            {
                continue;
            }
            for operand in [binary.lhs(), binary.rhs()] {
                let class = match self.observe(operand) {
                    Some(OrdinaryObservation::TrivialLocal(_, Some(SourceScalarKind::Integer))) => Class::I64,
                    Some(OrdinaryObservation::TrivialLocal(_, Some(SourceScalarKind::Bool))) => Class::Bool,
                    _ => continue,
                };
                self.comparison_operand_classes.borrow_mut().entry(operand.clone()).or_insert(class);
            }
        }
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn comparison_operand_classes(
        &self,
    ) -> BTreeMap<SourceExprSiteV1, crate::mir::dynamic_operator_contract::DynamicOperatorValueClassV1> {
        self.comparison_operand_classes.borrow().clone()
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn null_comparisons(
        &self,
    ) -> BTreeMap<SourceExprSiteV1, NullComparisonEvidenceV1> {
        self.null_comparisons.borrow().iter()
            .filter_map(|(site, evidence)| Some((site.clone(), evidence.clone()?)))
            .collect()
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn observe(&self, site: &SourceExprSiteV1) -> Option<OrdinaryObservation> {
        if self.input.core().expression_source().negative_float_immediate(site).is_some() {
            return Some(OrdinaryObservation::Float);
        }
        match self.input.core().expression_source().literal(site) {
            Some(ResolvedLiteralSourceV1::Integer(value)) => {
                return Some(OrdinaryObservation::Integer(*value));
            }
            Some(ResolvedLiteralSourceV1::Bool(value)) => {
                return Some(OrdinaryObservation::Bool(*value));
            }
            Some(ResolvedLiteralSourceV1::Null) => {
                return Some(OrdinaryObservation::Null);
            }
            // The literal has no value here; the evaluation owns it.
            Some(ResolvedLiteralSourceV1::Float(_)) => {
                return Some(OrdinaryObservation::Float);
            }
            _ => {}
        }
        let ResolvedLexicalRefV1::Local(binding) = self.input.core().variable_ref(site)? else {
            return None;
        };
        match self.locals.get(&binding)? {
            StoredLocal::Home { .. }
            | StoredLocal::ReceivedHandle { .. }
            | StoredLocal::Map { .. }
            | StoredLocal::CountedSlotMap { .. }
            | StoredLocal::BorrowedMap => Some(OrdinaryObservation::Handle(binding)),
            // A nullable result is a produced value, never a handle root —
            // the `Void` sentinel arm keeps every Handle-classified use
            // fail-closed while `new` argument observation can still name
            // the binding's value.
            StoredLocal::ReceivedNullable { .. } => Some(OrdinaryObservation::BoundValue(binding)),
            // Preserve the exact lifecycle owner but do not grant this
            // opaque carrier a read, scalar, or movable-root classification.
            StoredLocal::DynamicInvocationResult { .. } => None,
            StoredLocal::BorrowedNullable(state) => state.legacy_observation_v1(binding),
            StoredLocal::StoredMapGet(_) => Some(OrdinaryObservation::BoundValue(binding)),
            StoredLocal::ReceivedMixed(_) => Some(OrdinaryObservation::BoundValue(binding)),
            StoredLocal::Handle(root)
                if !matches!(self.locals.get(root), Some(StoredLocal::Consumed | StoredLocal::MovedOut)) =>
            {
                Some(OrdinaryObservation::Handle(*root))
            }
            StoredLocal::Handle(_) | StoredLocal::Consumed | StoredLocal::MovedOut => None,
            StoredLocal::TaggedDynamic => self
                .tagged_dynamic_read_v1(site)
                .map(|_| OrdinaryObservation::TaggedDynamicLocal(binding)),
            // A field-read alias names borrowed storage, never a movable
            // value — every observation lane stays fail-closed on it.
            StoredLocal::StaticText { .. }
            | StoredLocal::Shared { .. }
            | StoredLocal::Text { .. }
            | StoredLocal::TextBranch { .. }
            | StoredLocal::LexicalDynamic(_)
            | StoredLocal::LoopText { .. }
            | StoredLocal::FieldAlias { .. }
            | StoredLocal::NamedArrayHolder(_)
            | StoredLocal::BorrowedArray { .. } => None,
            StoredLocal::Trivial(kind) => Some(OrdinaryObservation::TrivialLocal(binding, *kind)),
            StoredLocal::BoundValue => Some(OrdinaryObservation::BoundValue(binding)),
            StoredLocal::Null => Some(OrdinaryObservation::Null),
            StoredLocal::Float => None,
            StoredLocal::Uninitialized => None,
        }
    }

    /// Argument-position observation for one selected `new` site. Literal
    /// and local rows come from `observe` first; a `receiver.field`
    /// expression is admitted only when the caller's issuer predicate proves
    /// the field `i64` on the receiver's own source definition — the scanner
    /// never infers a field class from MIR types or runtime layout. The
    /// predicate may be invoked twice for the same site (the observation
    /// pass and the accounting pass walk the same arguments), so the issuer
    /// must answer idempotently.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn observe_selected_argument<E>(
        &self,
        site: &SourceExprSiteV1,
        field_source: &mut impl crate::mir::resolved_semantics::home_new_prefix::HomeFieldSourceConsultV1<E>,
    ) -> Result<Option<SelectedNewArgumentKindV1>, E> {
        if let Some(observation) = self.observe(site) {
            return Ok(observation.into_selected_argument());
        }
        // An explicit `move x` actual is the operand's own handle transfer.
        if let Some(moved) = self
            .input
            .core()
            .expression_source()
            .moved(site)
        {
            return Ok(self
                .observe(moved.operand())
                .and_then(|observation| observation.into_selected_argument())
                .filter(|kind| matches!(kind, SelectedNewArgumentKindV1::Handle { .. })));
        }
        let Ok(expr) = self
            .input
            .source()
            .expr_at(&OwnedExprSiteV1::new(self.input.owner(), site.clone()))
        else {
            return Ok(None);
        };
        let ASTNode::FieldAccess { field, .. } = expr.node() else {
            return Ok(None);
        };
        let Ok(receiver) = self
            .input
            .source()
            .child_expr_from_expr(&expr, ExprChildRoleV1::Receiver)
        else {
            return Ok(None);
        };
        let Some(OrdinaryObservation::Handle(home)) = self.observe(receiver.site()) else {
            return Ok(None);
        };
        let Some(ResolvedLexicalRefV1::Local(binding)) =
            self.input.core().variable_ref(receiver.site())
        else {
            return Ok(None);
        };
        let field_site = OwnedExprSiteV1::new(self.input.owner(), site.clone());
        if !field_source.argument_i64_field(&field_site, receiver.site(), binding, home, field)? {
            return Ok(None);
        }
        Ok(Some(SelectedNewArgumentKindV1::I64Field {
            object: binding,
        }))
    }

    /// `root` is a self-rooted handle exactly when it stores itself —
    /// i.e. a parameter-installed handle, never a live Home/Map local.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn is_self_rooted_handle(&self, root: BindingRefV1) -> bool {
        matches!(self.locals.get(&root), Some(StoredLocal::Handle(r)) if *r == root)
    }

    /// `root` is a live map-installed local — the entry borrows it by
    /// reference; the local stays the owner and still issues its own End.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn is_map_local(&self, root: BindingRefV1) -> bool {
        matches!(self.locals.get(&root), Some(StoredLocal::Map { .. } | StoredLocal::CountedSlotMap { .. }))
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn is_counted_slot_map_v1(&self, binding: BindingRefV1) -> bool {
        matches!(self.locals.get(&binding), Some(StoredLocal::CountedSlotMap { .. }))
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn map_origin(&self, binding: BindingRefV1) -> Option<&OwnedExprSiteV1> {
        match self.locals.get(&binding)? {
            StoredLocal::Map { origin } => origin.as_ref(),
            _ => None,
        }
    }

    /// `root` is a `: MapBox` declared formal — caller-owned map storage
    /// borrowed read-only. It participates in reads and borrowed-entry
    /// classification but owns nothing: `is_map_local` stays owned-only so
    /// a borrowed formal can never ride the map-local return lane.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn is_borrowed_map(&self, root: BindingRefV1) -> bool {
        matches!(self.locals.get(&root), Some(StoredLocal::BorrowedMap))
    }

    /// The sealed `new` acquisition site of a live Home local root.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn home_acquisition(&self, root: BindingRefV1) -> Option<&super::super::OwnedExprSiteV1> {
        match self.locals.get(&root)? {
            StoredLocal::Home { acquisition, .. } => Some(acquisition),
            _ => None,
        }
    }

    /// The direct read this prefix proves at `site`: the binding's one stable
    /// live Home acquired in `owner`, or the stored null. Only the prefix's own
    /// Local state decides; names, type names and MIR numbers never do.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn direct_local_read_v1(
        &self,
        owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
        site: &SourceExprSiteV1,
        homes: &[LiveHomeV1],
    ) -> Option<super::super::DirectLocalReadV1> {
        let ResolvedLexicalRefV1::Local(binding) = self.input.core().variable_ref(site)? else {
            return None;
        };
        let acquisition = match self.locals.get(&binding)? {
            StoredLocal::Null => None,
            StoredLocal::Home { acquisition, .. }
                if acquisition.owner() == owner
                    && homes.iter().filter(|home| home.is_stable_binding(binding)).count() == 1 =>
            {
                Some(acquisition.clone())
            }
            _ => return None,
        };
        Some(super::super::DirectLocalReadV1 { site: site.clone(), binding, acquisition })
    }

    /// `print(x)` of a Local that holds a Float.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn float_local_read_v1(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<super::super::DirectLocalReadV1> {
        let ResolvedLexicalRefV1::Local(binding) = self.input.core().variable_ref(site)? else {
            return None;
        };
        matches!(self.locals.get(&binding)?, StoredLocal::Float)
            .then(|| super::super::DirectLocalReadV1 { site: site.clone(), binding, acquisition: None })
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn direct_available_home(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<(BindingRefV1, &super::super::OwnedExprSiteV1)> {
        let ResolvedLexicalRefV1::Local(binding) = self.input.core().variable_ref(site)? else {
            return None;
        };
        match self.locals.get(&binding)? {
            StoredLocal::Home { acquisition, .. } => Some((binding, acquisition)),
            _ => None,
        }
    }

    /// The receiver class provenance for a `receiver.field` initializer
    /// read: `OwnedHome` for a claim-local `new` local, `RootedHandle` for
    /// a handle alias or self-rooted entry/param binding (the stored root
    /// names the movable handle root the candidate/entry proof consults),
    /// `Alias` for a binding produced by an earlier proven field read — its
    /// declared class is the receiver's own class authority.
    /// Scope selection preserves rejected receiver provenance; a dead root
    /// must not silently send a selected field condition back to the raw lane.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn is_field_read_candidate(&self, binding: BindingRefV1) -> bool {
        matches!(
            self.locals.get(&binding),
            Some(
                StoredLocal::Home { .. }
                    | StoredLocal::Handle(_)
                    | StoredLocal::FieldAlias { .. }
                    | StoredLocal::ReceivedNullable { .. }
                    | StoredLocal::Consumed
                    | StoredLocal::MovedOut
            )
        ) || self.has_declared_read_origin_v1(binding)
    }

    /// The binding is a live received nullable: a `NullableObject` call
    /// result the caller owns conditionally. Unlike `field_read_receiver`
    /// this lane answers without the non-null narrowing mark — a borrowed
    /// actual carries both runtime states, so the source classifier only
    /// needs the stored class itself.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn is_received_nullable(&self, binding: BindingRefV1) -> bool {
        matches!(
            self.locals.get(&binding),
            Some(StoredLocal::ReceivedNullable { .. })
        )
    }
}
