//! A fresh Array literal written as an Array element: its whole construction,
//! proved once here and read unchanged by lowering and every check. It names
//! no binding, so any position that takes one share of a new Array can use it.

use super::*;
use std::rc::Rc;

#[derive(Debug)]
pub(crate) enum ArrayLiteralElementV1 {
    /// A constant written into the slot: Integer, Bool, Float, null or Text.
    Constant(ResolvedLiteralSourceV1),
    /// A leaf checked by the same evaluator as an outer literal element.
    Evaluated {
        literal: SourceExprSiteV1,
        element: SourceExprSiteV1,
    },
    /// Another fresh literal, whose one share moves into the slot.
    Array(Rc<ArrayLiteralV1>),
}

#[derive(Debug)]
pub(crate) struct ArrayLiteralV1 {
    elements: Box<[ArrayLiteralElementV1]>,
}

impl ArrayLiteralV1 {
    pub(crate) fn elements(&self) -> &[ArrayLiteralElementV1] {
        &self.elements
    }

    /// Do the slots own child Arrays? Never mixed with constants.
    pub(crate) fn holds_arrays(&self) -> bool {
        matches!(self.elements.first(), Some(ArrayLiteralElementV1::Array(_)))
    }

    /// `None` when `site` is not a fresh literal of constants and such
    /// literals; anything else keeps its own route.
    pub(super) fn prove(
        ledger: &OwnerSourceReadsV1<'_>,
        site: &SourceExprSiteV1,
        evaluated_leaves: bool,
    ) -> Result<Option<Rc<Self>>, ArrayElementRefusalV1> {
        use ResolvedLiteralSourceV1 as Literal;
        let Some(sites) = ledger.array_literal_source(site) else {
            return Ok(None);
        };
        let mut elements = Vec::with_capacity(sites.len());
        for element in sites {
            elements.push(match Self::prove(ledger, element, evaluated_leaves)? {
                Some(child) => ArrayLiteralElementV1::Array(child),
                None if evaluated_leaves => ArrayLiteralElementV1::Evaluated {
                    literal: site.clone(), element: element.clone(),
                },
                None => match ledger.literal_source(element) {
                    Some(
                        literal @ (Literal::Integer(_) | Literal::Bool(_) | Literal::Float(_)
                        | Literal::Null | Literal::String(_)),
                    ) => ArrayLiteralElementV1::Constant(literal.clone()),
                    _ => return Ok(None),
                },
            });
        }
        let arrays = elements.iter().filter(|element| matches!(element, ArrayLiteralElementV1::Array(_))).count();
        if arrays != 0 && arrays != elements.len() {
            return Err(ArrayElementRefusalV1::MixedKinds);
        }
        Ok(Some(Rc::new(Self { elements: elements.into_boxed_slice() })))
    }
}

impl ArrayLiteralElementV1 {
    pub(in crate::mir::resolved_semantics) fn expression_sites_v1(
        &self,
        sites: &mut Vec<(SourceExprSiteV1, SourceExprSiteV1)>,
    ) {
        match self {
            Self::Evaluated { literal, element } => sites.push((literal.clone(), element.clone())),
            Self::Array(child) => {
                for element in child.elements() {
                    element.expression_sites_v1(sites);
                }
            }
            Self::Constant(_) => {}
        }
    }
}

/// Why an Array element which is itself an Array is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ArrayElementRefusalV1 {
    MixedKinds,
    SelfAppend,
    ElementRead,
    IndexedWrite,
}

impl ArrayElementRefusalV1 {
    fn name(self) -> &'static str {
        match self {
            Self::MixedKinds => "mixed-kinds",
            Self::SelfAppend => "self-append",
            Self::ElementRead => "element-read-unbuilt",
            Self::IndexedWrite => "indexed-write-unbuilt",
        }
    }
}

/// Diagnose known source types even when a holder cannot issue an execution
/// route (for example, compound assignment). This grants no evaluation proof.
pub(super) fn check_index_classes<'core>(
    ledger: &OwnerSourceReadsV1<'_>,
    body: &super::super::VerifiedResolvedBodyShapeInventoryV1,
    uses: impl Fn(&SourceExprSiteV1) -> bool,
    core_result: &impl Fn(&SourceExprSiteV1) -> Option<&'core super::super::VerifiedResolverCoreMethodCallableContractV1>,
    result_sources: super::super::CallableValueResultSourcesV1<'_, '_>,
) -> Result<(), String> {
    use super::super::{CallableScalarKindV1 as Scalar, ResolvedAssignmentTargetV1};
    use crate::mir::resolved_value_profile::{
        expression_class::{require_integer_index, ExpressionValueClassV1 as Class},
        expression_plan as plans,
        expression_projection::{project_expression_type_v1, ExpressionLeafClassV1 as Leaf},
    };
    let reads = ledger.method_calls().filter(|(_, call)| uses(call.receiver_site())
        && matches!(named_array_core_method_op_v1(call),
            Some(CoreMethodOp::ArrayGet | CoreMethodOp::ArraySet | CoreMethodOp::ArrayInsert)))
        .filter_map(|(site, _)| {
            let call = ledger.method_call_source_v1(site)?;
            plans::owner_call_argument_expression_source_plan_v1(ledger, Some(body), call, 0).ok()
        });
    let writes = body.assignment_sources().iter().filter(|row| matches!(
        ledger.assignment_target(row.target_site()),
        Some(ResolvedAssignmentTargetV1::IndexWrite { receiver }) if uses(receiver)
    )).filter_map(|row| plans::index_write_subscript_expression_source_plan_v1(ledger, body, row).ok());
    for plan in reads.chain(writes) {
        let class = project_expression_type_v1(&plan, |index| {
            let site = plan.nodes()[index].site();
            let value = ledger.value_source_at(site, core_result, result_sources);
            match value.as_ref().and_then(|value| value.scalar_kind()) {
                Some(Scalar::Integer) => Leaf::Value(Class::I64),
                Some(Scalar::Bool) => Leaf::Value(Class::Bool),
                Some(Scalar::Null) => Leaf::Value(Class::Null),
                Some(Scalar::Float) => Leaf::Value(Class::F64),
                None if value.as_ref().is_some_and(|value| value.is_text()) => Leaf::Value(Class::String),
                None if ledger.construction_source(site).is_some_and(|new| new.class() != "IntegerBox")
                    || ledger.array_literal_source(site).is_some() =>
                    Leaf::Value(Class::BoxReference),
                None => Leaf::Unresolved,
            }
        });
        if let Some(class) = class {
            require_integer_index(class).map_err(String::from)?;
        }
    }
    Ok(())
}

/// The named refusal of a group whose uses could not be issued: a holder put
/// into itself, or an Array element use this round refuses. Every other group
/// keeps its own route.
pub(super) fn element_refusal(
    ledger: &OwnerSourceReadsV1<'_>,
    group: &[(NamedArrayConstructionSourceV1, BTreeSet<SourceExprSiteV1>, BTreeSet<SourceExprSiteV1>)],
    issue: &NamedArrayAppendOnlySourceIssueV1,
) -> Option<String> {
    use crate::mir::resolved_semantics::source_value_flow::SourceValueOriginV1;
    let own = group.iter()
        .flat_map(|(_, uses, _)| ledger.method_calls()
            .filter(|(_, call)| uses.contains(call.receiver_site())))
        .flat_map(|(_, call)| call.arguments().iter().map(|argument| argument.site()))
        .any(|value| {
            let Some(ResolvedLexicalRefV1::Local(binding)) = ledger.variable_ref(value) else { return false };
            let Some(origins) = ledger.lexical_read_origins_v1(value, binding) else { return false };
            SourceValueOriginV1::single_expression_v1(&origins).is_some_and(|origin|
                group.iter().any(|(construction, ..)| construction.construction() == origin))
        });
    let refusal = match issue {
        _ if own => ArrayElementRefusalV1::SelfAppend,
        NamedArrayAppendOnlySourceIssueV1::Element(refusal) => *refusal,
        _ => return None,
    };
    Some(format!("[freeze:contract][array-element/{}]", refusal.name()))
}
