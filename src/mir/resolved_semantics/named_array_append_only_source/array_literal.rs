//! A fresh Array literal written as an Array element: its whole construction,
//! proved once here and read unchanged by lowering and every check. It names
//! no binding, so any position that takes one share of a new Array can use it.

use super::*;
use std::rc::Rc;

#[derive(Debug)]
pub(crate) enum ArrayLiteralElementV1 {
    /// A constant written into the slot: Integer, Bool, Float, null or Text.
    Constant(ResolvedLiteralSourceV1),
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

    /// `None` when `site` is not an Array literal.
    pub(super) fn prove(
        ledger: &OwnerSourceReadsV1<'_>,
        site: &SourceExprSiteV1,
    ) -> Result<Option<Rc<Self>>, ArrayElementRefusalV1> {
        use ResolvedLiteralSourceV1 as Literal;
        let Some(sites) = ledger.array_literal_source(site) else {
            return Ok(None);
        };
        let mut elements = Vec::with_capacity(sites.len());
        for element in sites {
            elements.push(match Self::prove(ledger, element)? {
                Some(child) => ArrayLiteralElementV1::Array(child),
                None => match ledger.literal_source(element) {
                    Some(
                        literal @ (Literal::Integer(_) | Literal::Bool(_) | Literal::Float(_)
                        | Literal::Null | Literal::String(_)),
                    ) => ArrayLiteralElementV1::Constant(literal.clone()),
                    _ => return Err(ArrayElementRefusalV1::ChildElementNotConstant),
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

/// Why an Array element which is itself an Array is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ArrayElementRefusalV1 {
    MixedKinds,
    SelfAppend,
    NamedArray,
    ElementRead,
    IndexedWrite,
    ChildElementNotConstant,
}

impl ArrayElementRefusalV1 {
    fn name(self) -> &'static str {
        match self {
            Self::MixedKinds => "mixed-kinds",
            Self::SelfAppend => "self-append",
            Self::NamedArray => "named-array",
            Self::ElementRead => "element-read-unbuilt",
            Self::IndexedWrite => "indexed-write-unbuilt",
            Self::ChildElementNotConstant => "child-element-not-constant",
        }
    }
}

/// The named refusal of a group whose uses could not be issued, only when an
/// Array is one of its element values. Other groups keep their own routes.
pub(super) fn element_refusal(
    ledger: &OwnerSourceReadsV1<'_>,
    shape: &crate::mir::resolved_semantics::VerifiedResolvedBodyShapeInventoryV1,
    ordinary: &ParserOrdinaryBoxSourceCoverageV1,
    brands: &VerifiedBrandProgramDeclarationCatalogV1,
    group: &[(NamedArrayConstructionSourceV1, BTreeSet<SourceExprSiteV1>, BTreeSet<SourceExprSiteV1>)],
    issue: &NamedArrayAppendOnlySourceIssueV1,
) -> Option<String> {
    use crate::mir::resolved_semantics::source_value_flow::SourceValueOriginV1;
    let used = |receiver: &SourceExprSiteV1| group.iter().any(|(_, uses, _)| uses.contains(receiver));
    let values = group.iter()
        .flat_map(|(construction, ..)| construction.literal_elements().into_iter().flatten())
        .chain(ledger.method_calls()
            .filter(|(_, call)| used(call.receiver_site()))
            .flat_map(|(_, call)| call.arguments().iter().map(|argument| argument.site())))
        .chain(shape.assignment_sources().iter()
            .filter(|row| matches!(ledger.assignment_target(row.target_site()),
                Some(crate::mir::resolved_semantics::ResolvedAssignmentTargetV1::IndexWrite { receiver }) if used(receiver)))
            .map(|row| row.value_site()));
    let (mut literal, mut named, mut own) = (false, false, false);
    for value in values {
        if ledger.array_literal_source(value).is_some() {
            literal = true;
            continue;
        }
        let Some(ResolvedLexicalRefV1::Local(binding)) = ledger.variable_ref(value) else { continue };
        let Some(origins) = ledger.lexical_read_origins_v1(value, binding) else { continue };
        let Some(origin) = SourceValueOriginV1::single_expression_v1(&origins) else { continue };
        if group.iter().any(|(construction, ..)| construction.construction() == origin) {
            own = true;
        } else if ledger.initializer_relations()
            .filter(|row| row.initializer_site() == Some(origin))
            .any(|row| NamedArrayConstructionSourceV1::issue_allocation_v1(
                ledger, row.binding(), ordinary, brands).is_ok())
        {
            named = true;
        }
    }
    let refusal = if own {
        ArrayElementRefusalV1::SelfAppend
    } else if named {
        ArrayElementRefusalV1::NamedArray
    } else if !literal {
        return None;
    } else if let NamedArrayAppendOnlySourceIssueV1::Element(refusal) = issue {
        *refusal
    } else {
        return Some(format!("[freeze:contract][array-element/holder-use]: {issue:?}"));
    };
    Some(format!("[freeze:contract][array-element/{}]", refusal.name()))
}
