//! Independent original source/loan to actual producer correspondence.
use super::*;
use crate::mir::normal_callable_semantic_package::CallValidationContextV1;
use crate::mir::normal_callable_semantic_package::EvaluatedExpressionValueV1;
use crate::mir::resolved_semantics::SourceExprSiteV1;
use super::super::expression_projection::{original_const_matches_v1, original_scalar_copy_matches_v1};
use crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1 as Node;

pub(super) fn condition_call_packets(
    nodes: &[BoolConditionNodeProjectionV1],
) -> impl Iterator<Item = &EmittedLexicalCallProjectionV1> {
    nodes.iter().flat_map(|node| {
        match &node.proof {
            BoolConditionValueProofV1::Call { packet, .. } => std::slice::from_ref(packet),
            BoolConditionValueProofV1::ScalarInvocation { calls, .. } => calls.as_ref(),
            _ => &[],
        }.iter().map(Rc::as_ref)
    })
}

pub(super) fn condition_dynamic_call_packets(
    nodes: &[BoolConditionNodeProjectionV1],
) -> impl Iterator<Item = &crate::mir::normal_callable_semantic_package::EmittedDynamicInvocationCallProjectionV1> {
    nodes.iter().flat_map(|node| match &node.proof {
        BoolConditionValueProofV1::ScalarInvocation { dynamic_calls, .. } => dynamic_calls.as_ref(),
        _ => &[],
    }).map(Rc::as_ref)
}

/// Borrow only indexed LoopHeader Phi writers reached through this condition's
/// exact scalar source reads. Rebind/initializer reads keep their own emitted
/// reference packets, so this walk follows source ownership instead of MIR
/// operands.
pub(in crate::mir) fn borrowed_source_loop_phi_relations_v2(
    frame: &crate::mir::resolved_semantics::home_new_prefix::CheckedBoolConditionFrameV1,
    nodes: &[BoolConditionNodeProjectionV1],
    context: crate::mir::normal_callable_semantic_package::CallValidationContextV1<'_>,
    expected_product: Option<
        &Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopProductV2>,
    >,
) -> Result<Vec<Rc<LocalSsaPhysicalRelationV1>>, String> {
    use crate::mir::normal_callable_semantic_package::CallValidationContextV1;
    use crate::mir::resolved_semantics::home_new_prefix::{
        CheckedExpressionEvaluationV1, CheckedExpressionReferenceV1 as Reference,
        CurrentScalarProducerV1 as Producer,
    };
    use BoolConditionValueProofV1 as Proof;

    fn collect<'a>(
        evaluation: &CheckedExpressionEvaluationV1,
        read_for: &(dyn Fn(usize) -> Option<&'a ExpressionReferenceReadV1> + 'a),
        context: CallValidationContextV1<'_>,
        relations: &mut Vec<Rc<LocalSsaPhysicalRelationV1>>,
    ) -> Result<(), String> {
        for (&node, reference) in evaluation.references() {
            let Reference::Scalar(scalar) = reference else {
                continue;
            };
            let Some(source) = scalar.original_read() else {
                continue;
            };
            match source.producer() {
                Producer::LoopHeader(_) => {
                    let product = context.source_loop_point_product_v2(source.producer())?;
                    if !product.contains_source_node_v2(evaluation.source().owner(), source.read().node()) {
                        return Err(freeze("bool-condition/loop-header-source-scope"));
                    }
                    let read = read_for(node)
                        .ok_or_else(|| freeze("bool-condition/loop-header-read-missing"))?;
                    let (site, binding, _) = read.exact_read_v1().source_value();
                    if site.owner() != evaluation.source().owner()
                        || site.site() != source.read()
                        || binding != source.binding()
                    {
                        return Err(freeze("bool-condition/loop-header-read-source"));
                    }
                    let point = read
                        .exact_read_v1()
                        .loan_scalar_join_v1(source.producer())?;
                    point.relation().identity_phi_binding_v1()?;
                    if !relations
                        .iter()
                        .any(|relation| Rc::ptr_eq(relation, point.relation()))
                    {
                        relations.push(Rc::clone(point.relation()));
                    }
                }
                Producer::BindingRebind(rebind) => {
                    context.with_original_rebind_v1(rebind, |packet| {
                        collect(
                            rebind.evaluation(),
                            &|node| packet.reference_read_v1(node),
                            context,
                            relations,
                        )
                    })?;
                }
                Producer::Initializer(initializer) => {
                    context.with_original_initializer_v1(initializer, |packet| {
                        collect(
                            initializer.evaluation(),
                            &|node| packet.reference_read_v1(node),
                            context,
                            relations,
                        )
                    })?;
                }
                Producer::SignedEntry(_)
                | Producer::CheckedInteger(_)
                | Producer::Integer { .. } | Producer::Bool { .. }
                | Producer::Operation(_)
                | Producer::Call(_)
                | Producer::ExternalScalar { .. }
                | Producer::FieldRead(_)
                | Producer::BranchNormal(_)
                | Producer::LoopAfter { .. } => {}
            }
        }
        Ok(())
    }

    fn insert_read<'a>(
        reads: &mut std::collections::BTreeMap<usize, &'a ExpressionReferenceReadV1>,
        node: usize,
        read: &'a ExpressionReferenceReadV1,
    ) -> Result<(), String> {
        if reads.insert(node, read).is_some() {
            return Err(freeze("bool-condition/duplicate-source-read"));
        }
        Ok(())
    }

    let mut reads = std::collections::BTreeMap::new();
    for node in nodes {
        match &node.proof {
            Proof::OriginalReference(read) => insert_read(&mut reads, node.node, read)?,
            Proof::ScalarInvocation { input_reads, .. } => {
                for (&index, read) in input_reads {
                    insert_read(&mut reads, index, read)?;
                }
            }
            _ => {}
        }
    }
    if let Some(expected) = expected_product {
        let source = frame.source();
        let product = &expected.source.source;
        let root = source.root().statement().node();
        let nearest = crate::mir::resolved_semantics::SourcePathSegmentV1::nearest_enclosing_loop(root.segments());
        let retained = context.ledger().retained_source_loop_product_v2(product.owner(), product.site())?;
        if !retained.is_some_and(|original| Rc::ptr_eq(original, expected))
            || source.owner() != product.owner()
            || (root != product.site().node() && nearest != Some(product.site().node().segments()))
        {
            return Err(freeze("bool-condition/loop-header-source-scope"));
        }
    }
    let mut relations = Vec::new();
    collect(
        frame.evaluation(),
        &|node| reads.get(&node).copied(),
        context,
        &mut relations,
    )?;
    Ok(relations)
}

impl EmittedBoolConditionProjectionV1 {
    pub(super) fn validate_source(
        &self,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&Finished>,
    ) -> Result<(), String> {
        self.materialization.validate_source(&self.frame, context)?;
        let ledger = context.ledger();
        let source = self.frame.source();
        let scalar_inputs = self.frame.scalar_invocation_input_nodes_v1();
        let expected: Vec<_> = self.frame.ordered_nodes().iter().copied().filter(|index|
            (!scalar_inputs.contains(index) || self.frame.evaluation().truth_node_v1(*index)) && !self.frame.transfers_node(*index) && self.frame.class(*index) != Some(
                crate::mir::resolved_value_profile::expression_projection::ExpressionLeafClassV1::Identity)).collect();
        if self
            .nodes
            .iter()
            .map(|node| node.node)
            .ne(expected.iter().copied())
            || self.node(0)?.value != self.materialization.physical().values().0
        {
            return Err(freeze("bool-condition/source-node-coverage"));
        }
        let mut observed_calls = Vec::new();
        let mut observed_scalar_inputs = std::collections::BTreeSet::new();
        let mut observed_references = std::collections::BTreeSet::new();
        for node in &self.nodes {
            let original = &source.nodes()[node.node];
            match (original.source(), &node.proof) {
                (Node::Literal(literal), BoolConditionValueProofV1::Literal(binding)) => {
                    if !original_const_matches_v1(literal, node.value, &binding.1) {
                        return Err(freeze("bool-condition/literal-source"));
                    }
                    // The captured finisher alone may remove a redundant Const.
                    if mapped(binding, finishing)?.is_some() {
                        require_binding(function, binding, finishing)?;
                    }
                }
                (Node::Unary(_), BoolConditionValueProofV1::Not { append, operand }) => {
                    let fail = || freeze("bool-condition/not-source");
                    let child = source.not_operand_node_v1(node.node).ok_or_else(&fail)?;
                    let (original, current) = operand.values();
                    if !matches!(&append.1, MirInstruction::UnaryOp { dst, op: crate::mir::UnaryOp::Not, operand }
                        if *dst == node.value && *operand == current)
                        || original != self.node(child)?.value
                    {
                        return Err(fail());
                    }
                    operand.verify_projected(function, &mut |binding| mapped(binding, finishing))?;
                    require_binding(function, append, finishing)?;
                }
                (Node::Unary(_), BoolConditionValueProofV1::Copy { append, operand }) => {
                    let fail = || freeze("bool-condition/copy-source");
                    let loan = self
                        .frame
                        .operations()
                        .iter()
                        .find(|loan| loan.node() == node.node)
                        .ok_or_else(&fail)?;
                    let (child, _) = loan.scalar_copy_v1().ok_or_else(&fail)?;
                    if !Rc::ptr_eq(loan.source(), source) {
                        return Err(fail());
                    }
                    let (original, current) = operand.values();
                    if !original_scalar_copy_matches_v1(&append.1, Some(node.value), Some(current))
                        || original != self.node(child)?.value
                    {
                        return Err(fail());
                    }
                    operand
                        .verify_projected(function, &mut |binding| mapped(binding, finishing))?;
                    require_binding(function, append, finishing)?;
                }
                (Node::Reference(_), BoolConditionValueProofV1::Reference { read, producer }) => {
                    if !observed_references.insert(node.node) {
                        return Err(freeze("bool-condition/reference-duplicate"));
                    }
                    let Some(crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1::Scalar(reference)) = self.frame.references().get(&node.node)
                        else { return Err(freeze("bool-condition/reference-source")); };
                    if reference.original_read().is_some() {
                        return Err(freeze("bool-condition/reference-source"));
                    }
                    let binding = reference.binding();
                    if read
                        .value_for(source.owner(), original.site().node(), binding)
                        .map_err(|error| error.to_string())?
                        != node.value
                    {
                        return Err(freeze("bool-condition/reference-value"));
                    }
                    if let Some(producer) = producer {
                        if producer.1.dst_value() != Some(node.value) {
                            return Err(freeze("bool-condition/reference-producer"));
                        }
                        if mapped(producer, finishing)?.is_some() {
                            require_binding(function, producer, finishing)?;
                        }
                    } else if !function.params.contains(&node.value) {
                        return Err(freeze("bool-condition/reference-parameter"));
                    }
                }
                (Node::Reference(_), BoolConditionValueProofV1::OriginalReference(read)) => {
                    if !observed_references.insert(node.node) {
                        return Err(freeze("bool-condition/reference-duplicate"));
                    }
                    let reference = self
                        .frame
                        .references()
                        .get(&node.node)
                        .ok_or_else(|| freeze("bool-condition/reference-source"))?;
                    if read.validate_source_reference_v1(
                        source, node.node, reference, context, function, finishing,
                    )? != node.value
                    {
                        return Err(freeze("bool-condition/original-reference-value"));
                    }
                    read.validate_dependencies_v1(
                        self.frame.evaluation(),
                        node.node,
                        context,
                        function,
                        finishing,
                    )?;
                }
                (
                    Node::Shape(
                        crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess {
                            ..
                        },
                    ),
                    BoolConditionValueProofV1::Field(binding),
                ) => {
                    let site = OwnedExprSiteV1::new(source.owner(), original.site().clone());
                    if ledger.checked_field_pair_v1(&site, context)?.is_some() {
                        ledger.validate_checked_field_cleanup_v1(
                            &site, function, context, finishing, &mut |row| mapped(row, finishing),
                        )?;
                    }
                    let field_binding_matches =
                        match ledger.checked_field_pair_v1(&site, context)? {
                            Some([_, normal]) => normal == *binding,
                            None => {
                                ledger.expression_field_read_emission_v1(&site, source, context)?
                                    == *binding
                            }
                        };
                    if !field_binding_matches || binding.1.dst_value() != Some(node.value) {
                        return Err(freeze("bool-condition/field-source"));
                    }
                    require_binding(function, binding, finishing)?;
                }
                (Node::MethodCall, BoolConditionValueProofV1::LocalArrayCount { receiver, read }) => {
                    let core = self.frame.evaluation().cores().get(&node.node)
                        .filter(|core| core.counts_named_array_v1())
                        .ok_or_else(|| freeze("bool-condition/array-count-source"))?;
                    let array = ledger.local_core_receiver_read_v1(core, receiver)?;
                    if !matches!(read.1, MirInstruction::ArrayRead {
                        dst: Some(dst), receiver,
                        operation: crate::mir::instruction::ArrayReadOperationV1::Count,
                        ..
                    } if dst == node.value && receiver == array) {
                        return Err(freeze("bool-condition/array-count-source"));
                    }
                    for dependency in receiver.original_copy_dependencies_v1()? {
                        require_binding(function, dependency, finishing)?;
                    }
                    require_binding(function, read, finishing)?;
                }
                (Node::MethodCall, BoolConditionValueProofV1::FieldArrayCount { field, read }) => {
                    let core = self
                        .frame
                        .evaluation()
                        .cores()
                        .get(&node.node)
                        .ok_or_else(|| freeze("bool-condition/array-count-source"))?;
                    let access = core
                        .field_array_access_v1()
                        .filter(|access| access.is_count() && access.receiver_alias_v1().is_none())
                        .ok_or_else(|| freeze("bool-condition/array-count-source"))?;
                    let MirInstruction::ArrayRead {
                        dst: Some(dst),
                        receiver,
                        operation: crate::mir::instruction::ArrayReadOperationV1::Count,
                        ..
                    } = &read.1
                    else {
                        return Err(freeze("bool-condition/array-count-writer"));
                    };
                    if *dst != node.value
                        || field.1.dst_value() != Some(*receiver)
                        || ledger.expression_field_read_emission_v1(
                            access.receiver(),
                            source,
                            context,
                        )? != *field
                    {
                        return Err(freeze("bool-condition/array-count-source"));
                    }
                    require_binding(function, field, finishing)?;
                    require_binding(function, read, finishing)?;
                }
                (Node::MethodCall, BoolConditionValueProofV1::Call { packet, bindings }) => {
                    let observation = self
                        .frame
                        .calls()
                        .iter()
                        .find(|call| call.site().site() == original.site())
                        .ok_or_else(|| freeze("bool-condition/call-source"))?;
                    packet.validate_self_entry_receiver_v1(
                        observation,
                        context,
                        function,
                        finishing,
                    )?;
                    if packet.call_site() != observation.site()
                        || ledger.lexical_i64_call_source(packet.call_site()) != Some(observation)
                        || packet.value_in_context_v1(
                            source.owner(),
                            observation.arguments(),
                            context,
                        )? != node.value
                    {
                        return Err(freeze("bool-condition/call-value"));
                    }
                    observed_calls.push(observation.site());
                    let projected = bindings
                        .iter()
                        .map(|binding| mapped(binding, finishing))
                        .filter_map(|row| match row {
                            Ok(Some(row)) => Some(Ok(row)),
                            Ok(None) => None,
                            Err(error) => Some(Err(error)),
                        })
                        .collect::<Result<Vec<_>, String>>()?;
                    packet.validate_recorded_projected(&projected, finishing)?;
                    if finishing.is_some() {
                        let prefix = ExpressionCallTransientPrefixV1::for_condition_v1(self.frame.evaluation(), observation)?;
                        packet.validate_expression_arguments_at_source_v1(
                            context, function, finishing, &projected, finishing, Some(&prefix),
                            Some(ExpressionCallArgumentSourceV1::from_local(observation)), &[],
                        )?;
                    }
                }
                (Node::Binary(binary), BoolConditionValueProofV1::Binary { append, operands }) => {
                    let loan = self
                        .frame
                        .operations()
                        .iter()
                        .find(|loan| loan.node() == node.node)
                        .ok_or_else(|| freeze("bool-condition/operator-loan"))?;
                    if !Rc::ptr_eq(loan.source(), source) {
                        return Err(freeze("bool-condition/operator-source"));
                    }
                    if loan.nullable_field_null_v1().is_some() {
                        ledger.validate_nullable_field_operation_v1(loan, context)?;
                    } else if loan.nullable_null_v1().is_some() {
                        if !loan.matches_nullable_null_reference_v1(self.frame.references()) {
                            return Err(freeze("bool-condition/operator-source"));
                        }
                    } else if loan.single_envelope().is_none() && loan.scalar_source_v1().is_none()
                        && loan.object_identity_v1().is_none()
                    {
                        return Err(freeze("bool-condition/operator-loan"));
                    }
                    let lhs = self.value_at(binary.lhs())?;
                    let rhs = self.value_at(binary.rhs())?;
                    // A comparison family needs its comparison plan; any
                    // other operator is arithmetic, matched against the loan.
                    let expected = match crate::mir::resolved_value_profile::expression_class::comparison_operator_family_v1(binary.operator()) {
                        None => None,
                        Some(_) => Some(
                            self.frame
                                .evaluation()
                                .comparison_plan_v1(node.node)
                                .map_err(freeze)?
                                .ok_or_else(|| freeze("bool-condition/operator-kind"))?
                                .mir_operator_v1(),
                        ),
                    };
                    let comparison = self
                        .frame
                        .evaluation()
                        .comparison_plan_v1(node.node)
                        .map_err(freeze)?;
                    let null = comparison.is_some_and(|plan| plan.kind() == crate::mir::resolved_semantics::home_new_prefix::ComparisonExecutionKindV1::Null);
                    let (a, b) = match &append.1 {
                        MirInstruction::Compare { dst, op, lhs, rhs }
                            if !null && *dst == node.value && Some(*op) == expected =>
                        {
                            (*lhs, *rhs)
                        }
                        MirInstruction::NullCompare { dst, op, lhs, rhs }
                            if null && *dst == node.value && Some(*op) == expected =>
                        {
                            (*lhs, *rhs)
                        }
                        MirInstruction::BinOp { dst, op, lhs, rhs }
                            if *dst == node.value && Some(*op) == loan.integer_operator_v1() =>
                        {
                            (*lhs, *rhs)
                        }
                        _ => return Err(freeze("bool-condition/operator-append")),
                    };
                    let (a, b) = match crate::mir::function::integer_comparison_record::ComparisonBinding::for_result(function, node.value) {
                        Some(comparison) if comparison.source.site().site() == original.site() => {
                            let completion = ledger.completion_source_for_owner_v1(source.owner())
                                .ok_or_else(|| freeze("bool-condition/binary-source"))?;
                            let prefix = completion.cleanup().root_flow()
                                .and_then(|flow| flow.comparison_prefix(comparison.source.site()))
                                .filter(|row| row.source == comparison.source)
                                .ok_or_else(|| freeze("bool-condition/binary-source"))?;
                            let original = comparison.support.iter().find(|row| matches!(row.1,
                                MirInstruction::Invoke { operation: InvokeOperation::DynamicBorrowedInteger { .. }, .. }
                            )).ok_or_else(|| freeze("bool-condition/binary-source"))?;
                            let actual = mapped(original, finishing)?.ok_or_else(|| freeze("bool-condition/binary-source"))?;
                            let MirInstruction::Invoke { fault_landing, fault_frame, .. } = actual.1
                                else { return Err(freeze("bool-condition/binary-source")); };
                            let path = BodyFaultPath::projected(ledger, function, source.owner(), finishing)?;
                            BodyFaultPath::validate_inlet_v1(
                                function, actual.0, fault_landing, fault_frame,
                                &ledger.prior_home_unwind_for(&prefix.homes)?, &path,
                            )?;
                            comparison.original_operands()
                        }
                        Some(_) => return Err(freeze("bool-condition/operator-source")),
                        None if comparison.is_some_and(|plan| {
                            plan.kind() == crate::mir::resolved_semantics::home_new_prefix::ComparisonExecutionKindV1::BorrowedInteger
                        }) => return Err(freeze("bool-condition/operator-source")),
                        None => (a, b),
                    };
                    if operands[0].values() != (lhs, a) || operands[1].values() != (rhs, b) {
                        return Err(freeze("bool-condition/ordered-operands"));
                    }
                    if let Some(scalar) = loan.scalar_source_v1() {
                        let original = ledger.scalar_emissions.original_v1(scalar)?;
                        original.validate_expression_operands_v1(
                            (lhs, rhs),
                            node.value,
                            &self.prefix,
                        )?;
                        if original.original() != append {
                            return Err(freeze("bool-condition/operator-append"));
                        }
                    }
                    for relation in operands {
                        relation.verify_projected(function, &mut |binding| {
                            mapped(binding, finishing)
                        })?;
                    }
                    require_binding(function, append, finishing)?;
                }
                (
                    Node::Binary(binary),
                    BoolConditionValueProofV1::Logical {
                        completed,
                        conditions,
                    },
                ) => {
                    self.validate_logical(
                        node, binary, completed, conditions, function, finishing, ledger,
                    )?;
                }
                (
                    original_source,
                    BoolConditionValueProofV1::ScalarInvocation {
                        bindings,
                        input_values,
                        calls,
                        dynamic_calls,
                        input_reads,
                        entry,
                        terminal,
                        continuation,
                        receiver,
                        ..
                    },
                ) if matches!(original_source, Node::Binary(_) | Node::MethodCall)
                    || self.frame.evaluation().truth_node_v1(node.node) => {
                    // A truth test's core belongs to its input, not to a receiver here.
                    if let Some(core) = self.frame.evaluation().cores().get(&node.node)
                        .filter(|_| !self.frame.evaluation().truth_node_v1(node.node)) {
                        core.field_map()
                            .ok_or_else(|| freeze("expression-core/source-identity"))?
                            .require_receiver_v1(
                                context,
                                function,
                                receiver
                                    .as_ref()
                                    .ok_or_else(|| freeze("expression-core/source-identity"))?,
                            )?;
                    } else if receiver.is_some() {
                        return Err(freeze("expression-core/source-identity"));
                    }
                    super::scalar_condition_bindings_v1(
                        self.frame.evaluation(),
                        node.node,
                        input_values,
                        receiver.as_ref(),
                        node.value,
                        bindings,
                    )?;
                    let inputs = self
                        .frame
                        .evaluation()
                        .scalar_invoke_input_order_v1(node.node)
                        .ok_or_else(|| freeze("bool-condition/text-comparison-source"))?;
                    for &input in &inputs {
                        if !observed_scalar_inputs.insert(input) {
                            return Err(freeze("bool-condition/text-leaf-duplicate"));
                        }
                    }
                    for &input in input_reads.keys() {
                        if !observed_references.insert(input) {
                            return Err(freeze("bool-condition/reference-duplicate"));
                        }
                    }
                    let mut scoped_calls = calls.iter().map(|packet| packet.call_site())
                        .chain(dynamic_calls.iter().map(|packet| packet.source().site()))
                        .collect::<std::collections::BTreeSet<_>>();
                    if scoped_calls.len() != calls.len() + dynamic_calls.len() {
                        return Err(freeze("bool-condition/scoped-call-duplicate"));
                    }
                    for input in inputs {
                        let site = OwnedExprSiteV1::new(source.owner(), source.nodes()[input].site().clone());
                        if let Some(site) = scoped_calls.take(&site) {
                            observed_calls.push(site);
                        }
                    }
                    if !scoped_calls.is_empty() {
                        return Err(freeze("bool-condition/scoped-call-source"));
                    }
                    let projection = self.comparison_inputs_v1(node)?;
                    projection.validate_continuation_v1(
                        context,
                        function,
                        finishing,
                        terminal,
                        continuation,
                        ExpressionContinuationPolicyV1 {
                            entry: Some(entry),
                            ..Default::default()
                        },
                    )?;
                    for binding in bindings.iter() {
                        if mapped(binding, finishing)?.is_none()
                            && matches!(
                                binding.1,
                                MirInstruction::Jump { .. }
                                    | MirInstruction::Const { .. }
                                    | MirInstruction::Copy { .. }
                            )
                        {
                            continue;
                        }
                        require_binding(function, binding, finishing)?;
                    }
                }
                _ => return Err(freeze("bool-condition/source-proof-kind")),
            }
        }
        if observed_scalar_inputs != scalar_inputs
            || observed_references
                .iter()
                .copied()
                .ne(self.frame.references().keys().copied())
        {
            return Err(freeze("bool-condition/reference-leaf-coverage"));
        }
        if observed_calls
            .into_iter()
            .ne(self.frame.calls().iter().map(|call| call.site()))
        {
            return Err(freeze("bool-condition/call-coverage"));
        }
        self.materialization
            .physical()
            .relation()
            .verify_projected(function, &mut |binding| mapped(binding, finishing))?;
        for binding in self.materialization.physical().bindings() {
            match mapped(binding, finishing)? {
                Some(_) => require_binding(function, binding, finishing)?,
                None if matches!(
                    binding.1,
                    MirInstruction::Const { .. } | MirInstruction::Copy { .. }
                ) => {}
                None => return Err(freeze("bool-condition/materialization-producer-removed")),
            }
        }
        Ok(())
    }
    pub(super) fn value_at(&self, site: &SourceExprSiteV1) -> Result<ValueId, String> {
        let index = self
            .frame
            .source()
            .nodes()
            .iter()
            .position(|node| node.site() == site)
            .ok_or_else(|| freeze("bool-condition/child-source"))?;
        Ok(self.node(index)?.value)
    }

    pub(super) fn text_comparison_producers_v1<'a>(
        &self,
        node: &BoolConditionNodeProjectionV1,
        values: &[Option<EvaluatedExpressionValueV1>],
        receiver: Option<&crate::mir::builder::ExactLexicalReadV1>,
        bindings: &'a [Binding],
    ) -> Result<(&'a Binding, &'a Binding), String> {
        let ordered = super::scalar_condition_bindings_v1(
            self.frame.evaluation(),
            node.node,
            values,
            receiver,
            node.value,
            bindings,
        )?;
        let invoke = bindings
            .iter()
            .find(|row| **row == ordered[0])
            .ok_or_else(|| freeze("bool-condition/text-compare-invoke"))?;
        let normal = bindings
            .iter()
            .find(|row| **row == ordered[1])
            .ok_or_else(|| freeze("bool-condition/text-compare-projection"))?;
        Ok((invoke, normal))
    }
}

impl EmittedBoolConditionProjectionV1 {
    pub(in crate::mir) fn visit_i64_origins_v1(
        &self,
        visit: &mut crate::mir::normal_callable_semantic_package::I64OriginVisitorV1<'_>,
    ) -> Result<(), String> {
        let expected: std::collections::BTreeSet<_> = self.frame.references().iter()
            .filter(|(_, source)| crate::mir::normal_callable_semantic_package::ExpressionReferenceReadV1::source_requires_i64_origin_v1(source))
            .map(|(&node, _)| node).collect();
        let mut observed = std::collections::BTreeSet::new();
        for node in self.nodes.iter() {
            match &node.proof {
                BoolConditionValueProofV1::OriginalReference(read) => {
                    let source = self
                        .frame
                        .references()
                        .get(&node.node)
                        .ok_or_else(|| freeze("bool-condition/reference-source"))?;
                    read.visit_i64_origin_v1(self.frame.source(), node.node, source, visit)?;
                    if expected.contains(&node.node) && !observed.insert(node.node) {
                        return Err(freeze("bool-condition/reference-duplicate"));
                    }
                }
                BoolConditionValueProofV1::ScalarInvocation { input_reads, .. } => {
                    self.comparison_inputs_v1(node)?
                        .visit_i64_origins_v1(visit)?;
                    for &index in input_reads.keys().filter(|index| expected.contains(index)) {
                        if !observed.insert(index) {
                            return Err(freeze("bool-condition/reference-duplicate"));
                        }
                    }
                }
                BoolConditionValueProofV1::Call { packet, .. } => {
                    packet.visit_i64_origins_v1(visit)?
                }
                BoolConditionValueProofV1::Literal(_)
                | BoolConditionValueProofV1::Copy { .. }
                | BoolConditionValueProofV1::Not { .. }
                | BoolConditionValueProofV1::Reference { .. }
                | BoolConditionValueProofV1::Field(_)
                | BoolConditionValueProofV1::FieldArrayCount { .. }
                | BoolConditionValueProofV1::LocalArrayCount { .. }
                | BoolConditionValueProofV1::Binary { .. }
                | BoolConditionValueProofV1::Logical { .. } => {}
            }
        }
        if observed != expected {
            return Err(freeze("bool-condition/source-coverage"));
        }
        Ok(())
    }
}

#[path = "bool_condition_nonnull.rs"]
mod nonnull;

impl OrdinaryNewClaimLedgerV1 {
    /// Verify the selected operator and original tagged borrow before lending
    /// the finished operand occurrence to the same readonly Text-use census.
    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit)
    fn visit_finished_tagged_condition_operands_v1(
        &self,
        owner: FunctionOwnerIdV1,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        projection: &Finished,
        mut visit: impl FnMut(&Binding, usize, BindingRefV1) -> Result<(), String>,
    ) -> Result<(), String> {
        use crate::mir::instruction::StringInvokeOperand as Operand;
        use crate::mir::resolved_semantics::home_new_prefix::CheckedExpressionReferenceV1 as Reference;
        self.visit_verified_condition_groups_v1(owner, context, function, projection, |packet| {
            let frame = packet.frame.evaluation();
            for node in packet.nodes.iter() {
                if let BoolConditionValueProofV1::Binary { append, .. } = &node.proof {
                    if matches!(append.1, MirInstruction::Compare {
                        op: crate::mir::CompareOp::DynamicScalarEquality { .. }, ..
                    }) {
                        let operands = frame.comparison_plan_v1(node.node).map_err(freeze)?
                            .and_then(|plan| plan.operands())
                            .ok_or_else(|| freeze("bool-condition/operator-kind"))?;
                        for (side, operand) in operands.into_iter().enumerate() {
                            if let Some(Reference::DynamicEntry(original)) = frame.references().get(&operand) {
                                visit(append, side, original.requirement().formal().1)?;
                            }
                        }
                    }
                }
                let BoolConditionValueProofV1::ScalarInvocation {
                    input_values, input_reads, bindings, receiver, ..
                } = &node.proof else { continue; };
                packet.comparison_inputs_v1(node)?
                    .visit_tagged_read_operands_v1(context, function, projection, &mut visit)?;
                // A truth test reads its one borrowed entry value as operand 0.
                if frame.truth_node_v1(node.node) {
                    if let Some(Reference::DynamicEntry(original)) = frame.references().get(&node.node) {
                        let (invoke, _) = packet.text_comparison_producers_v1(
                            node, input_values, receiver.as_ref(), bindings,
                        )?;
                        visit(invoke, 0, original.requirement().formal().1)?;
                    }
                }
                let Some(operands) = frame.comparison_plan_v1(node.node).map_err(freeze)?
                    .and_then(|plan| plan.operands()) else { continue; };
                for (side, operand) in operands.into_iter().enumerate() {
                    let Some(Reference::DynamicEntry(original)) = frame.references().get(&operand)
                    else { continue; };
                    let value = input_values.get(operand).and_then(Option::as_ref)
                        .ok_or_else(|| freeze("bool-condition/reference-source"))?.as_operand()?;
                    if !matches!(value, Operand::Dynamic(_)) { continue; }
                    let (invoke, _) = packet.text_comparison_producers_v1(
                        node, input_values, receiver.as_ref(), bindings,
                    )?;
                    if !matches!(&invoke.1, MirInstruction::Invoke {
                        operation: InvokeOperation::String(crate::mir::instruction::StringInvokeOperation::Compare { .. }), ..
                    }) { continue; }
                    let read = input_reads.get(&operand).ok_or_else(|| freeze("bool-condition/reference-source"))?;
                    if &read.operand(frame, operand, context)? != value {
                        return Err(freeze("bool-condition/reference-source-value"));
                    }
                    visit(invoke, side, original.requirement().formal().1)?;
                }
            }
            Ok(())
        })
    }
}
