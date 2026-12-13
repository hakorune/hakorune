//! Existing lexical receiver class provenance; no call issuance or consumption.
use super::*;

/// Provenance chains through caller edges could loop on mutually
/// recursive callables; the join simply proves nothing past this depth.
const MAX_PROVENANCE_DEPTH: u32 = 16;

pub(super) struct LexicalReceiverClassSourceV1<'a> {
    new_classes: &'a std::collections::BTreeMap<OwnedExprSiteV1, Box<str>>,
    ordinary_box_names: &'a [Box<str>],
    field_write_claims: &'a super::super::field_write_claim::OrdinaryNewFieldWriteClaimsV1,
    callable_result_classes: &'a super::super::result_class_claim::OrdinaryNewResultClassClaimsV1,
    parameters: &'a crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    app_main: Option<AppMainSourceRefV1<'a>>,
}

impl<'a> LexicalReceiverClassSourceV1<'a> {
    pub(super) fn prepared(
        new_classes: &'a std::collections::BTreeMap<OwnedExprSiteV1, Box<str>>,
        ordinary_box_names: &'a [Box<str>],
        field_write_claims: &'a super::super::field_write_claim::OrdinaryNewFieldWriteClaimsV1,
        callable_result_classes: &'a super::super::result_class_claim::OrdinaryNewResultClassClaimsV1,
        parameters: &'a crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
        app_main: Option<AppMainSourceRefV1<'a>>,
    ) -> Self {
        Self {
            new_classes,
            ordinary_box_names,
            field_write_claims,
            callable_result_classes, parameters, app_main,
        }
    }

    fn callable_result_class(&self, batch: &VerifiedResolvedCallableSemanticBatchV1,
        selected: &VerifiedSelectedCallableBatchMapV1,
        key: &CanonicalSameModuleCallableKeyV1) -> Option<&str> {
        match self.callable_result_classes.get(key) {
            Some(super::super::result_class_claim::OrdinaryNewResultClassV1::Object(class)) => Some(class),
            Some(super::super::result_class_claim::OrdinaryNewResultClassV1::NullableObject(class))
                if selected.direct_result(key, batch).is_some_and(|exits| exits.nullable) => Some(class),
            _ => None,
        }
    }
}

impl LexicalReceiverClassSourceV1<'_> {
    /// Prove one callee `Parameter{index}` receiver's class from caller
    /// edges. The callee must be the only selected declaration carrying its
    /// name+arity, otherwise candidate edges cannot be attributed. Every
    /// lexical/current-owner call site spelled with that selector+arity then
    /// contributes its argument binding's sole-initializer claim class; the
    /// parameter is proven only when every observed claim class collapses to
    /// exactly one. Edges whose argument is rebound, lacks a sole
    /// initializer, or is not a claim-proven local read carry no evidence —
    /// they neither prove nor veto the parameter.
    pub(super) fn prove_parameter_class(
        &self,
        batch: &VerifiedResolvedCallableSemanticBatchV1,
        selected: &VerifiedSelectedCallableBatchMapV1,
        need: &LexicalInstanceCallNeedV1,
        index: u32,
    ) -> Result<Option<Box<str>>, String> {
        self.parameter_class(batch, selected, need.callee_slot, index, 0)
    }

    /// The `prove_parameter_class` join keyed on the containing function's
    /// batch slot instead of a call-site need, so initializer-call receiver
    /// bindings can reuse the same caller-edge proof.
    fn parameter_class(
        &self,
        batch: &VerifiedResolvedCallableSemanticBatchV1,
        selected: &VerifiedSelectedCallableBatchMapV1,
        callee_slot: u32,
        index: u32,
        depth: u32,
    ) -> Result<Option<Box<str>>, String> {
        let Some(callee_key) = selected.keys().find_map(|selected_key| {
            let SelectedNormalCallableKeyV1::Cataloged(key) = selected_key else {
                return None;
            };
            (selected.batch_slot(selected_key) == Some(callee_slot)).then(|| key.clone())
        }) else {
            return Ok(None);
        };
        // A take declaration supplies nominal class, not entry or ownership
        // permission. The original full incoming cohort still closes later.
        let mut contracts = self.parameters.for_batch_slot(callee_slot);
        if let Some(contract) = contracts.next() {
            if contracts.next().is_some() {
                return Err(freeze("lexical-instance-call/batch-loan"));
            }
            if let Some(formal) = contract.parameters.get(index as usize)
                .filter(|formal| formal.takes_declared_object_v1()) {
                let valid = batch.with_lowering_input(callee_slot, |input| {
                    input.owner() == contract.owner
                        && formal.ordinal == index
                        && formal.binding.owner() == contract.owner
                        && input.function().binding(formal.binding).is_some_and(|binding|
                            binding.kind() == BindingKindV1::Parameter { index })
                }).map_err(|_| freeze("lexical-instance-call/batch-loan"))?;
                if !valid { return Err(freeze("lexical-instance-call/batch-loan")); }
                if let crate::mir::callable_parameter_contract::CallableParameterContractKindV1::DeclaredObject(class) = &formal.kind {
                    if self.ordinary_box_names.iter().any(|name| name == class) {
                        return Ok(Some(class.clone()));
                    }
                }
                return Ok(None);
            }
        }
        let callee_declarations = selected
            .keys()
            .filter(|selected_key| {
                let SelectedNormalCallableKeyV1::Cataloged(key) = selected_key else {
                    return false;
                };
                key.name() == callee_key.name() && key.arity() == callee_key.arity()
            })
            .count();
        if callee_declarations != 1 {
            return Ok(None);
        }
        // Universal quantification: every package call site spelled with the
        // callee's selector+arity is a potential edge into it. Arming the
        // parameter receiver requires every such edge to pass an argument
        // that is a sole-initializer, never-rebound, claim-proven local read
        // of one ordinary box — and all observed classes must collapse to a
        // single name. Any edge we cannot prove vetoes the parameter; a
        // vetoed or unproven parameter simply stays unarmed.
        let mut classes = std::collections::BTreeSet::<Box<str>>::new();
        let mut visit_edge = |slot, input: crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1<'_>| -> Result<bool, String> {
            let owner = input.owner();
            for (_site, call) in input.function().method_calls() {
                if call.selector() != callee_key.name()
                    || call.arity() != callee_key.arity()
                {
                    continue;
                }
                let Some(class) = ({
                    if !matches!(
                        call.receiver(),
                        ResolvedMethodCallReceiverSourceV1::Lexical(
                            ResolvedLexicalRefV1::Local(_)
                        ) | ResolvedMethodCallReceiverSourceV1::CurrentOwner
                    ) {
                        None
                    } else {
                        let Some(argument) = call
                            .arguments()
                            .iter()
                            .find(|argument| argument.ordinal() == index)
                        else {
                            return Ok(false);
                        };
                        let Some(ResolvedLexicalRefV1::Local(argument_binding)) =
                            input.function().variable_ref(argument.site())
                        else {
                            return Ok(false);
                        };
                        if argument_binding.owner() != owner
                            || input.function().assignment_targets().any(|(_, target)| {
                                matches!(
                                    target,
                                    ResolvedAssignmentTargetV1::BindingRebind(rebound)
                                        if *rebound == argument_binding
                                )
                            })
                        {
                            return Ok(false);
                        }
                        let mut initializers =
                            input.function().expression_source().initializers().filter(
                                |initializer| initializer.binding() == argument_binding,
                            );
                        let Some(initializer) = initializers.next() else {
                            return Ok(false);
                        };
                        if initializers.next().is_some() {
                            return Ok(false);
                        }
                        let Some(initializer_site) = initializer.initializer_site() else {
                            return Ok(false);
                        };
                        self.initializer_class(
                            batch,
                            selected,
                            slot,
                            owner,
                            input,
                            initializer_site,
                            depth + 1,
                        )?
                    }
                }) else {
                    return Ok(false);
                };
                let class: Box<str> = class;
                if !self
                    .ordinary_box_names
                    .iter()
                    .any(|name| name.as_ref() == class.as_ref())
                {
                    return Ok(false);
                }
                classes.insert(class);
            }
            Ok(true)
        };
        let veto = batch.try_for_each_lowering_input(|slot, input| {
            use std::ops::ControlFlow;
            match visit_edge(slot, input) {
                Ok(true) => ControlFlow::Continue(()),
                Ok(false) => ControlFlow::Break(Ok(())),
                Err(error) => ControlFlow::Break(Err(error)),
            }
        }).map_err(|_| freeze("lexical-instance-call/batch-loan"))?;
        if let std::ops::ControlFlow::Break(result) = veto {
            result?;
            return Ok(None);
        }
        match classes.len() {
            1 => Ok(classes.into_iter().next()),
            _ => Ok(None),
        }
    }

    /// Structural source precondition only. Numeric writer closure and every
    /// physical borrow still belong to the late Call and final consumers.
    pub(super) fn borrowed_receiver_interval_v1(
        &self, batch: &VerifiedResolvedCallableSemanticBatchV1,
        need: &LexicalInstanceCallNeedV1, callee_slot: u32,
        loan: &BorrowedReceiverSourceV1,
    ) -> Result<bool, String> {
        use crate::mir::resolved_semantics::{BodyEffectKindV1 as Effect,
            BodyExpressionShapeV1 as Shape, BodyMeReceiverV1, ResolvedAssignmentTargetV1,
            ResolvedLexicalRefV1 as Ref, SourcePathSegmentV1 as Part};
        if let BorrowedReceiverSourceV1::DeclaredRead(read) = loan {
            // Structural source qualification only. Prefix liveness, readonly
            // effects and the independent final-use interval remain mandatory.
            return batch.with_lowering_input(need.callee_slot, |input|
                input.owner() == need.owner && read.binding() == need.receiver_binding
                    && read.read().site() == &need.receiver_site
                    && read.corroborates_v1(input))
                .map_err(|_| freeze("lexical-instance-call/batch-loan"));
        }
        let Some(acquisition) = loan.acquisition() else { return Ok(false); };
        if matches!(loan, BorrowedReceiverSourceV1::OrdinaryCall(source) if !source.is_map_slot())
            || loan.destination() != need.receiver_binding
            || acquisition.owner() != need.owner { return Ok(false); }
        let caller = batch.with_lowering_input(need.callee_slot, |input| {
            let Some(shape) = input.body_shape() else { return false; };
            let Ok(ledger) = input.forest().callable_source_ledger(input.owner()) else { return false; };
            // Acquisition and call sit in one statement list (top level or one
            // nested block); the interval is the ordinals between them.
            let ordinal = |segment: &Part| match segment {
                Part::Body(i) | Part::IfThen(i) | Part::IfElse(i) => Some(*i),
                _ => None,
            };
            let [prefix @ .., acquired, Part::Initializer(_)] = acquisition.site().node().segments() else { return false; };
            let Some(start) = ordinal(acquired) else { return false };
            let call = need.call_site.node().segments();
            let end = match (loan, call) {
                (_, [head @ .., last]) if head == prefix && std::mem::discriminant(last) == std::mem::discriminant(acquired) => ordinal(last),
                (BorrowedReceiverSourceV1::DirectMapGet(_), [head @ .., last, Part::Initializer(_)])
                    if head == prefix && std::mem::discriminant(last) == std::mem::discriminant(acquired) => ordinal(last),
                _ => None,
            };
            let Some(end) = end else { return false };
            if prefix.iter().any(|segment| matches!(segment, Part::LoopBody(_) | Part::LambdaBody(_) | Part::TryBody(_) | Part::CatchBody(_))) { return false; }
            let inside = |site: &SourceExprSiteV1| {
                let path = site.node().segments();
                path.len() > prefix.len() && path.starts_with(prefix)
                    && std::mem::discriminant(&path[prefix.len()]) == std::mem::discriminant(acquired)
                    && ordinal(&path[prefix.len()]).is_some_and(|index| start <= index && index <= end)
            };
            let boundary = |site: &SourceExprSiteV1| site == acquisition.site() || site == &need.call_site;
            input.owner() == need.owner && start < end
                && input.function().variable_ref(&need.receiver_site) == Some(Ref::Local(loan.destination()))
                && ledger.uncaptured_binding(loan.destination())
                && shape.effects().iter().filter(|effect| inside(&effect.site))
                    .all(|effect| effect.kind == Effect::Call && boundary(&effect.site)
                        || matches!(loan, BorrowedReceiverSourceV1::DirectMapGet(_))
                            && effect.kind == Effect::NonLocalControl && shape.statements().iter().any(|row|
                                matches!(row, crate::mir::resolved_semantics::BodyStatementShapeV1::Return { site, .. }
                                    if site.node() == effect.site.node())))
                && !ledger.direct_call_observations().any(|(site, _)| inside(site))
                && ledger.method_calls().filter(|(site, _)| inside(site)).all(|(site, _)| boundary(site))
                && !input.function().expression_source().constructions().any(|new| inside(new.site()))
                && ledger.capture_demands().is_empty()
        }).map_err(|_| freeze("lexical-instance-call/batch-loan"))?;
        if !caller { return Ok(false); }
        batch.with_lowering_input(callee_slot, |input| {
            let Some(shape) = input.body_shape() else { return false; };
            let Ok(ledger) = input.forest().callable_source_ledger(input.owner()) else { return false; };
            if ledger.method_calls().next().is_some() || ledger.direct_call_observations().next().is_some()
                || !ledger.capture_demands().is_empty()
                || input.function().expression_source().constructions().next().is_some()
                || shape.effects().iter().any(|effect| effect.kind != Effect::Write
                    && !(matches!(loan, BorrowedReceiverSourceV1::DirectMapGet(_)) && effect.kind == Effect::NonLocalControl
                        && shape.statements().iter().any(|row| matches!(row,
                            crate::mir::resolved_semantics::BodyStatementShapeV1::Return { site, .. }
                                if site.node() == effect.site.node())))) { return false; }
            let assignments = shape.assignment_sources();
            let writes: Vec<_> = self.field_write_claims.writes().iter().filter(|write| write.owner() == input.owner()).collect();
            if assignments.len() != writes.len() { return false; }
            assignments.iter().all(|assignment| {
                let Some(ResolvedAssignmentTargetV1::FieldWrite { receiver }) = input.function().assignment_target(assignment.target_site())
                    else { return false; };
                matches!(shape.expression_shape(receiver), Some(Shape::Me { receiver: BodyMeReceiverV1::Lexical(binding), .. })
                    if writes.iter().filter(|write| write.assignment() == assignment && write.receiver() == Some(*binding)).count() == 1)
            })
        }).map_err(|_| freeze("lexical-instance-call/batch-loan"))
    }

    /// Preliminary class evidence that can ground original incoming calls.
    pub(super) fn claim_local_class(
        &self,
        batch: &VerifiedResolvedCallableSemanticBatchV1,
        selected: &VerifiedSelectedCallableBatchMapV1,
        need: &LexicalInstanceCallNeedV1,
        omitted_caller: Option<&CanonicalSameModuleCallableKeyV1>,
    ) -> Result<Option<(Box<str>, Option<Box<BorrowedReceiverSourceV1>>)>, String> {
        batch
            .with_lowering_input(
                need.callee_slot,
                |input| -> Result<Option<(Box<str>, Option<Box<BorrowedReceiverSourceV1>>)>, String> {
                    if input.owner() != need.owner {
                        return Ok(None);
                    }
                    if input.forest().callable_source_ledger(input.owner()).is_ok_and(|ledger| ledger.uncaptured_binding(need.receiver_binding)) {
                        if let Some(source) = self
                            .callable_result_classes
                            .declared_read_source_at_v1(
                                batch,
                                selected,
                                self.field_write_claims,
                                self.parameters,
                                input,
                                &need.receiver_site,
                                self.app_main,
                                omitted_caller,
                            )
                            .map_err(freeze)?
                        {
                            if !self.ordinary_box_names.iter().any(|name| name.as_ref() == source.declared_type()) { return Ok(None); }
                            return Ok(Some((source.declared_type().into(), Some(Box::new(BorrowedReceiverSourceV1::DeclaredRead(source))))));
                        }
                    }
                    if need.rebound {
                        let acquired = input.function().local_result_read(&need.receiver_site, need.receiver_binding)
                            .filter(|origin| input.function().local_value_writes(input.body_shape()).any(|write| {
                                write.binding == need.receiver_binding && write.value == *origin
                            }))
                            .and_then(|origin| self.new_classes.get(&OwnedExprSiteV1::new(need.owner, origin.clone())));
                        return Ok(acquired.map(|class| (class.clone(), None)));
                    }
                    let mut initializers = input
                        .function()
                        .expression_source()
                        .initializers()
                        .filter(|initializer| initializer.binding() == need.receiver_binding);
                    let Some(initializer) = initializers.next() else {
                        return Ok(None);
                    };
                    if initializers.next().is_some() {
                        return Ok(None);
                    }
                    let Some(initializer_site) = initializer.initializer_site() else {
                        return Ok(None);
                    };
                    let class = self.initializer_class(
                        batch,
                        selected,
                        need.callee_slot,
                        need.owner,
                        input,
                        initializer_site,
                        0,
                    )?;
                    Ok(class.filter(|class| self.ordinary_box_names.contains(class))
                        .map(|class| (class, None)))
                },
            )
            .map_err(|_| freeze("lexical-instance-call/batch-loan"))?
    }

    /// Ground a provisional initializer with an original New, Move or call result.
    fn initializer_class(
        &self,
        batch: &VerifiedResolvedCallableSemanticBatchV1,
        selected: &VerifiedSelectedCallableBatchMapV1,
        batch_slot: u32,
        owner: FunctionOwnerIdV1,
        input: crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1<'_>,
        initializer_site: &SourceExprSiteV1,
        depth: u32,
    ) -> Result<Option<Box<str>>, String> {
        // Provenance chains cross functions through caller edges; mutually
        // recursive callables could loop this join forever, so the walk
        // gives up past a bounded depth and simply proves nothing.
        if depth > MAX_PROVENANCE_DEPTH {
            return Ok(None);
        }
        if let Some(class) = self
            .new_classes
            .get(&OwnedExprSiteV1::new(owner, initializer_site.clone()))
        {
            return Ok(Some(class.clone()));
        }
        // A move keeps the original nominal class; it never grants a new Home.
        // Retain this receiver's binding and use the same operand flow as Home.
        if let Some(unary) = input.function().expression_source().moved(initializer_site) {
            use crate::mir::resolved_semantics::{ResolvedAssignmentTargetV1, source_value_flow::SourceValueOriginV1};
            let function = input.function();
            let Some(flow) = function.expression_source().value_flow() else { return Ok(None); };
            let Ok(ledger) = input.forest().callable_source_ledger(owner) else { return Ok(None); };
            let Some(scope) = function.exact_scope_containing(initializer_site.node()) else { return Ok(None); };
            let stable = |binding| {
                let mut rows = function.expression_source().initializers().filter(|row| row.binding() == binding);
                let Some(init) = rows.next() else { return false; };
                binding.owner() == owner && rows.next().is_none() && ledger.uncaptured_binding(binding)
                    && function.declaration_binding(init.declaration_site()) == Some(binding)
                    && init.initializer_site().and_then(|site| function.exact_scope_containing(site.node())) == Some(scope)
                    && !function.assignment_targets().any(|(_, target)|
                        matches!(target, ResolvedAssignmentTargetV1::BindingRebind(actual) if *actual == binding))
            };
            let mut destinations = function.expression_source().initializers()
                .filter(|init| init.initializer_site() == Some(initializer_site));
            let Some(destination) = destinations.next() else { return Ok(None); };
            if destinations.next().is_some() || !stable(destination.binding()) { return Ok(None); }
            let Some(ResolvedLexicalRefV1::Local(source)) = function.variable_ref(unary.operand()) else { return Ok(None); };
            if !stable(source) { return Ok(None); }
            let Some(value) = flow.read(unary.operand(), source) else { return Ok(None); };
            let terminal = flow.alias_terminal_with_read_site(value, |origin| {
                let read = function.expression_source().stored_value_operand(origin);
                let reference = function.variable_ref(read)?;
                matches!(reference, ResolvedLexicalRefV1::Local(binding) if stable(binding))
                    .then(|| (read.clone(), reference))
            }, |origin| self.new_classes.contains_key(&OwnedExprSiteV1::new(owner, origin.clone())));
            return Ok(terminal.and_then(|value| match flow.origin(value) {
                Some(SourceValueOriginV1::Expression(site)) => self.new_classes.get(&OwnedExprSiteV1::new(owner, site.clone())).cloned(),
                _ => None,
            }));
        }
        let Some(shape) = input.body_shape() else {
            return Ok(None);
        };
        match shape.expression_shape(initializer_site) {
            Some(BodyExpressionShapeV1::MethodCall {
                object,
                method,
                arity,
                ..
            }) => {
                let Some(ResolvedLexicalRefV1::Local(receiver_binding)) =
                    input.function().variable_ref(object)
                else {
                    // K10: a qualified static call carries the callee's result
                    // class the same way an instance call does.
                    let Some(call) = input.function().method_call(initializer_site) else {
                        return Ok(None);
                    };
                    let Some(identity) = call.qualified_receiver_identity() else {
                        return Ok(None);
                    };
                    if call.receiver() != crate::mir::resolved_semantics::ResolvedMethodCallReceiverSourceV1::QualifiedUnbound {
                        return Ok(None);
                    }
                    let Some((key, _)) = unique_static_target_v1(
                        selected,
                        identity.source_name(),
                        method.as_ref(),
                        *arity,
                    ) else {
                        return Ok(None);
                    };
                    return Ok(self.callable_result_class(batch, selected, &key).map(|class| class.into()));
                };
                if receiver_binding.owner() != owner {
                    return Ok(None);
                }
                let Some(receiver_class) = self.binding_class(
                    batch,
                    selected,
                    batch_slot,
                    owner,
                    input,
                    receiver_binding,
                    depth,
                )?
                else {
                    return Ok(None);
                };
                let Some((key, _)) = unique_instance_target(
                    selected,
                    receiver_class.as_ref(),
                    method.as_ref(),
                    *arity,
                ) else {
                    return Ok(None);
                };
                Ok(self.callable_result_class(batch, selected, &key).map(|class| class.into()))
            }
            _ => Ok(None),
        }
    }

    /// Class provenance for one lexical binding inside the containing
    /// function: a parameter proven by the universal caller-edge join,
    /// or a local proven by its sole initializer. Rebound bindings and
    /// non-lexical kinds prove nothing.
    fn binding_class(
        &self,
        batch: &VerifiedResolvedCallableSemanticBatchV1,
        selected: &VerifiedSelectedCallableBatchMapV1,
        batch_slot: u32,
        owner: FunctionOwnerIdV1,
        input: crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1<'_>,
        binding: BindingRefV1,
        depth: u32,
    ) -> Result<Option<Box<str>>, String> {
        if binding.owner() != owner
            || input.function().assignment_targets().any(|(_, target)| {
                matches!(
                    target,
                    ResolvedAssignmentTargetV1::BindingRebind(rebound) if *rebound == binding
                )
            })
        {
            return Ok(None);
        }
        let Some(record) = input.function().binding(binding) else {
            return Ok(None);
        };
        match record.kind() {
            BindingKindV1::Parameter { index } => {
                self.parameter_class(batch, selected, batch_slot, index, depth + 1)
            }
            BindingKindV1::Local { .. } => {
                let mut initializers = input
                    .function()
                    .expression_source()
                    .initializers()
                    .filter(|initializer| initializer.binding() == binding);
                let Some(initializer) = initializers.next() else {
                    return Ok(None);
                };
                if initializers.next().is_some() {
                    return Ok(None);
                }
                let Some(initializer_site) = initializer.initializer_site() else {
                    return Ok(None);
                };
                let Some(class) = self.initializer_class(
                    batch,
                    selected,
                    batch_slot,
                    owner,
                    input,
                    initializer_site,
                    depth + 1,
                )?
                else {
                    return Ok(None);
                };
                Ok(self
                    .ordinary_box_names
                    .iter()
                    .any(|name| name.as_ref() == class.as_ref())
                    .then_some(class))
            }
            _ => Ok(None),
        }
    }
}

/// Confirm one original receiver using its closed SUM and any independent loan.
pub(super) fn resolve_sum_receiver_v1(
    need: &LexicalInstanceCallNeedV1,
    source: &super::borrowed_formal_source::OriginalReceiverSumsV1<'_>,
    map_gets: &super::borrowed_formal_source::OriginalMapGetLoansV1,
    provenance: &LexicalReceiverClassSourceV1<'_>,
    batch: &VerifiedResolvedCallableSemanticBatchV1,
    selected: &VerifiedSelectedCallableBatchMapV1,
    omitted_caller: Option<&CanonicalSameModuleCallableKeyV1>,
    prepared: &[Result<Option<super::source::PreparedSourceCallNeedV1>, String>],
    provisional: Option<&super::source::LexicalInstanceCallSourceTargetV1>,
) -> Result<Option<super::source::LexicalInstanceCallSourceTargetV1>, String> {
    use crate::mir::callable_parameter_contract::CallableParameterContractKindV1;
    use super::source::LexicalInstanceCallSourceTargetV1;

    let formal = need.parameter_index;
    if need.rebound && formal.is_some() {
        return Ok(None);
    }
    let proven = batch.with_lowering_input(need.callee_slot, |input| {
        if input.owner() != need.owner {
            return Ok(None);
        }
        let Some((class, nullable)) = source.lexical_receiver_class_v1(
            input, &need.receiver_site, need.receiver_binding, formal.is_some(),
        ) else { return Ok(None); };
        if !provenance.ordinary_box_names.contains(&class) {
            return Ok(None);
        }
        if !nullable {
            return Ok(Some((class, None)));
        }
        if let Some(ordinal) = formal {
            let mut declarations = provenance.parameters.for_batch_slot(need.callee_slot);
            let declared = declarations.next().filter(|row|
                row.owner == need.owner && declarations.next().is_none())
                .and_then(|row| row.parameters.get(ordinal as usize))
                .is_some_and(|parameter| parameter.ordinal == ordinal
                    && parameter.binding == need.receiver_binding
                    && matches!(&parameter.kind, CallableParameterContractKindV1::DeclaredObject(name)
                        if name == &class));
            return Ok(declared.then_some((class, None)));
        }
        let loan = provenance.borrowed_sum_receiver_v1(
            input, need, &class, batch, selected, omitted_caller, prepared, provisional, map_gets,
        )?;
        Ok::<_, String>(loan.map(|loan| (class, Some(Box::new(loan)))))
    }).map_err(|_| freeze("lexical-instance-call/batch-loan"))??;
    let Some((class, borrowed_receiver_source)) = proven else {
        return Ok(None);
    };
    let Some((target, target_batch_slot)) =
        unique_instance_target(selected, &class, &need.selector, need.arity)
    else {
        return Ok(None);
    };
    if let Some(loan) = &borrowed_receiver_source {
        if !provenance.borrowed_receiver_interval_v1(batch, need, target_batch_slot, loan)? {
            return Ok(None);
        }
    }
    if let Some(row) = provisional.filter(|row| row.target() == &target
        && row.borrowed_receiver_source == borrowed_receiver_source) {
        return Ok(Some(row.clone()));
    }
    let Some(callee_owner) = batch.declarations()
        .find(|declaration| declaration.batch_slot() == target_batch_slot)
        .map(|declaration| declaration.owner()) else {
            return Ok(None);
        };
    Ok(Some(LexicalInstanceCallSourceTargetV1 {
        call_site: OwnedExprSiteV1::new(need.owner, need.call_site.clone()),
        receiver_site: need.receiver_site.clone(),
        receiver: LexicalInstanceCallReceiverV1::Lexical(need.receiver_binding),
        target,
        target_batch_slot,
        callee_owner,
        argument_sites: need.argument_sites.clone(),
        owning_object_input: None,
        borrowed_receiver_source,
        result_requirement: LexicalCallSourceResultRequirementV1::ExistingBorrowedResult,
    }))
}

impl LexicalReceiverClassSourceV1<'_> {
    /// A matching typed acquisition proves how to use the selected receiver.
    /// Its payload is checked against the closed SUM after nominal selection.
    fn borrowed_sum_receiver_v1(
        &self,
        input: crate::mir::compiler::function_input::ResolvedFunctionLoweringInputV1<'_>,
        need: &LexicalInstanceCallNeedV1,
        class: &str,
        batch: &VerifiedResolvedCallableSemanticBatchV1,
        selected: &VerifiedSelectedCallableBatchMapV1,
        omitted_caller: Option<&CanonicalSameModuleCallableKeyV1>,
        prepared: &[Result<Option<super::source::PreparedSourceCallNeedV1>, String>],
        provisional: Option<&super::source::LexicalInstanceCallSourceTargetV1>,
        map_gets: &super::borrowed_formal_source::OriginalMapGetLoansV1,
    ) -> Result<Option<BorrowedReceiverSourceV1>, String> {
        use crate::mir::resolved_semantics::source_value_flow::SourceValueOriginV1;
        if let Some(read) = provisional.and_then(|row| row.declared_read_receiver_v1()) {
            return Ok((read.declared_type() == class && read.binding() == need.receiver_binding
                && read.read().site() == &need.receiver_site && read.corroborates_v1(input))
                .then(|| BorrowedReceiverSourceV1::DeclaredRead(read.clone())));
        }
        if let Some(read) = self.callable_result_classes.declared_read_source_at_v1(
            batch, selected, self.field_write_claims, self.parameters, input,
            &need.receiver_site, self.app_main, omitted_caller,
        ).map_err(freeze)? {
            return Ok((read.declared_type() == class && read.binding() == need.receiver_binding
                && read.read().site() == &need.receiver_site && read.corroborates_v1(input))
                .then(|| BorrowedReceiverSourceV1::DeclaredRead(read)));
        }
        let Some(flow) = input.function().expression_source().value_flow() else { return Ok(None); };
        let Some(SourceValueOriginV1::Expression(site)) = flow.read(&need.receiver_site, need.receiver_binding)
            .and_then(|value| flow.origin(value)) else { return Ok(None); };
        let Some(original) = input.function().method_call(site) else { return Ok(None); };
        let at = OwnedExprSiteV1::new(input.owner(), site.clone());
        if let Some(source) = map_gets.borrow().get(&at).cloned().transpose()?.flatten() {
            if source.payload_source_v1().payload_class_v1() != class {
                return Ok(None);
            }
            return Ok(DirectMapReceiverSourceV1::issue(input, need.receiver_binding, source)
                .map(BorrowedReceiverSourceV1::DirectMapGet));
        }
        if omitted_caller.is_some() || need.rebound {
            return Ok(None);
        }
        let mut candidates = prepared.iter().filter_map(|row| row.as_ref().ok()?.as_ref())
            .filter_map(|row| {
                let reference = row.reference();
                if reference.call_site != at || !reference.matches_original_call_v1(input, original) {
                    return None;
                }
                let loan = row.result_requirement().borrowed_nullable_local_source()?;
                (loan.destination() == need.receiver_binding
                    && loan.map_slot_class_for_original_call_v1(&reference) == Some(class)).then_some(loan)
            });
        let source = candidates.next();
        if candidates.next().is_some() {
            return Err(freeze("borrowed-formal/duplicate-source-call"));
        }
        Ok(source.cloned().map(BorrowedReceiverSourceV1::OrdinaryCall))
    }
}
