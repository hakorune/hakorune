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

    /// `None` when `site` is not a fresh literal of constants and such
    /// literals; anything else keeps its own route.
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
