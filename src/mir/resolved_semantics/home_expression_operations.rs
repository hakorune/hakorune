//! Checked expression laws shared by value and control destinations.
use super::*;
use crate::mir::dynamic_operator_contract::{
    issue_dynamic_operator_execution_envelope_v1, DynamicOperatorDomainV1, DynamicOperatorFamilyV1,
    DynamicOperatorNormalResultV1, DynamicOperatorValueClassV1,
};
use crate::mir::resolved_value_profile::{
    expression_class::ExpressionValueClassV1 as Class,
    expression_projection::ExpressionLeafClassV1 as Leaf,
};
use std::collections::BTreeSet;
/// Copy authority comes from the exact source class, never the wire carrier.
pub(super) fn qualify_copy_operation_v1(
    source: &Rc<ExpressionSourcePlanV1>, index: usize, classes: &[Leaf],
) -> Option<Rc<CheckedExpressionOperationLoanV1>> {
    let operand = source.copy_operand_node_v1(index)?;
    let kind = match classes.get(operand)? {
        Leaf::Value(Class::I64) => super::super::SourceScalarKind::Integer,
        Leaf::Value(Class::Bool) => super::super::SourceScalarKind::Bool,
        _ => return None,
    };
    Some(Rc::new(CheckedExpressionOperationLoanV1 {
        plan: Rc::clone(source), node: index, proof: CheckedExpressionOperationProofV1::ScalarCopy(kind),
    }))
}

/// One comparison of exact Text and/or opaque Dynamic operands, of two exact
/// Bools, or of two exact i64 values, producing a trivial Bool. The shared
/// operator contract owns the law. Two Dynamic operands compare only for
/// equality, and only when both lent Core results have finite sources.
pub(super) fn qualify_comparison_operation_v1(
    source: &Rc<ExpressionSourcePlanV1>,
    index: usize,
    classes: &[Leaf],
    cores: &std::collections::BTreeMap<usize, crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1>,
    operations: &[Rc<CheckedExpressionOperationLoanV1>],
    references: &std::collections::BTreeMap<usize, CheckedExpressionReferenceV1>,
) -> Option<Rc<CheckedExpressionOperationLoanV1>> {
    let binary = source.nodes()[index].binary()?;
    let family = crate::mir::resolved_value_profile::expression_class::comparison_operator_family_v1(binary.operator())?;
    let class = |site| {
        let position = source.nodes().iter().position(|node| node.site() == site)?;
        match classes[position] {
            Leaf::Value(Class::I64) => Some(DynamicOperatorValueClassV1::I64),
            Leaf::Value(Class::String) => Some(DynamicOperatorValueClassV1::String),
            Leaf::Value(Class::Dynamic) => Some(DynamicOperatorValueClassV1::Dynamic),
            Leaf::Value(Class::Bool) => Some(DynamicOperatorValueClassV1::Bool),
            _ => None,
        }
    };
    // types.md 4.3: of the fixed classes only Integer and Float cross.
    let fixed = |site| {
        let position = source.nodes().iter().position(|node| node.site() == site)?;
        match classes[position] {
            Leaf::Value(class @ (Class::I64 | Class::F64 | Class::Bool | Class::String)) => Some((position, class)),
            _ => None,
        }
    };
    if let (Some((left, a)), Some((right, b))) = (fixed(binary.lhs()), fixed(binary.rhs())) {
        let numbers = |class| matches!(class, Class::I64 | Class::F64);
        if matches!(binary.operator(), ResolvedBinaryOperatorV1::Equal | ResolvedBinaryOperatorV1::NotEqual)
            && a != b && !(numbers(a) && numbers(b))
        {
            return Some(Rc::new(CheckedExpressionOperationLoanV1 {
                plan: Rc::clone(source),
                node: index,
                proof: CheckedExpressionOperationProofV1::DistinctKinds { left, right },
            }));
        }
    }
    let (lhs, rhs) = (class(binary.lhs()), class(binary.rhs()));
    let finite = |site| source.nodes().iter().position(|node| node.site() == site)
        .filter(|node| cores.get(node).map_or(true, |core| core.matches_plan(source, *node)))
        .is_some_and(|node| super::references::node_result_finite_v1(
            node, cores, operations, references, super::references::FiniteSourcesV1::CoreAndOperator));
    let envelope = if lhs == Some(DynamicOperatorValueClassV1::Dynamic)
        && rhs == Some(DynamicOperatorValueClassV1::Dynamic)
    {
        if !finite(binary.lhs()) || !finite(binary.rhs()) {
            return None;
        }
        crate::mir::dynamic_operator_contract::issue_finite_dynamic_equality_v1(family)?
    } else {
        // A refused or undetermined pair has no loan; the law answers once.
        let crate::mir::dynamic_operator_contract::ComparisonDomainVerdictV1::Permitted(envelope) =
            crate::mir::dynamic_operator_contract::comparison_domain_verdict_v1(family, lhs, rhs)
        else {
            return None;
        };
        envelope
    };
    if envelope.normal_result() != DynamicOperatorNormalResultV1::TrivialBool {
        return None;
    }
    Some(Rc::new(CheckedExpressionOperationLoanV1 {
        plan: Rc::clone(source),
        node: index,
        proof: CheckedExpressionOperationProofV1::Dynamic(vec![envelope].into_boxed_slice()),
    }))
}

/// The one permission for a comparison of direct Local reads: two live Homes
/// compare by object identity (`==`, `!=`; types.md BoxRef identity), and a
/// live Home or the stored null equals the original null literal (`==`).
fn direct_local_comparison_v1(
    operator: ResolvedBinaryOperatorV1,
    left: usize,
    right: usize,
    source: &Rc<ExpressionSourcePlanV1>,
    references: &std::collections::BTreeMap<usize, CheckedExpressionReferenceV1>,
) -> Option<CheckedExpressionOperationProofV1> {
    use ResolvedBinaryOperatorV1 as Op;
    let direct = |node| match references.get(&node) {
        Some(CheckedExpressionReferenceV1::Direct(read)) => Some(read),
        _ => None,
    };
    let null = |node: usize| matches!(source.nodes()[node].source(),
        ExpressionNodeSourceV1::Literal(super::super::ResolvedLiteralSourceV1::Null));
    match (direct(left), direct(right)) {
        (Some(lhs), Some(rhs)) if lhs.acquisition.is_some() && rhs.acquisition.is_some()
            && matches!(operator, Op::Equal | Op::NotEqual) =>
            Some(CheckedExpressionOperationProofV1::ObjectIdentity { left, right }),
        (Some(_), None) if operator == Op::Equal && null(right) =>
            Some(CheckedExpressionOperationProofV1::DirectNull { reference: left, null: right }),
        (None, Some(_)) if operator == Op::Equal && null(left) =>
            Some(CheckedExpressionOperationProofV1::DirectNull { reference: right, null: left }),
        _ => None,
    }
}

/// One operation walk for all expression destinations. The immutable coverage
/// snapshot can only refuse a source domain; exact loans own every accepted law.
pub(super) fn qualify_expression_operations_v1(
    source: &Rc<ExpressionSourcePlanV1>,
    order: &[usize],
    classes: &[Leaf],
    transferred: &BTreeSet<usize>,
    reference_proofs: &std::collections::BTreeMap<usize, CheckedExpressionReferenceV1>,
    fields: &[LocalFieldReadRequestV1],
    cores: &std::collections::BTreeMap<usize, crate::mir::normal_callable_semantic_package::ExpressionCoreSourceLoanV1>,
    coverage: super::leaves::ExpressionLeafProfileV1,
) -> Option<(
    Vec<Rc<CheckedExpressionOperationLoanV1>>,
    Vec<usize>,
    Vec<usize>,
)> {
    use crate::mir::resolved_value_profile::expression_children::{
        ExpressionChildReachV1, ExpressionChildrenV1,
    };
    use ResolvedBinaryOperatorV1 as Op;
    let references = reference_proofs;
    let mut operations = Vec::new();
    let mut owned_results = Vec::new();
    let mut logical = Vec::new();
    let class_domain = |class| match class {
        Class::I64 => Some(DynamicOperatorValueClassV1::NormalInteger),
        Class::Bool => Some(DynamicOperatorValueClassV1::Bool),
        Class::F64 => Some(DynamicOperatorValueClassV1::Float),
        Class::String => Some(DynamicOperatorValueClassV1::String),
        Class::Dynamic => Some(DynamicOperatorValueClassV1::Dynamic),
        _ => None,
    };
    let tagged_domain = |class| match class {
        Class::I64 => Some(DynamicOperatorValueClassV1::I64),
        Class::String => Some(DynamicOperatorValueClassV1::String),
        Class::Dynamic => Some(DynamicOperatorValueClassV1::Dynamic),
        _ => None,
    };
    for &index in order {
        if transferred.contains(&index) {
            continue;
        }
        let node = &source.nodes()[index];
        let ExpressionChildrenV1::Known(children) = node.children() else {
            return None;
        };
        if source.copy_operand_node_v1(index).is_some() {
            operations.push(qualify_copy_operation_v1(source, index, classes)?);
            continue;
        }
        let Some(binary) = node.binary() else {
            if children
                .iter()
                .any(|child| child.reach != ExpressionChildReachV1::Always)
            {
                return None;
            }
            continue;
        };
        let [lhs_site, rhs_site] =
            crate::mir::resolved_value_profile::expression_children::binary_children_v1(
                node.site(),
                binary,
            )?;
        if children.len() != 2
            || children[0].site != *lhs_site
            || children[1].site != *rhs_site
            || children[0].reach != ExpressionChildReachV1::Always
        {
            return None;
        }
        if matches!(binary.operator(), Op::And | Op::Or) {
            if !coverage.covers_short_circuit_v1()
                || children[1].reach
                    != (ExpressionChildReachV1::When {
                        condition: lhs_site.clone(),
                        value: binary.operator() == Op::And,
                    })
                || classes[index] != Leaf::Value(Class::Bool)
            {
                return None;
            }
            logical.push(index);
            continue;
        }
        if children[1].reach != ExpressionChildReachV1::Always {
            return None;
        }
        let child = |site| source.nodes().iter().position(|node| node.site() == site);
        let (left, right) = (child(lhs_site)?, child(rhs_site)?);
        if let Some(family) =
            crate::mir::resolved_value_profile::expression_class::comparison_operator_family_v1(
                binary.operator(),
            )
        {
            if !coverage.covers_comparison_node_v1(index) {
                return None;
            }
            if let Some(proof) = direct_local_comparison_v1(binary.operator(), left, right, source, references) {
                operations.push(Rc::new(CheckedExpressionOperationLoanV1 { plan: Rc::clone(source), node: index, proof }));
                continue;
            }
            if coverage.covers_nullable_comparison_v1() {
                if binary.operator() == Op::Equal {
                    let nullable_field =
                        [(left, right), (right, left)]
                            .into_iter()
                            .find_map(|(reference, null)| {
                                let request = fields.iter().find(|request| {
                                    request.node_in_plan(source) == Some(reference)
                                })?;
                                (classes[reference] == Leaf::Value(Class::BoxReference)
                                    && classes[null] == Leaf::Value(Class::Null)
                                    && request.is_nullable_object_comparison_v1(source))
                                .then(|| (reference, null, request.clone()))
                            });
                    if let Some((reference, null, request)) = nullable_field {
                        let loan = CheckedExpressionOperationLoanV1 {
                            plan: Rc::clone(source),
                            node: index,
                            proof: CheckedExpressionOperationProofV1::NullableFieldNull {
                                reference,
                                null,
                                request,
                            },
                        };
                        if loan.nullable_field_null_v1().is_none() {
                            return None;
                        }
                        operations.push(Rc::new(loan));
                        continue;
                    }
                    let nullable =
                        [(left, right), (right, left)]
                            .into_iter()
                            .find_map(|(reference, null)| {
                                let Some(CheckedExpressionReferenceV1::NullableResult(frame)) =
                                    reference_proofs.get(&reference)
                                else {
                                    return None;
                                };
                                (classes[reference] == Leaf::Value(match frame { NullableResultReferenceV1::DeclaredFrom(_) => Class::BoxReference, _ => Class::Opaque })
                                    && classes[null] == Leaf::Value(Class::Null))
                                .then(|| (reference, null, frame.clone()))
                            });
                    if let Some((reference, null, frame)) = nullable {
                        let loan = CheckedExpressionOperationLoanV1 {
                            plan: Rc::clone(source),
                            node: index,
                            proof: CheckedExpressionOperationProofV1::NullableNull {
                                reference,
                                null,
                                frame,
                            },
                        };
                        if !loan.matches_nullable_null_reference_v1(&reference_proofs) {
                            return None;
                        }
                        operations.push(Rc::new(loan));
                        continue;
                    }
                }
                // A finite entry guard or an invocation result can lend its original
                // carrier tag for equality with the exact null literal.
                if binary.operator() == Op::Equal
                    && [(left, right), (right, left)]
                        .into_iter()
                        .any(|(reference, null)| {
                            if !matches!(
                                source.nodes()[null].source(),
                                ExpressionNodeSourceV1::Literal(
                                    super::super::ResolvedLiteralSourceV1::Null
                                )
                            ) {
                                return false;
                            }
                            match (reference_proofs.get(&reference), classes[reference]) {
                                (
                                    Some(CheckedExpressionReferenceV1::FiniteEntry {
                                        read,
                                        exclusion: None,
                                    }),
                                    Leaf::Value(Class::Opaque),
                                ) => {
                                    read.null_compare_v1().is_some_and(|original| {
                                        original.owner() == source.owner()
                                            && original.site() == node.site()
                                    }) && Rc::ptr_eq(read.requirement().source_plan(), source)
                                }
                                (
                                    Some(CheckedExpressionReferenceV1::DynamicInvocationResult(_)),
                                    Leaf::Value(Class::Dynamic | Class::Opaque),
                                ) => true,
                                // The same result compared where it is produced.
                                (None, Leaf::Value(Class::Dynamic)) => matches!(
                                    source.nodes()[reference].source(),
                                    ExpressionNodeSourceV1::MethodCall
                                ),
                                _ => false,
                            }
                        })
                {
                    let Ok(envelope) =
                        issue_dynamic_operator_execution_envelope_v1(DynamicOperatorDomainV1::new(
                            family,
                            DynamicOperatorValueClassV1::Dynamic,
                            DynamicOperatorValueClassV1::Null,
                        ))
                    else {
                        return None;
                    };
                    operations.push(Rc::new(CheckedExpressionOperationLoanV1 {
                        plan: Rc::clone(source),
                        node: index,
                        proof: CheckedExpressionOperationProofV1::Dynamic(Box::new([envelope])),
                    }));
                    continue;
                }
            }
            operations.push(qualify_comparison_operation_v1(source, index, classes, cores, &operations, references)?);
            continue;
        }
        let (lhs, rhs) = (
            classes[left].value_classes()?,
            classes[right].value_classes()?,
        );
        if !coverage.covers_arithmetic_domains_v1(
            classes[left] == Leaf::Value(Class::I64) && classes[right] == Leaf::Value(Class::I64),
            // A `+` that owns its result: joined Text or a checked carrier.
            binary.operator() == Op::Add
                && matches!(classes[index], Leaf::Value(Class::String | Class::Dynamic)),
        ) {
            return None;
        }
        let source_dynamic_sub = binary.operator() == ResolvedBinaryOperatorV1::Subtract
            && index == 0
            && classes.first() == Some(&Leaf::Value(Class::Dynamic))
            && lhs.iter().all(|class| class == Class::Dynamic)
            && rhs.iter().all(|class| class == Class::I64);
        if matches!(
            binary.operator(),
            ResolvedBinaryOperatorV1::Subtract
                | ResolvedBinaryOperatorV1::Divide
                | ResolvedBinaryOperatorV1::Modulo
        ) && !source_dynamic_sub
        {
            let needs_divisor = ExpressionScalarOperationLoanV1::original_integer_operator_law_v1(binary.operator())
                .is_some_and(|(_, needs_divisor)| needs_divisor);
            if !coverage.covers_scalar_arithmetic_v1(
                classes.first() == Some(&Leaf::Value(Class::I64)),
                classes[index] == Leaf::Value(Class::I64),
            ) || [binary.lhs(), binary.rhs()].iter().any(|site| {
                source
                    .nodes()
                    .iter()
                    .position(|node| node.site() == *site)
                    .is_none_or(|index| classes[index] != Leaf::Value(Class::I64))
            }) {
                return None;
            }
            let divisor_read = source
                .nodes()
                .iter()
                .position(|node| node.site() == binary.rhs())
                .and_then(|node| references.get(&node))
                .and_then(|reference| match reference {
                    CheckedExpressionReferenceV1::Scalar(read) => read.original_read(),
                    _ => None,
                })
                .filter(|read| read.exact_integer_value_v1().is_some())
                .cloned();
            let divisor = if needs_divisor {
                ExpressionScalarOperationLoanV1::proven_positive_divisor_v1(source, binary, divisor_read.as_ref())
            } else {
                None
            };
            let scalar = ExpressionScalarOperationLoanV1::issue_node_v1(
                Rc::clone(source),
                index,
                binary,
                divisor,
                divisor.and(divisor_read),
            )?;
            operations.push(Rc::new(CheckedExpressionOperationLoanV1 {
                plan: Rc::clone(source),
                node: index,
                proof: CheckedExpressionOperationProofV1::Scalar(scalar),
            }));
            continue;
        }
        let family = match binary.operator() {
            ResolvedBinaryOperatorV1::Add => DynamicOperatorFamilyV1::Add,
            ResolvedBinaryOperatorV1::Multiply => DynamicOperatorFamilyV1::Mul,
            ResolvedBinaryOperatorV1::Subtract if source_dynamic_sub => {
                DynamicOperatorFamilyV1::Sub
            }
            _ => return None,
        };
        let mut envelopes = Vec::new();
        for lhs in lhs.iter() {
            for rhs in rhs.iter() {
                let dynamic = lhs == Class::Dynamic || rhs == Class::Dynamic;
                let envelope =
                    issue_dynamic_operator_execution_envelope_v1(DynamicOperatorDomainV1::new(
                        family,
                        if dynamic {
                            tagged_domain(lhs)?
                        } else {
                            class_domain(lhs)?
                        },
                        if dynamic {
                            tagged_domain(rhs)?
                        } else {
                            class_domain(rhs)?
                        },
                    ))
                    .ok()?;
                if envelopes.iter().any(|previous: &&crate::mir::dynamic_operator_contract::VerifiedDynamicOperatorExecutionEnvelopeV1|
                    previous.normal_result() != envelope.normal_result()) { return None; }
                envelopes.push(envelope);
            }
        }
        let result = envelopes.first()?.normal_result();
        if matches!(result, DynamicOperatorNormalResultV1::OwnedStringValue
            | DynamicOperatorNormalResultV1::SelfContainedNonAliasingDynamicCarrier)
        {
            owned_results.push(index);
        }
        operations.push(Rc::new(CheckedExpressionOperationLoanV1 {
            plan: Rc::clone(source),
            node: index,
            proof: CheckedExpressionOperationProofV1::Dynamic(envelopes.into_boxed_slice()),
        }));
    }
    Some((operations, owned_results, logical))
}

/// A plain field read classified String materializes an owned copy: it is one more acquisition of the SAME ordered evaluation.
pub(super) fn owned_text_field_nodes_v1<'a>(
    source: &'a crate::mir::resolved_value_profile::expression_plan::ExpressionSourcePlanV1,
    order: &'a [usize],
    classes: &'a [Leaf],
    transferred: &'a BTreeSet<usize>,
) -> impl Iterator<Item = usize> + 'a {
    order.iter().copied().filter(move |node| !transferred.contains(node)
        && classes[*node] == Leaf::Value(Class::String)
        && matches!(source.nodes()[*node].source(), crate::mir::resolved_value_profile::expression_plan::ExpressionNodeSourceV1::Shape(
            crate::mir::resolved_semantics::BodyExpressionShapeV1::FieldAccess { .. })))
}
