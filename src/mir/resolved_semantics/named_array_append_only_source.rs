//! Original append/read requirements over the sole named construction issuer.
//! No element class, transferable Home, live slot or provider capability is issued.
use super::named_array_requirement::{
    NamedArrayConstructionSourceV1, NamedArrayRequirementIssueV1,
};
use super::{
    CallableSemanticSourceLedgerView, ResolvedLexicalRefV1, ResolvedLiteralSourceV1,
    ResolvedMethodCallReceiverSourceV1, SourceExprSiteV1, SourcePathSegmentV1,
    VerifiedResolvedMethodCallSourceV1,
};
use crate::analysis::brand_program_declaration_catalog::VerifiedBrandProgramDeclarationCatalogV1;
use crate::mir::core_method_op::CoreMethodOp;
use crate::mir::core_method_result_kind::lookup_core_method_result_row_v2;
use crate::parser::ParserOrdinaryBoxSourceCoverageV1;
use std::collections::BTreeSet;

/// Read the manifest operation for a call whose Array receiver the caller proves.
pub(in crate::mir) fn named_array_core_method_op_v1(
    call: &VerifiedResolvedMethodCallSourceV1,
) -> Option<CoreMethodOp> {
    lookup_core_method_result_row_v2("ArrayBox", call.selector(), call.arity()).map(|row| row.op)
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

#[derive(Debug)]
pub(crate) struct NamedArrayAppendSourceV1 {
    call: SourceExprSiteV1,
    receiver: SourceExprSiteV1,
    candidate: SourceExprSiteV1,
    null_candidate: bool,
    text_copy: bool,
    has_text_marker: bool,
    carrier_producer: Option<SourceExprSiteV1>,
    map_binding: Option<super::BindingRefV1>,
}
impl NamedArrayAppendSourceV1 {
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
        ledger: &CallableSemanticSourceLedgerView<'_>,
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
        self.has_appends() && self.appends.iter().all(|append| append.text_copy || append.carrier_producer.is_some())
    }

    pub(crate) fn is_counted_local_v1(&self) -> bool { self.counted_local }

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
        ledger: &CallableSemanticSourceLedgerView<'_>,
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
            false,
            &|_| None,
            &|_| None,
            Default::default(),
        )
    }

    /// Complete original uses for a named Array even when it has no Get.
    /// This is source membership only; Dynamic result ownership is checked at
    /// the candidate's canonical producer and physical consumer.
    pub(crate) fn issue_for_construction_v1<'row>(
        ledger: &CallableSemanticSourceLedgerView<'_>,
        construction: NamedArrayConstructionSourceV1,
        ordinary: &ParserOrdinaryBoxSourceCoverageV1,
        brands: &VerifiedBrandProgramDeclarationCatalogV1,
        body_shape: &super::VerifiedResolvedBodyShapeInventoryV1,
        allow_counted: bool,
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
            allow_counted,
            text_requirement,
            core_result,
            result_sources,
        )
    }

    fn issue_for_construction_with_read_v1<'row>(
        ledger: &CallableSemanticSourceLedgerView<'_>,
        construction: NamedArrayConstructionSourceV1,
        ordinary: &ParserOrdinaryBoxSourceCoverageV1,
        brands: &VerifiedBrandProgramDeclarationCatalogV1,
        required_read: Option<&VerifiedResolvedMethodCallSourceV1>,
        body_shape: Option<&super::VerifiedResolvedBodyShapeInventoryV1>,
        allow_counted: bool,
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
        let local_uses = body_shape.filter(|_| allow_counted)
            .and_then(|shape| local_allocation_uses(ledger, shape, &construction, ordinary, brands));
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
        let original_values: std::collections::BTreeMap<_, _> = direct_calls().filter_map(|(site, call)| {
            if body_shape.is_none() || named_array_core_method_op_v1(call) != Some(CoreMethodOp::ArrayPush) {
                return None;
            }
            let proof = ledger.value_source_at(call.arguments().first()?.site(), core_result, result_sources)?;
            Some((site, proof))
        }).collect();
        let map_holder = Self::has_counted_map_appends(ledger, binding, |site, _| {
            original_values.get(site).is_some_and(|source| source.builtin_map_lender(ledger).is_some())
        });
        let construction_order = match construction.construction().node().segments() {
            [SourcePathSegmentV1::Body(order), SourcePathSegmentV1::Initializer(_)] => Some(*order),
            _ if map_holder => None,
            _ => return Err(E::SourceOrder),
        };
        let value_holder = (local_uses.is_some() && !map_holder) ||
            original_values.values().any(|proof| proof.is_text() || proof.is_plain_carrier())
            || direct_calls().any(|(site, _)| {
                text_requirement(site).is_some_and(|proof| proof.binding() == binding)
            });
        let mut receivers = BTreeSet::new();
        let mut appends = Vec::new();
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
            let argument = match call.arguments() {
                [argument] if argument.ordinal() == 0 && call.arity() == 1 => Some(argument),
                [] if value_holder && op == Some(CoreMethodOp::ArrayLen) && call.arity() == 0 => None,
                _ => return Err(E::Argument),
            };
            let segments = site.node().segments();
            // Callable method observations may retain the function-body root
            // prefix; compare the top-level body ordinal from the same path
            // instead of requiring it to occupy segment zero.
            let direct_order = segments.iter().find_map(|segment| match segment {
                SourcePathSegmentV1::Body(order) => Some(*order),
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
                                SourcePathSegmentV1::Body(order) => Some(*order),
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
                    let proof = original_values.get(site);
                    let text_copy = has_text_marker || proof.is_some_and(|proof| proof.is_text());
                    let carrier_producer = proof.filter(|proof| proof.is_plain_carrier())
                        .map(|proof| proof.producer.clone());
                    let map_binding = if map_holder {
                        proof.and_then(|proof| proof.builtin_map_lender(ledger))
                    } else {
                        None
                    };
                    let null_candidate =
                        match (text_copy || carrier_producer.is_some() || map_binding.is_some(), direct_null, ledger.method_call(argument.site())) {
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
                        call: site.clone(),
                        receiver: call.receiver_site().clone(),
                        candidate: argument.site().clone(),
                        null_candidate,
                        text_copy,
                        has_text_marker,
                        carrier_producer,
                        map_binding,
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
        if required_read.is_some_and(|read| !reads.iter().any(|row| row.call() == read.site())) {
            return Err(E::UnsupportedUse);
        }
        if appends.iter().any(|append| append.text_copy)
            && (appends.iter().any(|append| !append.text_copy && append.carrier_producer.is_none()) || !returned_values.is_empty())
        {
            return Err(E::CandidateSource);
        }
        // Deterministic source-site identity order only. This is neither
        // runtime append order nor dominance or a lower bound on array length.
        appends.sort_by(|a, b| a.call.cmp(&b.call));
        reads.sort_by(|a, b| a.call().cmp(b.call()));
        let counted_local = local_uses.is_some() && !map_holder
            && appends.iter().all(|append| append.text_copy || append.carrier_producer.is_some());
        Ok(Self {
            construction,
            appends: appends.into_boxed_slice(),
            reads: reads.into_boxed_slice(),
            counts: counts.into_boxed_slice(),
            returned_values: returned_values.into_boxed_slice(),
            counted_local,
        })
    }
}

/// Restrict sharing to lexical writes whose reads have complete original
/// origins. Unknown uses of a participating binding cannot prove locality.
fn local_allocation_uses(
    ledger: &CallableSemanticSourceLedgerView<'_>,
    shape: &super::VerifiedResolvedBodyShapeInventoryV1,
    construction: &NamedArrayConstructionSourceV1,
    ordinary: &ParserOrdinaryBoxSourceCoverageV1,
    brands: &VerifiedBrandProgramDeclarationCatalogV1,
) -> Option<(BTreeSet<SourceExprSiteV1>, BTreeSet<SourceExprSiteV1>)> {
    use super::source_value_flow::SourceValueOriginV1;
    use super::ResolvedAssignmentTargetV1;
    let mut uses = BTreeSet::new();
    let mut unknown = BTreeSet::new();
    for (site, reference) in ledger.variable_refs() {
        let ResolvedLexicalRefV1::Local(binding) = *reference else { continue; };
        if matches!(ledger.assignment_target(site),
            Some(ResolvedAssignmentTargetV1::BindingRebind(target)) if *target == binding) {
            continue;
        }
        let Some(origins) = ledger.lexical_read_origins_v1(site, binding) else {
            unknown.insert(binding);
            continue;
        };
        let reaches = origins.iter().any(|origin| matches!(origin,
            SourceValueOriginV1::Expression(site) if site == construction.construction()));
        if reaches {
            if origins.get(1).is_some() || !ledger.uncaptured_binding(binding) {
                return None;
            }
            uses.insert(site.clone());
        }
    }
    // This route only owns local shares. Preserve the legacy analysis for
    // callable results until there is a verified counted result contract.
    if shape.return_value_sites().any(|site| uses.contains(site)) {
        return None;
    }
    let mut shares = BTreeSet::new();
    let mut bindings = BTreeSet::from([construction.binding()]);
    for relation in ledger.initializer_relations() {
        if let Some(site) = relation.initializer_site().filter(|site| uses.contains(*site)) {
            shares.insert(site.clone());
            bindings.insert(relation.binding());
        }
    }
    let mut writes = std::collections::BTreeMap::new();
    for assignment in shape.assignment_sources() {
        let Some(ResolvedAssignmentTargetV1::BindingRebind(binding)) =
            ledger.assignment_target(assignment.target_site()) else { continue; };
        writes.insert(assignment.target_site(), assignment);
        if uses.contains(assignment.value_site()) {
            shares.insert(assignment.value_site().clone());
            bindings.insert(*binding);
        }
    }
    if bindings.iter().any(|binding| unknown.contains(binding) || !ledger.uncaptured_binding(*binding)) {
        return None;
    }

    // A use reaching the original allocation is insufficient when another
    // write can give that same destination a value outside the local Array lane.
    let allocations = std::cell::OnceCell::new();
    for (target, write) in ledger.assignment_targets() {
        let ResolvedAssignmentTargetV1::BindingRebind(binding) = write else { continue; };
        if !bindings.contains(binding) {
            continue;
        }
        let assignment = writes.get(target)?;
        if assignment.form() != super::ResolvedAssignmentFormV1::Plain {
            return None;
        }
        let value = assignment.value_site();
        if uses.contains(value) {
            continue;
        }
        let Some(ResolvedLexicalRefV1::Local(source)) = ledger.variable_ref(value) else {
            return None;
        };
        let origins = ledger.lexical_read_origins_v1(value, source)?;
        let [SourceValueOriginV1::Expression(origin)] = origins.as_slice() else {
            return None;
        };
        let allocations = allocations.get_or_init(|| {
            ledger.initializer_relations().filter_map(|row| {
                NamedArrayConstructionSourceV1::issue_allocation_v1(ledger, row.binding(), ordinary, brands)
                    .ok().map(|source| source.construction().clone())
            }).collect::<BTreeSet<_>>()
        });
        if !allocations.contains(origin) {
            return None;
        }
    }
    Some((uses, shares))
}

/// Complete original-use coverage, shared by element holders and empty transfers.
/// This is source membership only; Home availability remains on the SAME flow.
fn first_uncovered_local_use<'row>(
    ledger: &'row CallableSemanticSourceLedgerView<'_>,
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
        ledger: &CallableSemanticSourceLedgerView<'_>,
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
        let [SourcePathSegmentV1::Body(created), SourcePathSegmentV1::Initializer(_)] =
            construction.construction().node().segments()
        else {
            return None;
        };
        let [SourcePathSegmentV1::Body(transferred)] =
            assignment.statement_site().node().segments()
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
