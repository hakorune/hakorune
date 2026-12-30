//! One source Append owns its candidate packet and physical transfer/fault paths.
use super::super::physical_boundary::FinishedBindings;
use super::*;
use crate::mir::builder::ExactLexicalReadV1;
use crate::mir::instruction::OwnedArrayInvokeOperation as Array;
use crate::mir::normal_callable_semantic_package::CallValidationContextV1;
use crate::mir::normal_callable_semantic_package::OwnedArrayAppendSourceLoanV1;
use std::rc::Rc;
type Binding = (BasicBlockId, MirInstruction);

#[derive(Debug)]
pub(crate) enum OwnedArrayAppendCandidateV1 {
    Null(Binding),
    /// A fresh child literal; this is its allocation Invoke.
    Fresh(Binding),
    RetainedMap { read: ExactLexicalReadV1, copy: Binding, retain: Binding },
    Call(Rc<EmittedLexicalCallProjectionV1>),
    ValueExpression(
        Box<
            ExpressionEmissionV1<
                Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1>,
            >,
        >,
    ),
}
#[derive(Debug)]
pub(crate) struct EmittedOwnedArrayAppendV1 {
    source: OwnedArrayAppendSourceLoanV1,
    receiver: Rc<ExactLexicalReadV1>,
    candidate: OwnedArrayAppendCandidateV1,
    invoke: Binding,
    continuation: Binding,
    original: Vec<Binding>,
    /// A Set or Insert's index, evaluated before the value.
    index: Option<Box<ExpressionEmissionV1<Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1>>>>,
    index_check: Option<[Binding; 2]>,
}
impl EmittedOwnedArrayAppendV1 {
    pub(crate) fn source(&self) -> &OwnedArrayAppendSourceLoanV1 {
        &self.source
    }
    pub(crate) fn invoke_binding(&self) -> &Binding {
        &self.invoke
    }
    pub(crate) fn normal_continuation_binding(&self) -> &Binding {
        &self.continuation
    }
    pub(crate) fn check_raw_v1(
        &self,
        ledger: &OrdinaryNewClaimLedgerV1,
        function: &MirFunction,
    ) -> Result<(), String> {
        self.check_raw_in_context_v1(CallValidationContextV1::Lowering(ledger), function)
    }
    pub(super) fn check_raw_in_context_v1(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
    ) -> Result<(), String> {
        self.validate_paths_in_context_mode(context, function, None, true)
    }
    pub(crate) fn candidate_packet(&self) -> Option<&EmittedLexicalCallProjectionV1> {
        match &self.candidate {
            OwnedArrayAppendCandidateV1::Call(packet) => Some(packet),
            _ => None,
        }
    }
    pub(crate) fn candidate_entry_binding(&self) -> &Binding {
        match &self.candidate {
            OwnedArrayAppendCandidateV1::Null(binding)
            | OwnedArrayAppendCandidateV1::Fresh(binding) => binding,
            OwnedArrayAppendCandidateV1::RetainedMap { copy, .. } => copy,
            OwnedArrayAppendCandidateV1::Call(packet) => packet.invoke_binding(),
            OwnedArrayAppendCandidateV1::ValueExpression(packet) => {
                packet.entry.as_ref().expect("checked value append entry")
            }
        }
    }
    pub(crate) fn new(
        source: OwnedArrayAppendSourceLoanV1,
        receiver: ExactLexicalReadV1,
        candidate: OwnedArrayAppendCandidateV1,
        invoke: Binding,
        continuation: Binding,
        original: Vec<Binding>,
        ledger: &OrdinaryNewClaimLedgerV1,
        function: &MirFunction,
    ) -> Result<Self, String> {
        let packet = Self {
            source,
            receiver: Rc::new(receiver),
            candidate,
            invoke,
            continuation,
            original,
            index: None,
            index_check: None,
        };
        packet.check_raw_v1(ledger, function)?;
        Ok(packet)
    }
    pub(in crate::mir) fn new_value(
        source: OwnedArrayAppendSourceLoanV1,
        receiver: Rc<ExactLexicalReadV1>,
        body: crate::mir::builder::EmittedExpressionBodyV1,
        invoke: Binding,
        continuation: Binding,
        ledger: &OrdinaryNewClaimLedgerV1,
        function: &MirFunction,
        index: Option<(
            crate::mir::builder::EmittedExpressionBodyV1,
            (Option<Binding>, Option<Binding>),
            Option<[Binding; 2]>,
        )>,
    ) -> Result<Self, String> {
        let frame = Rc::clone(
            source
                .value_evaluation_v1()
                .ok_or_else(|| freeze("array-append/text-source"))?,
        );
        // The index's bindings come first: it is evaluated before the value.
        let mut original = Vec::new();
        let (index, index_check) = match (index, source.index_evaluation_v1()) {
            (Some((body, end, check)), Some(contract)) => {
                original.extend(super::ExpressionReferenceReadV1::without_borrowed_phis_v2(
                    body.bindings.clone(),
                    body.reference_reads.values(),
                )?);
                (Some(Box::new(ExpressionEmissionV1::from_body(Rc::clone(contract), body, end.0, end.1))), check)
            }
            (None, None) => (None, None),
            _ => return Err(freeze("array-write/index-source")),
        };
        for row in super::ExpressionReferenceReadV1::without_borrowed_phis_v2(
            body.bindings.clone(),
            body.reference_reads.values(),
        )? {
            if !original.contains(&row) {
                original.push(row);
            }
        }
        let candidate = Box::new(ExpressionEmissionV1::from_body(
            frame,
            body,
            Some(invoke.clone()),
            Some(continuation.clone()),
        ));
        let packet = Self {
            source,
            receiver,
            invoke,
            continuation,
            original,
            candidate: OwnedArrayAppendCandidateV1::ValueExpression(candidate),
            index,
            index_check,
        };
        packet.check_raw_v1(ledger, function)?;
        Ok(packet)
    }

    pub(crate) fn text_marker_v1(
        &self,
        requirement: &crate::mir::resolved_semantics::NamedArrayConstructionRequirementV1,
        receiver: &Rc<ExactLexicalReadV1>,
        allocation: ValueId,
    ) -> Result<crate::mir::named_array_obligation::NamedArrayWriteMarkerV1, String> {
        if !Rc::ptr_eq(receiver, &self.receiver)
            || requirement.owner() != self.source.site().owner()
            || requirement.call() != self.source.site().site()
            || requirement.argument() != self.source.candidate().site()
            || requirement.binding() != self.source.holder()
            || self.source.observed_holder_v1().is_none_or(|source|
                source.construction_site() != requirement.construction())
        {
            return Err(freeze("array-append/text-marker-source"));
        }
        if !matches!(&self.invoke.1, MirInstruction::Invoke {
            operation: InvokeOperation::ArrayElementWrite {
                kind: crate::mir::ArrayElementWriteKind::Push,
                producer: crate::mir::ArrayWriteProducerKind::MethodCall,
                index: None, ..
            }, ..
        }) {
            return Err(freeze("array-append/text-invoke-missing"));
        }
        use crate::mir::named_array_obligation::{NamedArrayAllocationRefV1, NamedArrayWriteMarkerV1};
        let marker = NamedArrayWriteMarkerV1::from_text_invoke(
            self.source.site().owner(), NamedArrayAllocationRefV1::LocalValue(allocation), &self.invoke.1,
        ).ok_or_else(|| freeze("array-append/text-invoke-missing"))?;
        if marker.receiver != allocation {
            return Err(freeze("array-append/text-marker-receiver"));
        }
        Ok(marker)
    }

    pub(crate) fn validate_text_marker_v1(
        &self,
        function: &MirFunction,
        marker: &crate::mir::named_array_obligation::NamedArrayWriteMarkerV1,
    ) -> Result<(), String> {
        if self.source.value_evaluation_v1().is_none()
            || marker.owner != self.source.site().owner()
            || marker.allocation
                != crate::mir::named_array_obligation::NamedArrayAllocationRefV1::LocalValue(
                    marker.receiver,
                )
        {
            return Err(freeze("array-append/text-marker-source"));
        }
        marker.validate_checked_invoke(function, &self.invoke.1, self.source.site().owner(), [
            "array-append/text-invoke-missing",
            "array-append/text-marker-drift",
            "array-append/text-marker-operation",
            "array-append/text-marker-operation",
            "array-append/text-marker-cardinality",
        ], freeze)
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn expressions_v1(
        &self,
    ) -> impl Iterator<Item = &ExpressionEmissionV1<Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionEvaluationV1>>> {
        let value = match &self.candidate {
            OwnedArrayAppendCandidateV1::ValueExpression(packet) => Some(packet.as_ref()),
            _ => None,
        };
        self.index.as_deref().into_iter().chain(value)
    }

    pub(crate) fn original_bindings_v1(&self) -> &[Binding] {
        &self.original
    }

    /// The LiteralAppends which fill a fresh child of this Push.
    pub(in crate::mir) fn child_literal_appends_v1(&self) -> impl Iterator<Item = &Binding> {
        let fresh = matches!(self.candidate, OwnedArrayAppendCandidateV1::Fresh(_));
        self.original.iter().filter(move |(_, row)| fresh && matches!(row, MirInstruction::Invoke {
            operation: InvokeOperation::ArrayElementWrite {
                kind: crate::mir::ArrayElementWriteKind::LiteralAppend, .. }, ..
        }))
    }

    pub(super) fn validate_recorded(
        &self,
        bindings: &[Binding],
        projection: Option<&FinishedBindings>,
    ) -> Result<(), String> {
        for original in &self.original {
            let mapped = match projection {
                Some(projection) => projection.binding(original.0, &original.1)?,
                None => Some(original.clone()),
            };
            if let Some(mapped) = mapped {
                if bindings.iter().filter(|row| **row == mapped).count() != 1 {
                    return Err(freeze("array-append/recorded-binding-drift"));
                }
            }
        }
        Ok(())
    }

    pub(super) fn validate_paths_in_context(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        projection: Option<&FinishedBindings>,
    ) -> Result<(), String> {
        self.validate_paths_in_context_mode(context, function, projection, false)
    }

    fn validate_paths_in_context_mode(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        projection: Option<&FinishedBindings>,
        allow_unreachable_source_order: bool,
    ) -> Result<(), String> {
        let ledger = context.ledger();
        let source = &self.source;
        let owner = source.site().owner();
        let array = ledger.live_owned_array_append_value_v1(source)?;
        if self
            .receiver
            .value_for(owner, source.receiver().node(), source.holder())
            .map_err(|issue| issue.to_string())?
            != array
        {
            return Err(freeze("array-append/receiver-drift"));
        }
        for (block, instruction) in &self.original {
            if !super::super::physical_boundary::check_binding(
                function,
                projection,
                *block,
                instruction,
            )? {
                return Err(freeze("array-append/physical-binding-drift"));
            }
        }
        let map = |original: &Binding| -> Result<Binding, String> {
            match projection {
                Some(projection) => projection.required_binding(&original, || freeze("array-append/producer-removed")),
                None => Ok(original.clone()),
            }
        };
        let invoke = map(&self.invoke)?;
        let continuation = match projection {
            Some(projection) => projection.binding(self.continuation.0, &self.continuation.1)?,
            None => Some(self.continuation.clone()),
        };
        let MirInstruction::Invoke {
            operation,
            fault_frame,
            normal_landing,
            fault_landing,
        } = &invoke.1
        else {
            return Err(freeze("array-append/invoke-missing"));
        };
        if let OwnedArrayAppendCandidateV1::ValueExpression(packet) = &self.candidate {
            use crate::mir::instruction::{ArrayElementWriteValueV1 as Value, StringInvokeOperand as Operand};
            let InvokeOperation::ArrayElementWrite { kind, producer, receiver, index, value, .. } = operation else {
                return Err(freeze("array-append/value-operation-drift"));
            };
            // The original row issued the write surface.
            if (*kind, *producer) != source.write_surface_v1() {
                return Err(freeze("array-append/value-operation-drift"));
            }
            match (&self.index, index) {
                (None, None) if source.index_evaluation_v1().is_none() => {}
                (Some(argument), Some(index)) => {
                    let same_source = source.index_evaluation_v1()
                        .is_some_and(|contract| Rc::ptr_eq(contract, &argument.contract));
                    if !same_source {
                        return Err(freeze("array-write/index-source"));
                    }
                    let expression = argument.expression();
                    expression.validate_effective_root_v1(*index, false, false, self.index_check.as_ref())?;
                    let covered = expression.validate_continuation_v1(
                        context,
                        function,
                        projection,
                        &argument.terminal,
                        &argument.continuation,
                        ExpressionContinuationPolicyV1 {
                            entry: Some(&argument.entry),
                            purpose_acquisition: self.index_check.as_ref(),
                            ..Default::default()
                        },
                    )?;
                    if projection.is_none() {
                        argument.validate_binding_write_scope_v1(
                            context, function, &covered, self.index_check.as_ref(), None,
                        )?;
                    }
                    let mut ordered_index = expression.ordered_bindings_in_context(context)?;
                    ordered_index.extend(self.index_check.iter().flatten().cloned());
                    ordered_index.extend(argument.terminal.iter().cloned());
                    ordered_index.extend(argument.continuation.iter().cloned());
                    let ordered_value = packet.expression().ordered_bindings_in_context(context)?;
                    let exact = |binding: &Binding| match projection {
                        Some(projection) => projection.binding(binding.0, &binding.1),
                        None => Ok(Some(binding.clone())),
                    };
                    let last_index = ordered_index.iter().rev().find_map(|row| exact(row).transpose()).transpose()?;
                    let first_value = ordered_value.iter().chain([&self.invoke])
                        .find_map(|row| exact(row).transpose()).transpose()?;
                    if let (Some(index), Some(value)) = (last_index, first_value) {
                        require_before(function, &index, &value, None)?;
                    }
                }
                _ => return Err(freeze("array-write/index-source")),
            }
            let evaluated = packet.values.first().and_then(Option::as_ref)
                .ok_or_else(|| freeze("array-append/value-result-missing"))?;
            use crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1 as Class;
            use crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1 as Leaf;
            let carrier = |operand| packet.contract.borrowed_carrier_operand_v1(0, operand);
            let borrowed = source.borrows_value_carrier_v1();
            let agrees = match (value, packet.contract.root_class()) {
                (Value::Bool(expected), Leaf::Value(Class::Bool)) => matches!(evaluated,
                    EvaluatedExpressionValueV1::Bool(actual)
                    | EvaluatedExpressionValueV1::Operand(Operand::NormalInteger(actual)) if actual == expected),
                (Value::Null(expected), Leaf::Value(Class::Null)) =>
                    // Every `null` is the same value. A Local's stored one is a
                    // copy that finishing may drop; what is written is a constant.
                    matches!(evaluated, EvaluatedExpressionValueV1::Null(_))
                        && crate::mir::value_origin::is_null_constant_v1(function, *expected),
                (Value::F64(expected), Leaf::Value(Class::F64)) =>
                    matches!(evaluated, EvaluatedExpressionValueV1::Float(actual) if actual == expected),
                (Value::DynamicCarrier(expected), Leaf::Value(Class::Dynamic)) if borrowed =>
                    matches!(carrier(evaluated.as_operand()?), Operand::DynamicCarrier(actual) if actual == *expected),
                (Value::Scalar(expected), Leaf::Value(Class::I64)) if !borrowed =>
                    matches!(carrier(evaluated.as_operand()?), Operand::NormalInteger(actual) if actual == *expected),
                (Value::Text(expected), Leaf::Value(Class::String)) if !borrowed =>
                    expected.is_text() && *expected == carrier(evaluated.as_operand()?),
                _ => false,
            };
            if source.value_evaluation_v1().is_none_or(|exact| !Rc::ptr_eq(exact, &packet.contract))
                || *receiver != array || !agrees
            {
                return Err(freeze("array-append/value-source-drift"));
            }
            let expression = packet.expression();
            let covered = expression.validate_continuation_v1(
                context,
                function,
                projection,
                &packet.terminal,
                &packet.continuation,
                ExpressionContinuationPolicyV1::default(),
            )?;
            if projection.is_none() {
                packet.validate_binding_write_scope_v1(context, function, &covered, None, None)?;
            }
            return Ok(());
        }
        let (observed, candidate) = match operation {
            InvokeOperation::OwnedArray(Array::Append { array, descriptor, candidate })
                if source.descriptor() == Some(*descriptor) => (*array, *candidate),
            _ => return Err(freeze("array-append/profile-drift")),
        };
        let continuation_block = projection.map_or(Some(self.continuation.0), |p| {
            p.destination(self.continuation.0)
        });
        if observed != array
            || Some(*normal_landing) != continuation_block
            || normal_landing == fault_landing
            || !matches!(
                self.continuation.1,
                MirInstruction::Jump {
                    edge_args: None,
                    ..
                }
            )
        {
            return Err(freeze("array-append/transfer-drift"));
        }
        let homes = ledger.owned_array_append_unwind_v1(source)?;
        let fault_exit = BodyFaultPath::projected(ledger, function, owner, projection)?;
        let cancellation = match &self.candidate {
            OwnedArrayAppendCandidateV1::ValueExpression(_) => unreachable!("checked value append"),
            OwnedArrayAppendCandidateV1::Fresh(original) => {
                use crate::mir::normal_callable_semantic_package::release_array_first_v1;
                let entry = map(original)?;
                let literal = source.child_literal_v1().ok_or_else(|| freeze("array-append/child-source"))?;
                let inventory = match projection {
                    Some(projection) => projection.bindings(&self.original)?,
                    None => self.original.clone(),
                };
                super::super::owned_array::fresh_array::check_fresh(
                    function, &inventory, *fault_frame, literal, candidate, &homes, projection.is_some(), &fault_exit,
                )?;
                require_before(
                    function,
                    &entry,
                    &invoke,
                    allow_unreachable_source_order.then_some(self.original.as_slice()),
                )?;
                release_array_first_v1(candidate, &[])
            }
            OwnedArrayAppendCandidateV1::Null(original) => {
                let null = map(original)?;
                if !source.null_candidate()
                    || !matches!(null.1, MirInstruction::Const {
                    dst, value: crate::mir::ConstValue::Null } if dst == candidate)
                {
                    return Err(freeze("array-append/null-source-drift"));
                }
                require_before(
                    function,
                    &null,
                    &invoke,
                    allow_unreachable_source_order.then_some(self.original.as_slice()),
                )?;
                Vec::new()
            }
            OwnedArrayAppendCandidateV1::RetainedMap { read, copy, retain } => {
                use crate::mir::instruction::{CountedBoxInvokeOperation as Counted, CountedBoxTargetV1};
                let support = source.counted_support_v1().ok_or_else(|| freeze("array-append/share-source"))?;
                let read_value = read.value_for(owner, source.candidate().site().node(), support.binding())
                    .map_err(|issue| issue.to_string())?;
                if !matches!(copy.1, MirInstruction::Copy { src, .. } if src == read_value) {
                    return Err(freeze("array-append/share-copy-drift"));
                }
                let copy = map(copy)?;
                let retain = map(retain)?;
                let MirInstruction::Invoke {
                    operation: InvokeOperation::CountedBox(Counted::Retain {
                        object: CountedBoxTargetV1::Map, value, nullable: false,
                    }),
                    fault_frame: retain_frame, normal_landing: retain_normal, fault_landing: retain_fault,
                } = retain.1 else {
                    return Err(freeze("array-append/share-retain-drift"));
                };
                if ledger.map_value_at_home_v1(support) != Some(read_value) || value != candidate
                    || retain_frame != *fault_frame || retain_normal != invoke.0
                    || !matches!(copy.1, MirInstruction::Copy { dst, .. } if dst == value)
                {
                    return Err(freeze("array-append/share-transfer-drift"));
                }
                require_before(function, &copy, &retain, allow_unreachable_source_order.then_some(self.original.as_slice()))?;
                super::super::root_cleanup_graph::ordered_paths::pending_operations(
                    function, retain_fault, &homes, Some(retain_frame),
                    &fault_exit.from_invoke(retain.0),
                )?;
                vec![InvokeOperation::CountedBox(Counted::release_share(
                    CountedBoxTargetV1::Map, candidate, false,
                )).into()]
            }
            OwnedArrayAppendCandidateV1::Call(packet) => {
                let row = packet.original_row()?;
                source.check_candidate_v1(row)?;
                let original = ledger.borrowed_object_call_packet_v1(row)?;
                if packet.value_in_context_v1(owner, original.arguments(), context)? != candidate {
                    return Err(freeze("array-append/candidate-normal-value"));
                }
                let inventory = match projection {
                    Some(projection) => projection.bindings(&self.original)?,
                    None => self.original.clone(),
                };
                packet.validate_recorded_projected(&inventory, projection)?;
                let argument_source = crate::mir::normal_callable_semantic_package::ExpressionCallArgumentSourceV1::for_owned_array_candidate_v1(
                    ledger, source, row)?;
                packet.validate_expression_arguments_at_source_v1(
                    context,
                    function,
                    projection,
                    &inventory,
                    projection,
                    None,
                    Some(argument_source),
                    &original.cancellation_operations_v1(candidate),
                )?;
                let call = map(packet.invoke_binding())?;
                let normal = map(packet.outer_bindings()?.1)?;
                let MirInstruction::Invoke {
                    operation: InvokeOperation::Call { result, .. },
                    fault_frame: call_frame,
                    normal_landing: call_normal,
                    fault_landing: call_fault,
                } = call.1
                else {
                    return Err(freeze("array-append/candidate-call-missing"));
                };
                if call_frame != *fault_frame
                    || result != original.result()
                    || !matches!(normal.1, MirInstruction::InvokeNormalResult { invoke_block, dst }
                        if invoke_block == call.0 && normal.0 == call_normal && dst == candidate)
                {
                    return Err(freeze("array-append/candidate-normal-link"));
                }
                let fault_operations: Vec<_> = packet
                    .deferred_argument_ends_v1(context)?
                    .into_iter()
                    .map(HomeCleanupActionV1::from)
                    .chain(homes.iter().cloned())
                    .collect();
                super::super::root_cleanup_graph::ordered_paths::pending_operations(
                    function,
                    call_fault,
                    &fault_operations,
                    Some(call_frame),
                    &fault_exit.from_invoke(call.0),
                )?;
                require_before(
                    function,
                    &map(packet.argument_completion_binding_v1()?)?,
                    &invoke,
                    allow_unreachable_source_order.then_some(self.original.as_slice()),
                )?;
                original.cancellation_operations_v1(candidate)
            }
        };
        let unwind: Vec<_> = cancellation.into_iter().chain(homes).collect();
        super::super::root_cleanup_graph::ordered_paths::pending_operations(
            function,
            *fault_landing,
            &unwind,
            Some(*fault_frame),
            &fault_exit.from_invoke(invoke.0),
        )?;
        if let Some(continuation) = continuation {
            require_before(
                function,
                &invoke,
                &continuation,
                allow_unreachable_source_order.then_some(self.original.as_slice()),
            )?;
        }
        Ok(())
    }
}
fn require_before(
    function: &MirFunction,
    producer: &Binding,
    consumer: &Binding,
    unreachable_source_order: Option<&[Binding]>,
) -> Result<(), String> {
    let locate = |binding: &Binding| -> Result<usize, String> {
        let block = function
            .blocks
            .get(&binding.0)
            .ok_or_else(|| freeze("array-append/block-missing"))?;
        let position = crate::mir::verification::utils::unique_instruction_position(
            block.all_instructions(),
            &binding.1,
            || freeze("array-append/producer-missing"),
            || freeze("array-append/producer-duplicate"),
        )?;
        Ok(position)
    };
    let (before, after) = (locate(producer)?, locate(consumer)?);
    let dom = crate::mir::function::cfg::compute_dominators(function);
    let producer_reachable = dom.is_reachable(producer.0);
    let consumer_reachable = dom.is_reachable(consumer.0);
    if producer_reachable && consumer_reachable {
        if !dom.dominates(producer.0, consumer.0) || (producer.0 == consumer.0 && before >= after) {
            return Err(freeze("array-append/evaluation-order"));
        }
        return Ok(());
    }
    if !producer_reachable && !consumer_reachable {
        if let Some(inventory) = unreachable_source_order {
            let source_position = |needle: &Binding| -> Result<usize, String> {
                let mut rows = inventory
                    .iter()
                    .enumerate()
                    .filter(|(_, row)| *row == needle);
                let (position, _) = rows
                    .next()
                    .ok_or_else(|| freeze("array-append/evaluation-order"))?;
                if rows.next().is_some() {
                    return Err(freeze("array-append/evaluation-order"));
                }
                Ok(position)
            };
            if source_position(producer)? < source_position(consumer)? {
                return Ok(());
            }
        }
    }
    Err(freeze("array-append/evaluation-order"))
}
impl OrdinaryNewClaimLedgerV1 {
    pub(crate) fn record_owned_array_append_bindings_v1(
        &self,
        packet: Rc<EmittedOwnedArrayAppendV1>,
        bindings: Vec<Binding>,
    ) -> Result<(), String> {
        self.prepare_local_call_binding_group(
            packet.source().site().owner(),
            RootLifecyclePrefixBindingGroupV1::new_append(packet, bindings)?,
        )?
        .commit()
    }
}

impl EmittedOwnedArrayAppendV1 {
    pub(in crate::mir) fn visit_i64_origins_v1(
        &self,
        visit: &mut crate::mir::normal_callable_semantic_package::I64OriginVisitorV1<'_>,
    ) -> Result<(), String> {
        match &self.candidate {
            OwnedArrayAppendCandidateV1::Null(_) | OwnedArrayAppendCandidateV1::Fresh(_)
            | OwnedArrayAppendCandidateV1::RetainedMap { .. } => Ok(()),
            OwnedArrayAppendCandidateV1::ValueExpression(packet) => {
                if let Some(index) = &self.index {
                    index.expression().visit_i64_origins_v1(visit)?;
                }
                packet.expression().visit_i64_origins_v1(visit)
            }
            OwnedArrayAppendCandidateV1::Call(packet) => packet.visit_i64_origins_v1(visit),
        }
    }
}
