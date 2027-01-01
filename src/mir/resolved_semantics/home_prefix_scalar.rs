//! Current scalar reads join original reaching definitions to the covered Prefix.
use super::super::{
    CheckedBindingRebindFrameV1, CheckedInitializerExpressionFrameV1, LocalCallObservationV1,
    LocalCallResultClassV1,
};
use super::*;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
use crate::mir::resolved_semantics::source_value_flow::{
    SourceValueEdgeV1, SourceValueJoinKindV1, SourceValueOriginV1, SourceValueRefV1,
    VerifiedSourceValueFlowV1,
};
use std::{rc::Rc, sync::Arc};

/// Source scalar class retained from an exact literal or declaration contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceScalarKind {
    Integer,
    Bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CurrentScalarProducerV1 {
    SignedEntry(BindingRefV1),
    CheckedInteger(borrowed_integer_comparison::BorrowedIntegerComparisonSourceV1),
    Integer {
        site: SourceExprSiteV1,
        binding: BindingRefV1,
        value: i64,
    },
    /// A Local initialized by a Bool literal: its original site, binding and
    /// value. Never a divisor, a rebind or a join input.
    Bool {
        site: SourceExprSiteV1,
        binding: BindingRefV1,
        value: bool,
    },
    Call(LocalCallObservationV1),
    ExternalScalar { site: OwnedExprSiteV1, binding: BindingRefV1 },
    FieldRead(Rc<super::super::field_read::ScalarFieldReadSourceV1>),
    Initializer(Rc<CheckedInitializerExpressionFrameV1>),
    Operation(Rc<super::super::ExpressionScalarOperationLoanV1>),
    BindingRebind(Rc<CheckedBindingRebindFrameV1>),
    BranchNormal(Rc<BranchNormalScalarSourceV1>),
    LoopHeader(Rc<super::source_loop::LoopHeaderValueBasisV1>),
    LoopAfter {
        product: Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopProductV2>,
        binding: BindingRefV1,
    },
}
/// Complete original BranchNormal inputs, qualified by the existing scalar
/// producer walk. Identity is the original immutable flow coordinate, not a
/// newly allocated wrapper; separate reads may borrow this same source value.
#[derive(Debug)]
pub(crate) struct BranchNormalScalarSourceV1 {
    flow: Arc<VerifiedSourceValueFlowV1>,
    value: SourceValueRefV1,
    binding: BindingRefV1,
    site: SourceStmtSiteV1,
    incoming: Box<[(SourceValueEdgeV1, SourceValueRefV1, CurrentScalarProducerV1)]>,
}
impl PartialEq for BranchNormalScalarSourceV1 {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.flow, &other.flow)
            && self.value == other.value
            && self.binding == other.binding
            && self.site == other.site
    }
}
impl Eq for BranchNormalScalarSourceV1 {}
impl BranchNormalScalarSourceV1 {
    pub(crate) fn identity_v1(&self) -> (usize, SourceValueRefV1, BindingRefV1, SourceStmtSiteV1) {
        (
            Arc::as_ptr(&self.flow) as usize,
            self.value,
            self.binding,
            self.site.clone(),
        )
    }

    pub(crate) fn binding(&self) -> BindingRefV1 {
        self.binding
    }
    pub(crate) fn site(&self) -> &SourceStmtSiteV1 {
        &self.site
    }
    pub(crate) fn incoming(
        &self,
    ) -> &[(SourceValueEdgeV1, SourceValueRefV1, CurrentScalarProducerV1)] {
        &self.incoming
    }
    pub(crate) fn checked_integer_incoming_v1(
        &self,
        arm: usize,
    ) -> Option<(BindingRefV1, &borrowed_integer_comparison::BorrowedIntegerComparisonSourceV1)> {
        match &self.incoming[arm].2 {
            CurrentScalarProducerV1::CheckedInteger(source) => Some((self.binding, source)),
            _ => None,
        }
    }

    pub(crate) fn corroborates_original(&self) -> bool {
        self.incoming.len() == 2
            && self.flow.branch_join_inputs_at(self.value, self.binding, &self.site)
                .is_some_and(|incoming| incoming.iter().zip(self.incoming.iter())
                    .all(|((edge, value), (observed, original, _))|
                        edge == observed && value == original))
    }
}

/// A source read, not a physical operand or permission inferred from an I64 class.
#[derive(Debug, Clone)]
pub(crate) struct CurrentScalarReadV1 {
    read: SourceExprSiteV1,
    binding: BindingRefV1,
    kind: SourceScalarKind,
    value: SourceValueRefV1,
    origin: SourceValueRefV1,
    flow: Arc<VerifiedSourceValueFlowV1>,
    producer: CurrentScalarProducerV1,
}
impl PartialEq for CurrentScalarReadV1 {
    fn eq(&self, other: &Self) -> bool {
        self.read == other.read
            && self.binding == other.binding
            && self.value == other.value
            && self.origin == other.origin
            && Arc::ptr_eq(&self.flow, &other.flow)
            && match (&self.producer, &other.producer) {
                (CurrentScalarProducerV1::Operation(a), CurrentScalarProducerV1::Operation(b)) => {
                    Rc::ptr_eq(a, b)
                }
                (
                    CurrentScalarProducerV1::Initializer(a),
                    CurrentScalarProducerV1::Initializer(b),
                ) => Rc::ptr_eq(a, b),
                (
                    CurrentScalarProducerV1::BindingRebind(a),
                    CurrentScalarProducerV1::BindingRebind(b),
                ) => Rc::ptr_eq(a, b),
                (CurrentScalarProducerV1::FieldRead(a), CurrentScalarProducerV1::FieldRead(b)) => {
                    Rc::ptr_eq(a, b)
                }
                (a, b) => a == b,
            }
    }
}
impl Eq for CurrentScalarReadV1 {}
impl CurrentScalarReadV1 {
    pub(crate) fn has_checked_integer_join(&self) -> bool {
        matches!(self.producer(), CurrentScalarProducerV1::BranchNormal(join)
            if join.corroborates_original()
                && join.incoming().iter().any(|(_, _, producer)|
                    matches!(producer, CurrentScalarProducerV1::CheckedInteger(_))))
    }

    /// Borrow the SAME original point for the independent source SUM solver.
    pub(crate) fn point_for_original_flow_v1(
        &self,
        flow: &Arc<VerifiedSourceValueFlowV1>,
    ) -> Option<SourceValueRefV1> {
        (Arc::ptr_eq(flow, &self.flow)
            && flow.is_complete()
            && flow.owner() == self.binding.owner()
            && flow.read(&self.read, self.binding) == Some(self.value))
        .then_some(self.value)
    }
    pub(crate) fn read(&self) -> &SourceExprSiteV1 {
        &self.read
    }
    pub(crate) fn binding(&self) -> BindingRefV1 {
        self.binding
    }
    pub(crate) fn kind(&self) -> SourceScalarKind {
        self.kind
    }
    /// A value proven at this exact read from an original integer definition.
    pub(crate) fn exact_integer_value_v1(&self) -> Option<i64> {
        match self.producer() {
            CurrentScalarProducerV1::Integer { value, .. } => Some(*value),
            _ => None,
        }
    }
    pub(crate) fn producer(&self) -> &CurrentScalarProducerV1 {
        &self.producer
    }
    /// The original expression this read's own flow resolves to, lent
    /// read-only: the exact read point must still be the flow's value for this
    /// binding. The read binding may differ from the origin's (`local y = x`).
    pub(crate) fn origin_expression_v1(&self) -> Option<&SourceExprSiteV1> {
        if !self.flow.is_complete()
            || self.flow.owner() != self.binding.owner()
            || self.flow.read(&self.read, self.binding) != Some(self.value)
        {
            return None;
        }
        match self.flow.origin(self.origin)? {
            SourceValueOriginV1::Expression(site) => Some(site),
            _ => None,
        }
    }
}
fn is_trivial_integer(local: &StoredLocal) -> bool {
    matches!(local, StoredLocal::Trivial(Some(SourceScalarKind::Integer)))
}

impl PrefixLocalFlow<'_> {
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn can_rebind_integer_v1(
        &self,
        binding: BindingRefV1,
        homes: &[LiveHomeV1],
    ) -> bool {
        self.local_without_home(binding, homes).is_some_and(is_trivial_integer)
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn displaced_home_absent(
        &self,
        binding: BindingRefV1,
        homes: &[LiveHomeV1],
    ) -> bool {
        self.local_without_home(binding, homes)
            .is_some_and(|local| is_trivial_integer(local) || matches!(local, StoredLocal::Null))
    }
    fn local_without_home(&self, binding: BindingRefV1, homes: &[LiveHomeV1]) -> Option<&StoredLocal> {
        (binding.owner() == self.input.owner() && !homes.iter().any(|home| home.binding() == binding))
            .then(|| self.locals.get(&binding))
            .flatten()
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn current_scalar_read_v1(
        &self,
        site: &SourceExprSiteV1,
        calls: &[LocalCallObservationV1],
    ) -> Option<CurrentScalarReadV1> {
        let observed = self.observe(site);
        let OrdinaryObservation::TrivialLocal(binding, Some(kind)) = observed? else {
            return None;
        };
        let function = self.input.core();
        let Some(flow) = function.expression_source().value_flow() else {
            if crate::config::env::builder_debug_enabled() {
                eprintln!("[scalar-read] {site:?} no value flow");
            }
            return None;
        };
        let Some(value) = flow.read(site, binding) else {
            if crate::config::env::builder_debug_enabled() {
                eprintln!(
                    "[scalar-read] {site:?} binding={binding:?} kind={kind:?} has no flow read"
                );
            }
            return None;
        };
        let Some((origin, producer)) = self.scalar_producer_for_value_v1(binding, value, calls)
        else {
            if crate::config::env::builder_debug_enabled() {
                eprintln!("[scalar-read] {site:?} binding={binding:?} kind={kind:?} has no current producer");
            }
            return None;
        };
        Some(CurrentScalarReadV1 {
            read: site.clone(),
            binding,
            kind,
            value,
            origin,
            flow: Arc::clone(flow),
            producer,
        })
    }

    /// Resolve a proved current scalar's exact original value without inventing
    /// a read site. The Loop Header entry uses this same producer owner.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn scalar_producer_for_value_v1(
        &self,
        binding: BindingRefV1,
        value: SourceValueRefV1,
        calls: &[LocalCallObservationV1],
    ) -> Option<(SourceValueRefV1, CurrentScalarProducerV1)> {
        // Local classes, plans, calls and Loop evidence are fixed only for this
        // query. Share completed producers by original coordinates within it.
        self.scalar_producer_with_path_v1(
            binding,
            value,
            calls,
            &mut BTreeSet::new(),
            &mut BTreeMap::new(),
        )
    }
    fn scalar_producer_with_path_v1(
        &self,
        binding: BindingRefV1,
        value: SourceValueRefV1,
        calls: &[LocalCallObservationV1],
        path: &mut BTreeSet<SourceValueRefV1>,
        completed: &mut BTreeMap<
            (BindingRefV1, SourceValueRefV1),
            (SourceValueRefV1, CurrentScalarProducerV1),
        >,
    ) -> Option<(SourceValueRefV1, CurrentScalarProducerV1)> {
        if !path.insert(value) {
            return None;
        }
        // Remove active membership on every early return, including failed
        // incoming/alias checks. Failed or unfinished evidence is never reused.
        let result = (|| {
            if let Some(producer) = completed.get(&(binding, value)) {
                return Some(producer.clone());
            }
            let Some(StoredLocal::Trivial(Some(kind))) = self.locals.get(&binding) else {
                return None;
            };
            let kind = *kind;
            if binding.owner() != self.input.owner() {
                return None;
            }
            // Only Integer reads have field/call/rebind producers; an exact Bool
            // read is produced by its Local initializer frame or literal alone.
            let frame_class = |frame: &CheckedInitializerExpressionFrameV1| match kind {
                SourceScalarKind::Integer => frame.is_i64(),
                SourceScalarKind::Bool => frame.is_bool(),
            };
            let function = self.input.core();
            let flow = function.expression_source().value_flow()?;
            // A completed source rebind is its own producer, including `x = x`.
            // Preserve it before following aliases; it is never an initializer.
            let rebind = |original: &SourceExprSiteV1| {
                let plans = self.expression_plans.borrow();
                let mut frames =
                    plans
                        .iter()
                        .filter_map(|plan| plan.rebind_frame())
                        .filter(|frame| {
                            frame.target().owner() == binding.owner()
                                && frame
                                    .source()
                                    .nodes()
                                    .first()
                                    .is_some_and(|node| node.site() == original)
                        });
                let frame = frames.next()?;
                if frames.next().is_some() {
                    return None;
                }
                Some(CurrentScalarProducerV1::BindingRebind(Rc::clone(frame)))
            };
            // A signed root-reference initializer records the original use/Copy,
            // but forwards its producer rather than creating another value root.
            let origin = flow.alias_terminal_with_expression_boundary(
                value,
                |site| function.variable_ref(site),
                |site| {
                    rebind(site).is_some()
                        || self
                            .expression_plans
                            .borrow()
                            .iter()
                            .filter_map(|plan| plan.initializer_frame())
                            .any(|frame| {
                                frame_class(frame)
                                    && frame.signed_root_sum().is_none()
                                    && frame
                                        .source()
                                        .nodes()
                                        .first()
                                        .is_some_and(|node| node.site() == site)
                            })
                },
            )?;
            let producer = match flow.origin(origin)? {
                SourceValueOriginV1::Expression(site) => rebind(site),
                SourceValueOriginV1::AssignmentResult { statement, binding: written } => {
                    let plans = self.expression_plans.borrow();
                    let mut frames = plans.iter().filter_map(|plan| plan.rebind_frame()).filter(|frame| {
                        frame.target() == *written && frame.source().root().statement() == statement
                            && frame.source().assignment_operation().is_some()
                    });
                    let frame = frames.next()?;
                    if frames.next().is_some() { return None; }
                    Some(CurrentScalarProducerV1::BindingRebind(Rc::clone(frame)))
                }
                _ => None,
            };
            let producer = if let Some(rebind) = producer {
                rebind
            } else {
                match flow.origin(origin)? {
                    SourceValueOriginV1::Join {
                        binding: original,
                        site,
                        kind: SourceValueJoinKindV1::BranchNormal,
                        incoming,
                    } => {
                        if incoming.len() != 2
                            || !matches!(
                                (&incoming[0].0, &incoming[1].0),
                                (SourceValueEdgeV1::ThenNormal, SourceValueEdgeV1::ElseNormal)
                            )
                        {
                            return None;
                        }
                        let statement = SourceStmtSiteV1::from_node(site.node().clone());
                        let inputs = incoming
                            .iter()
                            .map(|(edge, value)| {
                                let producer = self
                                    .scalar_producer_with_path_v1(
                                        *original, *value, calls, path, completed,
                                    )
                                    .map(|(_, producer)| producer)
                                    .or_else(|| {
                                        let formal = flow.alias_entry_origin(*value, |at| {
                                            function.variable_ref(at)
                                        })?;
                                        self.normal_edge_comparisons(&statement)
                                            .find(|source| source.formal() == formal)
                                            .cloned()
                                            .map(CurrentScalarProducerV1::CheckedInteger)
                                    })?;
                                Some((edge.clone(), *value, producer))
                            })
                            .collect::<Option<Vec<_>>>()?;
                        let basis = Rc::new(BranchNormalScalarSourceV1 {
                            flow: Arc::clone(flow),
                            value: origin,
                            binding: *original,
                            site: statement,
                            incoming: inputs.into_boxed_slice(),
                        });
                        if !basis.corroborates_original() {
                            return None;
                        }
                        CurrentScalarProducerV1::BranchNormal(basis)
                    }
                    SourceValueOriginV1::Join { .. } => match self
                        .source_loop
                        .as_ref()
                        .and_then(|active| active.header_for_value(flow, origin))
                    {
                        Some(basis) if basis.entry_producer().scalar().is_some() => {
                            CurrentScalarProducerV1::LoopHeader(Rc::clone(basis))
                        }
                        Some(_) => return None,
                        None => self.source_loop_after_for_value_v2(flow, origin)?,
                    },
                    SourceValueOriginV1::Entry(root) if self.signed_formals.contains(root) => {
                        CurrentScalarProducerV1::SignedEntry(*root)
                    }
                    SourceValueOriginV1::Expression(original) if kind == SourceScalarKind::Integer
                        && self.plugin_calls.borrow().get(original).is_some_and(|(call, _)|
                            call.receiver_site.is_some() && call.write.is_some()) =>
                    {
                        let calls = self.plugin_calls.borrow();
                        let binding = calls.get(original)?.0.write.as_ref()?.binding;
                        CurrentScalarProducerV1::ExternalScalar {
                            site: OwnedExprSiteV1::new(self.input.owner(), original.clone()),
                            binding,
                        }
                    }
                    SourceValueOriginV1::Expression(original) => {
                        let mut definitions = function
                            .expression_source()
                            .initializers()
                            .filter(|row| row.initializer_site() == Some(original));
                        let initializer = definitions.next()?;
                        if definitions.next().is_some()
                            || initializer.binding().owner() != binding.owner()
                            || !matches!(
                                initializer.declaration_site(),
                                super::super::SourceBindingSiteV1::Local { .. }
                            )
                        {
                            return None;
                        }
                        if let Some(source) =
                            self.scalar_field_read_source_v1(initializer.binding(), original)
                        {
                            CurrentScalarProducerV1::FieldRead(source)
                        } else if let Some(ResolvedLiteralSourceV1::Integer(value)) =
                            function.expression_source().literal(original)
                        {
                            CurrentScalarProducerV1::Integer {
                                site: original.clone(),
                                binding: initializer.binding(),
                                value: *value,
                            }
                        } else if let Some(ResolvedLiteralSourceV1::Bool(value)) =
                            function.expression_source().literal(original)
                        {
                            CurrentScalarProducerV1::Bool {
                                site: original.clone(),
                                binding: initializer.binding(),
                                value: *value,
                            }
                        } else {
                            let plans = self.expression_plans.borrow();
                            let mut operations = plans
                                .iter()
                                .flat_map(|plan| plan.scalar_operations())
                                .filter(|operation| {
                                    operation.binary().site() == original
                                        && operation.initializer().is_some_and(|row| {
                                            row.binding() == initializer.binding()
                                        })
                                });
                            if let Some(operation) = operations.next() {
                                if operations.next().is_some() {
                                    return None;
                                }
                                CurrentScalarProducerV1::Operation(Rc::clone(operation))
                            } else {
                                let mut frames = plans
                                    .iter()
                                    .filter_map(|plan| plan.initializer_frame())
                                    .filter(|frame| {
                                        frame_class(frame)
                                            && frame.binding() == initializer.binding()
                                            && frame
                                                .source()
                                                .nodes()
                                                .first()
                                                .is_some_and(|node| node.site() == original)
                                    });
                                if let Some(frame) = frames.next() {
                                    if frames.next().is_some() {
                                        return None;
                                    }
                                    CurrentScalarProducerV1::Initializer(Rc::clone(frame))
                                } else {
                                    let mut matching = calls.iter().filter(|call| {
                                        call.owner() == self.input.owner()
                                            && call.site().site() == original
                                            && call.result() == LocalCallResultClassV1::I64
                                            && call.local_binding()
                                                == Some((
                                                    initializer.declaration_site(),
                                                    initializer.binding(),
                                                ))
                                    });
                                    let call = matching.next()?;
                                    if matching.next().is_some() {
                                        return None;
                                    }
                                    CurrentScalarProducerV1::Call(call.clone())
                                }
                            }
                        }
                    }
                    _ => return None,
                }
            };
            // A read keeps the producer of its own class. A Bool read is produced
            // by its Local initializer frame, literal or completed rebind; joins
            // have no Bool producer law.
            let fits = match kind {
                SourceScalarKind::Integer => !matches!(producer, CurrentScalarProducerV1::Bool { .. }),
                SourceScalarKind::Bool => matches!(
                    producer,
                    CurrentScalarProducerV1::Initializer(_) | CurrentScalarProducerV1::Bool { .. }
                        | CurrentScalarProducerV1::BindingRebind(_)
                ),
            };
            if !fits {
                return None;
            }
            Some((origin, producer))
        })();
        path.remove(&value);
        if let Some(producer) = &result {
            completed.insert((binding, value), producer.clone());
        }
        result
    }
}
