//! Original append/read requirements over the sole named construction issuer.
//! No element class, transferable Home, live slot or provider capability is issued.
use super::named_array_requirement::{
    NamedArrayConstructionSourceV1, NamedArrayHolderSourceLoanV1, NamedArrayRequirementIssueV1,
};
use super::{
    OwnerSourceReadsV1, ResolvedLexicalRefV1, ResolvedLiteralSourceV1,
    ResolvedMethodCallReceiverSourceV1, SourceExprSiteV1, SourcePathSegmentV1,
    VerifiedResolvedMethodCallSourceV1,
};
use crate::analysis::brand_program_declaration_catalog::VerifiedBrandProgramDeclarationCatalogV1;
use crate::mir::core_method_op::CoreMethodOp;
use crate::mir::core_method_result_kind::lookup_core_method_result_row_v2;
use crate::parser::ParserOrdinaryBoxSourceCoverageV1;
use std::collections::BTreeSet;

mod array_literal;
mod local_groups;
pub(crate) use array_literal::{ArrayElementRefusalV1, ArrayLiteralElementV1, ArrayLiteralV1};

/// Read the manifest operation for a call whose Array receiver the caller proves.
pub(in crate::mir) fn named_array_core_method_op_v1(
    call: &VerifiedResolvedMethodCallSourceV1,
) -> Option<CoreMethodOp> {
    lookup_core_method_result_row_v2("ArrayBox", call.selector(), call.arity()).map(|row| row.op)
}

/// The checked element write an Array call names, by its contract row.
pub(in crate::mir) fn named_array_call_write_kind_v1(selector: &str, arity: u32) -> Option<crate::mir::ArrayElementWriteKind> {
    named_array_write_kind_v1(lookup_core_method_result_row_v2("ArrayBox", selector, arity)?.op)
}

/// The checked element write a contract operation is, for a local holder.
pub(in crate::mir) fn named_array_write_kind_v1(op: CoreMethodOp) -> Option<crate::mir::ArrayElementWriteKind> {
    use crate::mir::ArrayElementWriteKind as Kind;
    Some(match op {
        CoreMethodOp::ArrayPush => Kind::Push,
        CoreMethodOp::ArraySet => Kind::Set,
        CoreMethodOp::ArrayInsert => Kind::Insert,
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NamedArrayAppendOnlySourceIssueV1 {
    Construction(NamedArrayRequirementIssueV1),
    Declaration,
    SourceOrder,
    UnsupportedUse,
    Argument,
    CandidateSource,
    ValueSourceMissing { push: super::OwnedExprSiteV1 },
    IndexSource,
    Element(ArrayElementRefusalV1),
    HolderEscape {
        site: super::OwnedExprSiteV1,
        usage: NamedArrayHolderUseV1,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NamedArrayHolderUseV1 {
    Argument,
    Assignment,
    Capture,
    Return,
    Value,
}

/// How one written value is carried: a Text copy or a borrowed Dynamic
/// carrier. Its kind otherwise is its evaluation's.
#[derive(Default)]
struct ElementCarryV1 {
    text: bool,
    carrier_producer: Option<SourceExprSiteV1>,
}

/// A value the element evaluation does not take: an allocation (`new`, an
/// Array or a Map), a Local given another kind, or a value computed over a
/// call. Its group keeps its own routes.
fn keeps_own_route_v1(ledger: &OwnerSourceReadsV1<'_>, body_shape: Option<&super::VerifiedResolvedBodyShapeInventoryV1>, value: &SourceExprSiteV1) -> bool {
    use crate::mir::resolved_semantics::source_value_flow::SourceValueOriginV1;
    let binding = match ledger.variable_ref(value) {
        Some(ResolvedLexicalRefV1::Local(binding)) => Some(binding),
        _ => None,
    };
    let origin = match binding {
        Some(binding) => {
            let Some(origin) = ledger.lexical_read_origins_v1(value, binding)
                .and_then(|origins| SourceValueOriginV1::single_expression_v1(&origins).cloned()) else { return false };
            origin
        }
        None => value.clone(),
    };
    let collection = ledger.array_literal_source(&origin).is_some()
        || body_shape.is_some_and(|shape| matches!(shape.expression_shape(&origin),
            Some(super::BodyExpressionShapeV1::MapLiteral { .. })));
    let retyped = binding.and_then(|binding| {
        let declared = ledger.initializer_relations().find(|row| row.binding() == binding)?.initializer_site()?;
        Some(std::mem::discriminant(ledger.literal_source(declared)?)
            != std::mem::discriminant(ledger.literal_source(&origin)?))
    }).unwrap_or(false);
    let over_call = ledger.method_calls().any(|(call, _)| {
        let (call, value) = (call.node().segments(), value.node().segments());
        call.len() > value.len() && call.starts_with(value)
    });
    ledger.construction_source(&origin).is_some() || collection || retyped || over_call
}

impl ElementCarryV1 {
    fn of(proof: Option<&super::callable_source_ledger::CallableValueSourceV1<'_, '_, '_>>) -> Self {
        proof.map(|proof| Self {
            text: proof.is_text(),
            carrier_producer: proof.is_plain_carrier().then(|| proof.producer.clone()),
        }).unwrap_or_default()
    }
}

#[derive(Debug)]
pub(crate) struct NamedArrayAppendSourceV1 {
    call: SourceExprSiteV1,
    receiver: SourceExprSiteV1,
    candidate: SourceExprSiteV1,
    null_candidate: bool,
    text_copy: bool,
    /// An Array literal's Text element, written as that static text.
    has_text_marker: bool,
    carrier_producer: Option<SourceExprSiteV1>,
    map_binding: Option<super::BindingRefV1>,
    /// The write's own surface: a Push, or a Set or Insert at `index` (a
    /// method call's argument 0 or an index target's subscript).
    kind: crate::mir::ArrayElementWriteKind,
    producer: crate::mir::ArrayWriteProducerKind,
    index: Option<SourceExprSiteV1>,
    /// The element is a fresh Array literal, whose share moves into the slot.
    child: Option<std::rc::Rc<ArrayLiteralV1>>,
}
impl NamedArrayAppendSourceV1 {
    /// One write of `candidate`; the caller sets the facts its proof showed.
    fn write(
        call: SourceExprSiteV1, receiver: SourceExprSiteV1, candidate: SourceExprSiteV1,
        kind: crate::mir::ArrayElementWriteKind, producer: crate::mir::ArrayWriteProducerKind,
    ) -> Self {
        Self {
            call, receiver, candidate, kind, producer, index: None, null_candidate: false,
            text_copy: false, has_text_marker: false, carrier_producer: None,
            map_binding: None, child: None,
        }
    }
    pub(crate) fn call(&self) -> &SourceExprSiteV1 {
        &self.call
    }
    pub(crate) fn candidate(&self) -> &SourceExprSiteV1 {
        &self.candidate
    }
    pub(crate) fn receiver(&self) -> &SourceExprSiteV1 {
        &self.receiver
    }
    pub(crate) fn null_candidate(&self) -> bool {
        self.null_candidate
    }
    pub(crate) fn surface(&self) -> (crate::mir::ArrayElementWriteKind, crate::mir::ArrayWriteProducerKind) {
        (self.kind, self.producer)
    }
    pub(crate) fn index(&self) -> Option<&SourceExprSiteV1> {
        self.index.as_ref()
    }
    pub(crate) fn child(&self) -> Option<&std::rc::Rc<ArrayLiteralV1>> {
        self.child.as_ref()
    }
}

#[derive(Debug)]
pub(crate) struct NamedArrayReadSourceV1 {
    source: std::sync::Arc<VerifiedResolvedMethodCallSourceV1>,
    integer: Option<i64>,
}
impl NamedArrayReadSourceV1 {
    pub(crate) fn source(&self) -> &std::sync::Arc<VerifiedResolvedMethodCallSourceV1> {
        &self.source
    }
    pub(crate) fn receiver(&self) -> &SourceExprSiteV1 {
        self.source.receiver_site()
    }
    pub(crate) fn call(&self) -> &SourceExprSiteV1 {
        self.source.site()
    }
    pub(crate) fn index(&self) -> &SourceExprSiteV1 {
        self.source.arguments()[0].site()
    }
    pub(crate) fn integer(&self) -> Option<i64> {
        self.integer
    }
}

/// Complete original holder use requirements, conditional on producer and
/// provider verification. Future appends are retained, not read-liveness evidence.
#[derive(Debug)]
pub(crate) struct NamedArrayAppendOnlySourceV1 {
    construction: NamedArrayConstructionSourceV1,
    appends: Box<[NamedArrayAppendSourceV1]>,
    reads: Box<[NamedArrayReadSourceV1]>,
    counts: Box<[std::sync::Arc<VerifiedResolvedMethodCallSourceV1>]>,
    returned_values: Box<[SourceExprSiteV1]>,
    counted_local: bool,
}
impl NamedArrayAppendOnlySourceV1 {
    /// One counted slot class covers the entire holder.
    pub(in crate::mir) fn has_counted_map_appends(
        ledger: &OwnerSourceReadsV1<'_>,
        binding: super::BindingRefV1,
        lends_map: impl Fn(&SourceExprSiteV1, &VerifiedResolvedMethodCallSourceV1) -> bool,
    ) -> bool {
        let mut pushes = ledger.method_calls().filter(|(_, call)| {
            call.receiver()
                == ResolvedMethodCallReceiverSourceV1::Lexical(ResolvedLexicalRefV1::Local(binding))
                && named_array_core_method_op_v1(call) == Some(CoreMethodOp::ArrayPush)
        });
        pushes.next().is_some_and(|(site, call)| lends_map(site, call))
            && pushes.all(|(site, call)| lends_map(site, call))
    }

    pub(crate) fn construction(&self) -> &NamedArrayConstructionSourceV1 {
        &self.construction
    }
    pub(crate) fn appends(&self) -> &[NamedArrayAppendSourceV1] {
        &self.appends
    }
    pub(crate) fn reads(&self) -> &[NamedArrayReadSourceV1] {
        &self.reads
    }

    pub(crate) fn has_text_marker_v1(&self, call: &SourceExprSiteV1) -> bool {
        self.appends.iter().any(|row| row.call() == call && row.has_text_marker)
    }

    pub(crate) fn has_count_v1(&self, site: &SourceExprSiteV1) -> bool {
        self.counts.iter().any(|read| read.site() == site)
    }

    pub(crate) fn has_appends(&self) -> bool {
        !self.appends.is_empty()
    }

    pub(crate) fn is_text_copy(&self) -> bool {
        self.has_appends() && self.appends.iter().all(|append| append.text_copy)
    }

    pub(crate) fn carrier_producer_v1(&self, call: &SourceExprSiteV1) -> Option<&SourceExprSiteV1> {
        self.appends.iter().find(|row| row.call() == call)?.carrier_producer.as_ref()
    }

    pub(crate) fn is_counted_map_append_v1(&self) -> bool {
        self.has_appends() && self.appends.iter().all(|append| append.map_binding.is_some())
    }

    pub(crate) fn append_map_binding_v1(&self, site: &SourceExprSiteV1) -> Option<super::BindingRefV1> {
        self.appends.iter().find(|append| append.call() == site)?.map_binding
    }

    pub(crate) fn is_value_append(&self) -> bool {
        self.has_appends()
            && self.appends.iter().all(|append| append.text_copy || append.carrier_producer.is_some())
    }

    /// The write row of `call`: its surface and, for Set and Insert, its index.
    pub(crate) fn write_row_v1(&self, call: &SourceExprSiteV1) -> Option<&NamedArrayAppendSourceV1> {
        self.appends.iter().find(|append| append.call() == call)
    }

    pub(crate) fn is_counted_local_v1(&self) -> bool { self.counted_local }

    /// Every write of this holder moves a child Array into a slot.
    pub(crate) fn holds_arrays_v1(&self) -> bool {
        self.appends.iter().any(|append| append.child.is_some())
    }

    pub(crate) fn append_candidate_v1(&self, call: &SourceExprSiteV1) -> Option<&SourceExprSiteV1> {
        self.appends
            .iter()
            .find(|row| row.call() == call)
            .map(NamedArrayAppendSourceV1::candidate)
    }

    pub(crate) fn append_candidate_is_null_v1(&self, call: &SourceExprSiteV1) -> Option<bool> {
        self.appends
            .iter()
            .find(|row| row.call() == call)
            .map(NamedArrayAppendSourceV1::null_candidate)
    }

    pub(crate) fn issue(
        ledger: &OwnerSourceReadsV1<'_>,
        read: &VerifiedResolvedMethodCallSourceV1,
        ordinary: &ParserOrdinaryBoxSourceCoverageV1,
        brands: &VerifiedBrandProgramDeclarationCatalogV1,
    ) -> Result<Self, NamedArrayAppendOnlySourceIssueV1> {
        let construction = NamedArrayConstructionSourceV1::issue(ledger, read, ordinary, brands)
            .map_err(NamedArrayAppendOnlySourceIssueV1::Construction)?;
        Self::issue_for_construction_with_read_v1(
            ledger,
            construction,
            ordinary,
            brands,
            Some(read),
            None,
            None,
            &|_| None,
            &|_| None,
            Default::default(),
        )
    }

    /// Issue the local counted representation for complete groups only.
    /// All holders of a group are built before any loan can be observed.
    pub(crate) fn issue_local_groups_v1<'row>(
        ledger: &OwnerSourceReadsV1<'_>,
        body_shape: &super::VerifiedResolvedBodyShapeInventoryV1,
        ordinary: &ParserOrdinaryBoxSourceCoverageV1,
        brands: &VerifiedBrandProgramDeclarationCatalogV1,
        eligible: &impl Fn(&NamedArrayConstructionSourceV1) -> bool,
        text_requirement: &impl Fn(
            &SourceExprSiteV1,
        ) -> Option<&'row super::NamedArrayConstructionRequirementV1>,
        core_result: &impl Fn(
            &SourceExprSiteV1,
        ) -> Option<&'row super::VerifiedResolverCoreMethodCallableContractV1>,
        result_sources: super::CallableValueResultSourcesV1<'_, '_>,
    ) -> Result<Vec<NamedArrayHolderSourceLoanV1>, String> {
        let mut loans = Vec::new();
        for group in local_groups::closed_groups(ledger, body_shape, ordinary, brands, eligible) {
            if let Some(refusal) = array_literal::index_refusal(ledger, body_shape, &group) {
                return Err(refusal);
            }
            let issued = group.iter().cloned().map(|(construction, uses, shares)| {
                    let source = Self::issue_for_construction_with_read_v1(
                        ledger, construction, ordinary, brands, None, Some(body_shape),
                        Some((&uses, &shares)), text_requirement, core_result, result_sources,
                    )?;
                    Ok(NamedArrayHolderSourceLoanV1::from_append_only(
                        source.construction.clone(), std::rc::Rc::new(source),
                    ))
                }).collect::<Result<Vec<_>, NamedArrayAppendOnlySourceIssueV1>>();
            match issued {
                Ok(issued) => loans.extend(issued),
                // A group without Array elements keeps its own routes.
                Err(issue) => if let Some(refusal) =
                    array_literal::element_refusal(ledger, &group, &issue) {
                    return Err(refusal);
                },
            }
        }
        Ok(loans)
    }

    /// Complete original uses for a named Array even when it has no Get.
    /// This is source membership only; Dynamic result ownership is checked at
    /// the candidate's canonical producer and physical consumer.
    pub(crate) fn issue_for_construction_v1<'row>(
        ledger: &OwnerSourceReadsV1<'_>,
        construction: NamedArrayConstructionSourceV1,
        ordinary: &ParserOrdinaryBoxSourceCoverageV1,
        brands: &VerifiedBrandProgramDeclarationCatalogV1,
        body_shape: &super::VerifiedResolvedBodyShapeInventoryV1,
        text_requirement: &impl Fn(
            &SourceExprSiteV1,
        ) -> Option<&'row super::NamedArrayConstructionRequirementV1>,
        core_result: &impl Fn(
            &SourceExprSiteV1,
        ) -> Option<&'row super::VerifiedResolverCoreMethodCallableContractV1>,
        result_sources: super::CallableValueResultSourcesV1<'_, '_>,
    ) -> Result<Self, NamedArrayAppendOnlySourceIssueV1> {
        Self::issue_for_construction_with_read_v1(
            ledger,
            construction,
            ordinary,
            brands,
            None,
            Some(body_shape),
            None,
            text_requirement,
            core_result,
            result_sources,
        )
    }

    fn issue_for_construction_with_read_v1<'row>(
        ledger: &OwnerSourceReadsV1<'_>,
        construction: NamedArrayConstructionSourceV1,
        ordinary: &ParserOrdinaryBoxSourceCoverageV1,
        brands: &VerifiedBrandProgramDeclarationCatalogV1,
        required_read: Option<&VerifiedResolvedMethodCallSourceV1>,
        body_shape: Option<&super::VerifiedResolvedBodyShapeInventoryV1>,
        local_uses: Option<(&BTreeSet<SourceExprSiteV1>, &BTreeSet<SourceExprSiteV1>)>,
        text_requirement: &impl Fn(
            &SourceExprSiteV1,
        ) -> Option<&'row super::NamedArrayConstructionRequirementV1>,
        core_result: &impl Fn(
            &SourceExprSiteV1,
        ) -> Option<&'row super::VerifiedResolverCoreMethodCallableContractV1>,
        result_sources: super::CallableValueResultSourcesV1<'_, '_>,
    ) -> Result<Self, NamedArrayAppendOnlySourceIssueV1> {
        use NamedArrayAppendOnlySourceIssueV1 as E;
        let foreign = || E::Construction(NamedArrayRequirementIssueV1::ForeignCall);
        if construction.owner() != ledger.owner() {
            return Err(foreign());
        }
        let validate = if local_uses.is_some() {
            NamedArrayConstructionSourceV1::issue_allocation_v1
        } else {
            NamedArrayConstructionSourceV1::issue_for_binding
        };
        match validate(ledger, construction.binding(), ordinary, brands) {
            Ok(identity) if identity == construction => {}
            Err(issue @ NamedArrayRequirementIssueV1::ReassignedReceiver) => {
                return Err(E::Construction(issue));
            }
            _ => return Err(foreign()),
        }
        let binding = construction.binding();
        let initializer = ledger
            .initializer_relations()
            .find(|row| row.binding() == binding)
            .ok_or(E::Declaration)?;
        if ledger.declaration_binding(initializer.declaration_site()) != Some(binding) {
            return Err(E::Declaration);
        }
        let direct_calls = || ledger.method_calls().filter(|(_, call)| {
            if let Some((uses, _)) = &local_uses {
                uses.contains(call.receiver_site())
            } else {
                call.receiver()
                    == ResolvedMethodCallReceiverSourceV1::Lexical(ResolvedLexicalRefV1::Local(binding))
            }
        });
        // What a slot holds, only the write's own evaluation says: a value
        // read back out of the holder is borrowed.
        let result_sources = super::CallableValueResultSourcesV1 {
            array_holder: Some(binding), ..result_sources };
        let original_values: std::collections::BTreeMap<_, _> = direct_calls()
            .filter(|(_, call)| {
                body_shape.is_some() && named_array_core_method_op_v1(call) == Some(CoreMethodOp::ArrayPush)
            })
            .map(|(site, call)| {
                let proof = call.arguments().first()
                    .and_then(|argument| ledger.value_source_at(argument.site(), core_result, result_sources));
                (site, proof)
            })
            .collect();
        let map_holder = Self::has_counted_map_appends(ledger, binding, |site, _| {
            original_values.get(site).and_then(Option::as_ref)
                .is_some_and(|source| source.builtin_map_lender(ledger).is_some())
        });
        let construction_order = match SourcePathSegmentV1::root_statement(construction.construction().node().segments()) {
            Some((order, [SourcePathSegmentV1::Initializer(_)])) => Some(order),
            _ if map_holder => None,
            _ => return Err(E::SourceOrder),
        };
        let value_holder = (local_uses.is_some() && !map_holder) ||
            original_values.values().any(|proof| {
                proof.as_ref().is_some_and(|proof| proof.is_text() || proof.is_plain_carrier())
            })
            || direct_calls().any(|(site, _)| {
                text_requirement(site).is_some_and(|proof| proof.binding() == binding)
            });
        let mut receivers = BTreeSet::new();
        let mut appends = Vec::new();
        // An Array literal's elements are its LiteralAppend rows, proved by the
        // same value rule as the other writes. A Text element is a static
        // literal: it owns no temporary.
        if let Some(elements) = construction.literal_elements() {
            if local_uses.is_none() {
                return Err(foreign());
            }
            for element in elements {
                if let Some(child) = ArrayLiteralV1::prove(ledger, element).map_err(E::Element)? {
                    appends.push(NamedArrayAppendSourceV1 {
                        child: Some(child),
                        ..NamedArrayAppendSourceV1::write(element.clone(), construction.construction().clone(), element.clone(),
                            crate::mir::ArrayElementWriteKind::LiteralAppend, crate::mir::ArrayWriteProducerKind::Literal)
                    });
                    continue;
                }
                let value = ledger.value_source_at(element, core_result, result_sources);
                // A Local that holds a String constant lends that constant: the
                // element is the text of the definition its value came from.
                let definition = value.as_ref().filter(|proof| proof.is_text()).map(|proof| &proof.producer);
                // Which text it is, the element's evaluation says.
                let text = matches!(ledger.literal_source(definition.unwrap_or(element)),
                    Some(super::ResolvedLiteralSourceV1::String(_)));
                // Which values a slot takes, the element's evaluation decides.
                if keeps_own_route_v1(ledger, body_shape, element) {
                    return Err(E::ValueSourceMissing {
                        push: super::OwnedExprSiteV1::new(ledger.owner(), element.clone()),
                    });
                }
                appends.push(NamedArrayAppendSourceV1 {
                    text_copy: text,
                    ..NamedArrayAppendSourceV1::write(element.clone(), construction.construction().clone(), element.clone(),
                        crate::mir::ArrayElementWriteKind::LiteralAppend, crate::mir::ArrayWriteProducerKind::Literal)
                });
            }
        }
        let mut reads = Vec::new();
        let mut counts = Vec::new();
        for (site, call) in direct_calls() {
            if call.owner() != ledger.owner()
                || call.site() != site
                || !matches!((ledger.variable_ref(call.receiver_site()), call.receiver()),
                    (Some(lexical @ ResolvedLexicalRefV1::Local(_)), ResolvedMethodCallReceiverSourceV1::Lexical(receiver))
                        if lexical == receiver)
                || !receivers.insert(call.receiver_site().clone())
            {
                return Err(E::UnsupportedUse);
            }
            let op = named_array_core_method_op_v1(call);
            // A counted local holder also takes Set and Insert: index, then
            // value. Their contract rows fix the arity the call resolved with.
            let indexed = local_uses.is_some()
                && matches!(op, Some(CoreMethodOp::ArraySet | CoreMethodOp::ArrayInsert));
            let (index_argument, argument) = match call.arguments() {
                [argument] if argument.ordinal() == 0 && call.arity() == 1 => (None, Some(argument)),
                arguments if indexed && arguments.len() == call.arity() as usize
                    && arguments.iter().zip(0..).all(|(argument, ordinal)| argument.ordinal() == ordinal) =>
                    (arguments.first(), arguments.last()),
                [] if value_holder && op == Some(CoreMethodOp::ArrayLen) && call.arity() == 0 => (None, None),
                _ => return Err(E::Argument),
            };
            let segments = site.node().segments();
            // Callable method observations may retain the function-body root
            // prefix; compare the top-level body ordinal from the same path
            // instead of requiring it to occupy segment zero.
            let direct_order = segments.iter().find_map(|segment| match segment {
                SourcePathSegmentV1::Body(order) | SourcePathSegmentV1::ProgramBody(order) => Some(*order),
                _ => None,
            });
            let enclosing_loop_orders: BTreeSet<_> =
                ledger
                    .loop_sites()
                    .filter(|loop_site| {
                        ledger.resolved_loop_source(loop_site).is_ok()
                            && ledger.resolved_loop_placement(loop_site, site).is_ok_and(
                                |placement| placement == Some(super::ResolvedLoopPlacementV1::Body),
                            )
                    })
                    .filter_map(|loop_site| {
                        loop_site
                            .node()
                            .segments()
                            .iter()
                            .find_map(|segment| match segment {
                                SourcePathSegmentV1::Body(order) | SourcePathSegmentV1::ProgramBody(order) => Some(*order),
                                _ => None,
                            })
                    })
                    .collect();
            let order = direct_order.or_else(|| {
                (enclosing_loop_orders.len() == 1)
                    .then(|| *enclosing_loop_orders.iter().next().expect("one loop order"))
            });
            if map_holder {
                if !ledger.read_reaches_initializer_v1(call.receiver_site(), binding, construction.construction()) {
                    return Err(E::SourceOrder);
                }
            } else if !matches!((order, construction_order), (Some(order), Some(new)) if order > new) {
                return Err(E::SourceOrder);
            }
            let op = op.ok_or(E::UnsupportedUse)?;
            match op {
                CoreMethodOp::ArrayPush => {
                    let argument = argument.ok_or(E::Argument)?;
                    // Nested branches and loops remain eligible only when the
                    // resolver inventory ties this exact call expression to a
                    // source statement. The top-level Body ordinal above
                    // preserves ordering relative to the original New.
                    if ledger
                        .source_site_inventory()
                        .containing_statement(site)
                        .is_none()
                    {
                        return Err(E::SourceOrder);
                    }
                    // Only a local holder owns child Arrays.
                    let child = match local_uses {
                        Some(_) => ArrayLiteralV1::prove(ledger, argument.site()).map_err(E::Element)?,
                        None => None,
                    };
                    if child.is_some() {
                        appends.push(NamedArrayAppendSourceV1 {
                            child,
                            ..NamedArrayAppendSourceV1::write(site.clone(), call.receiver_site().clone(), argument.site().clone(),
                                crate::mir::ArrayElementWriteKind::Push, crate::mir::ArrayWriteProducerKind::MethodCall)
                        });
                        continue;
                    }
                    let has_text_marker = text_requirement(site).is_some_and(|proof| {
                        proof.owner() == construction.owner()
                            && proof.construction() == construction.construction()
                            && proof.binding() == construction.binding()
                            && proof.call() == site
                            && proof.argument() == argument.site()
                    });
                    let argument_source = ledger.value_source_at(argument.site(), &|_| None, Default::default());
                    let direct_null = argument_source.as_ref()
                        .is_some_and(|proof| proof.producer == proof.use_site && proof.is_null());
                    let proof = original_values.get(site).and_then(Option::as_ref);
                    let text_copy = has_text_marker || proof.is_some_and(|proof| proof.is_text());
                    let carrier_producer = proof.filter(|proof| proof.is_plain_carrier())
                        .map(|proof| proof.producer.clone());
                    let map_binding = if map_holder {
                        proof.and_then(|proof| proof.builtin_map_lender(ledger))
                    } else {
                        None
                    };
                    if local_uses.is_some() && !text_copy && carrier_producer.is_none()
                        && keeps_own_route_v1(ledger, body_shape, argument.site())
                    {
                        return Err(E::ValueSourceMissing {
                            push: super::OwnedExprSiteV1::new(ledger.owner(), site.clone()),
                        });
                    }
                    // A counted local takes any value its evaluation accepts.
                    let null_candidate =
                        match (local_uses.is_some() || text_copy || carrier_producer.is_some() || map_binding.is_some(), direct_null, ledger.method_call(argument.site())) {
                            (true, _, _) => false,
                            (false, true, None) => true,
                            (false, false, Some(child)) if child.receiver() != call.receiver() => {
                                false
                            }
                            _ if body_shape.is_some() => {
                                return Err(E::ValueSourceMissing {
                                    push: super::OwnedExprSiteV1::new(ledger.owner(), site.clone()),
                                });
                            }
                            _ => return Err(E::CandidateSource),
                        };
                    appends.push(NamedArrayAppendSourceV1 {
                        null_candidate,
                        text_copy,
                        has_text_marker,
                        carrier_producer,
                        map_binding,
                        ..NamedArrayAppendSourceV1::write(site.clone(), call.receiver_site().clone(), argument.site().clone(),
                            crate::mir::ArrayElementWriteKind::Push, crate::mir::ArrayWriteProducerKind::MethodCall)
                    });
                }
                CoreMethodOp::ArraySet | CoreMethodOp::ArrayInsert => {
                    let (index, value) = (index_argument.ok_or(E::Argument)?, argument.ok_or(E::Argument)?);
                    // A Set or Insert has no value: it is the statement itself,
                    // never an argument or an operand.
                    if ledger.source_site_inventory().containing_statement(site)
                        .is_none_or(|statement| statement.node() != site.node())
                    {
                        return Err(E::UnsupportedUse);
                    }
                    if local_uses.is_some() && ledger.array_literal_source(value.site()).is_some() {
                        return Err(E::Element(ArrayElementRefusalV1::IndexedWrite));
                    }
                    // The index is a proved integer. A Set value takes the
                    // same element classes as a Push; Insert stays I64.
                    let proof = |operand: &SourceExprSiteV1| ledger
                        .value_source_at(operand, core_result, result_sources);
                    let element = ElementCarryV1::of(proof(value.site()).as_ref());
                    if !proof(index.site()).is_some_and(|proof| proof.is_integer())
                        || (op == CoreMethodOp::ArrayInsert && !proof(value.site()).is_some_and(|proof| proof.is_integer()))
                        || keeps_own_route_v1(ledger, body_shape, value.site())
                    {
                        return Err(E::ValueSourceMissing {
                            push: super::OwnedExprSiteV1::new(ledger.owner(), site.clone()),
                        });
                    }
                    let kind = named_array_write_kind_v1(op).ok_or(E::UnsupportedUse)?;
                    appends.push(NamedArrayAppendSourceV1 {
                        text_copy: element.text,
                        carrier_producer: element.carrier_producer,
                        index: Some(index.site().clone()),
                        ..NamedArrayAppendSourceV1::write(site.clone(), call.receiver_site().clone(), value.site().clone(),
                            kind, crate::mir::ArrayWriteProducerKind::MethodCall)
                    });
                }
                CoreMethodOp::ArrayGet => {
                    let argument = argument.ok_or(E::Argument)?;
                    // A typed slot read remains a borrowed, direct-argument use.
                    // A plain value read acquires its own result.
                    if !map_holder && !value_holder && (segments.len() < 2
                        || (!segments[1..]
                            .iter()
                            .all(|segment| matches!(segment, SourcePathSegmentV1::Argument(_)))
                            && !ledger.method_calls().any(|(_, parent)| {
                                parent
                                    .arguments()
                                    .iter()
                                    .any(|argument| argument.site() == site)
                            })))
                    {
                        return Err(E::SourceOrder);
                    }
                    // A plain value read acquires its own result, but no
                    // consumer takes that result as the function's return
                    // value: refuse it here, where the use is known.
                    if value_holder && body_shape.is_some_and(|shape| shape.return_value_sites().any(|value| value == site)) {
                        return Err(E::UnsupportedUse);
                    }
                    let integer = match ledger.literal_source(argument.site()) {
                        Some(ResolvedLiteralSourceV1::Integer(integer)) => Some(*integer),
                        None if value_holder => None,
                        _ => return Err(E::IndexSource),
                    };
                    let source = ledger
                        .method_call_source_v1(site)
                        .ok_or(E::UnsupportedUse)?;
                    if !std::ptr::eq(source.as_ref(), call) {
                        return Err(E::UnsupportedUse);
                    }
                    reads.push(NamedArrayReadSourceV1 {
                        source: std::sync::Arc::clone(source),
                        integer,
                    });
                }
                CoreMethodOp::ArrayLen if value_holder => {
                    let original = ledger.method_call_source_v1(site).ok_or(E::UnsupportedUse)?;
                    if !std::ptr::eq(original.as_ref(), call) {
                        return Err(E::UnsupportedUse);
                    }
                    counts.push(std::sync::Arc::clone(original));
                }
                _ => return Err(E::UnsupportedUse),
            }
        }
        // A counted local holder also takes plain index assignments
        // (`values[i] = v`): a Set whose index and value are proved integers.
        if let (Some((uses, _)), Some(shape)) = (&local_uses, body_shape) {
            for assignment in shape.assignment_sources() {
                let Some(super::ResolvedAssignmentTargetV1::IndexWrite { receiver }) =
                    ledger.assignment_target(assignment.target_site())
                else {
                    continue;
                };
                if !uses.contains(receiver) {
                    continue;
                }
                if assignment.form() != super::assignment_source::ResolvedAssignmentFormV1::Plain
                    || ledger.variable_ref(receiver) != Some(ResolvedLexicalRefV1::Local(binding))
                    || !receivers.insert(receiver.clone())
                {
                    return Err(E::UnsupportedUse);
                }
                let order = assignment.statement_site().node().segments().iter().find_map(|segment| match segment {
                    SourcePathSegmentV1::Body(order) | SourcePathSegmentV1::ProgramBody(order) => Some(*order),
                    _ => None,
                });
                if !matches!((order, construction_order), (Some(order), Some(new)) if order > new) {
                    return Err(E::SourceOrder);
                }
                let index = super::SourcePathV1::from_node(assignment.target_site().node())
                    .child(SourcePathSegmentV1::Argument(0)).expr();
                let site = SourceExprSiteV1::from_node(assignment.statement_site().node().clone());
                let proof = |operand: &SourceExprSiteV1| ledger
                    .value_source_at(operand, core_result, result_sources);
                let element = ElementCarryV1::of(proof(assignment.value_site()).as_ref());
                if !proof(&index).is_some_and(|proof| proof.is_integer())
                    || keeps_own_route_v1(ledger, body_shape, assignment.value_site())
                    // Of calls, an indexed assignment takes only an element read.
                    || ledger.method_call(assignment.value_site()).is_some()
                        && proof(assignment.value_site()).is_none()
                {
                    return Err(E::ValueSourceMissing {
                        push: super::OwnedExprSiteV1::new(ledger.owner(), site),
                    });
                }
                appends.push(NamedArrayAppendSourceV1 {
                    text_copy: element.text,
                    carrier_producer: element.carrier_producer,
                    index: Some(index),
                    ..NamedArrayAppendSourceV1::write(site, receiver.clone(), assignment.value_site().clone(),
                        crate::mir::ArrayElementWriteKind::Set, crate::mir::ArrayWriteProducerKind::IndexAssignment)
                });
            }
        }
        let returned_values: Vec<_> = if let Some(shape) = body_shape {
            if shape.owner() != ledger.owner() {
                return Err(E::UnsupportedUse);
            }
            shape
                .return_value_sites()
                .filter(|site| {
                    if let Some((uses, _)) = &local_uses {
                        uses.contains(*site)
                    } else {
                        ledger.variable_ref(site) == Some(ResolvedLexicalRefV1::Local(binding))
                    }
                })
                .cloned()
                .collect()
        } else {
            Vec::new()
        };
        let escape = |site: &SourceExprSiteV1, usage| E::HolderEscape {
            site: super::OwnedExprSiteV1::new(ledger.owner(), site.clone()),
            usage,
        };
        let mut allowed_uses = receivers;
        if value_holder || map_holder {
            if let Some(site) = returned_values.first() {
                return Err(escape(site, NamedArrayHolderUseV1::Return));
            }
            if let Some(site) = ledger.binding_capture_site_v1(binding) {
                return Err(E::HolderEscape { site, usage: NamedArrayHolderUseV1::Capture });
            }
        } else {
            allowed_uses.extend(returned_values.iter().cloned());
        }
        let uncovered = if let Some((uses, shares)) = &local_uses {
            allowed_uses.extend(shares.iter().cloned());
            uses.difference(&allowed_uses).next()
        } else {
            first_uncovered_local_use(ledger, binding, &allowed_uses)
        };
        if let Some(site) = uncovered {
            let usage = if site.node().segments().iter().any(|segment|
                matches!(segment, SourcePathSegmentV1::Argument(_)))
            {
                NamedArrayHolderUseV1::Argument
            } else if site.node().segments().iter().any(|segment|
                matches!(segment, SourcePathSegmentV1::Initializer(_) | SourcePathSegmentV1::Value))
            {
                NamedArrayHolderUseV1::Assignment
            } else {
                NamedArrayHolderUseV1::Value
            };
            return Err(escape(site, usage));
        }
        // One slot class covers the holder: child Arrays, or plain values.
        if appends.iter().any(|append| append.child.is_some()) {
            let refused = if appends.iter().any(|append| append.child.is_none()) {
                Some(ArrayElementRefusalV1::MixedKinds)
            } else if appends.iter().any(|append| append.index.is_some()) {
                Some(ArrayElementRefusalV1::IndexedWrite)
            } else {
                None
            };
            if let Some(refused) = refused {
                return Err(E::Element(refused));
            }
            // A dropped read hands out no child, so nothing can observe or
            // keep it. A displayed one keeps the display's own refusal.
            let statements = || body_shape.into_iter().flat_map(|shape| shape.statements());
            for read in &reads {
                use crate::mir::resolved_semantics::BodyStatementShapeV1 as Statement;
                let node = read.source.site().node();
                if statements().any(|statement| matches!(statement,
                    Statement::SequenceItem { site } if site.node() == node)) {
                    continue;
                }
                return Err(if statements().any(|statement| matches!(statement,
                    Statement::Print { site, .. } if node.segments().starts_with(site.node().segments()))) {
                    E::UnsupportedUse
                } else {
                    E::Element(ArrayElementRefusalV1::ElementRead)
                });
            }
        }
        if required_read.is_some_and(|read| !reads.iter().any(|row| row.call() == read.site())) {
            return Err(E::UnsupportedUse);
        }
        // Each element keeps its own kind; only a returned Text holder is closed.
        if appends.iter().any(|append| append.text_copy) && !returned_values.is_empty()
        {
            return Err(E::CandidateSource);
        }
        // Deterministic source-site identity order only. This is neither
        // runtime append order nor dominance or a lower bound on array length.
        appends.sort_by(|a, b| a.call.cmp(&b.call));
        reads.sort_by(|a, b| a.call().cmp(b.call()));
        Ok(Self {
            construction,
            appends: appends.into_boxed_slice(),
            reads: reads.into_boxed_slice(),
            counts: counts.into_boxed_slice(),
            returned_values: returned_values.into_boxed_slice(),
            counted_local: local_uses.is_some(),
        })
    }
}

/// Complete original-use coverage, shared by element holders and empty transfers.
/// This is source membership only; Home availability remains on the SAME flow.
fn first_uncovered_local_use<'row>(
    ledger: &'row OwnerSourceReadsV1<'_>,
    binding: super::BindingRefV1,
    allowed: &BTreeSet<SourceExprSiteV1>,
) -> Option<&'row SourceExprSiteV1> {
    ledger.variable_refs().find_map(|(site, reference)| {
        (*reference == ResolvedLexicalRefV1::Local(binding) && !allowed.contains(site))
            .then_some(site)
    })
}

/// Original empty contents through one direct field transfer. This has no Home,
/// canonical field, runtime storage or End execution authority of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NamedArrayEmptyTransferSourceV1 {
    construction: NamedArrayConstructionSourceV1,
    assignment: super::ResolvedAssignmentSourceV1,
    destination: super::BindingRefV1,
    field: Box<str>,
}
impl NamedArrayEmptyTransferSourceV1 {
    pub(crate) fn issue(
        ledger: &OwnerSourceReadsV1<'_>,
        shape: &super::VerifiedResolvedBodyShapeInventoryV1,
        construction: &NamedArrayConstructionSourceV1,
    ) -> Option<Self> {
        use super::{BodyExpressionShapeV1 as Shape, ResolvedAssignmentTargetV1 as Target};
        let binding = construction.binding();
        if ledger.owner() != construction.owner()
            || shape.owner() != ledger.owner()
            || !ledger.uncaptured_binding(binding)
        {
            return None;
        }
        let mut uses = ledger.variable_refs().filter_map(|(site, reference)| {
            (*reference == ResolvedLexicalRefV1::Local(binding)).then_some(site)
        });
        let rhs = uses.next()?;
        if uses.next().is_some() {
            return None;
        }
        let mut assignments = shape
            .assignment_sources()
            .iter()
            .filter(|row| row.value_site() == rhs);
        let assignment = assignments.next()?;
        if assignments.next().is_some()
            || assignment.form() != super::ResolvedAssignmentFormV1::Plain
        {
            return None;
        }
        let Some((created, [SourcePathSegmentV1::Initializer(_)])) =
            SourcePathSegmentV1::root_statement(construction.construction().node().segments())
        else {
            return None;
        };
        let Some((transferred, [])) =
            SourcePathSegmentV1::root_statement(assignment.statement_site().node().segments())
        else {
            return None;
        };
        if transferred <= created {
            return None;
        }
        let Shape::FieldAccess { object, field, .. } =
            shape.expression_shape(assignment.target_site())?
        else {
            return None;
        };
        let ResolvedLexicalRefV1::Local(destination) = ledger.variable_ref(object)? else {
            return None;
        };
        if destination == binding
            || !ledger.uncaptured_binding(destination)
            || !matches!(ledger.assignment_target(assignment.target_site()), Some(Target::FieldWrite { receiver }) if receiver == object)
            || ledger.assignment_targets().any(|(_, target)| {
                matches!(target,
                Target::BindingRebind(actual) if *actual == binding || *actual == destination)
            })
        {
            return None;
        }
        let mut receivers = BTreeSet::new();
        for expression in shape.expressions() {
            let Shape::FieldAccess {
                site,
                object,
                field: accessed,
            } = expression
            else {
                continue;
            };
            if ledger.variable_ref(object) != Some(ResolvedLexicalRefV1::Local(destination)) {
                continue;
            }
            // No direct/nested read, second writer or method receiver for this
            // residence. Other fields acquire no scalar permission here.
            if accessed == field && site != assignment.target_site() {
                return None;
            }
            receivers.insert(object.clone());
        }
        if first_uncovered_local_use(ledger, binding, &BTreeSet::from([rhs.clone()])).is_some()
            || first_uncovered_local_use(ledger, destination, &receivers).is_some()
        {
            return None;
        }
        Some(Self {
            construction: construction.clone(),
            assignment: assignment.clone(),
            destination,
            field: field.clone(),
        })
    }
    pub(crate) fn matches_transfer(
        &self,
        construction: &NamedArrayConstructionSourceV1,
        assignment: &super::ResolvedAssignmentSourceV1,
        destination: super::BindingRefV1,
        field: &str,
    ) -> bool {
        self.construction == *construction
            && self.assignment == *assignment
            && self.destination == destination
            && self.field.as_ref() == field
    }
}
