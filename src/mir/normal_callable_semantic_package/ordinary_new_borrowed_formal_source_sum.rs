//! Orthogonal union of SAME original seeds; no admission or source classifier.
use super::*;
use crate::mir::callable_result_representation::VerifiedCallableResultRepresentationV1 as Rep;
use crate::mir::resolved_semantics::source_value_flow::SourceValueRefV1;
#[path = "ordinary_new_borrowed_formal_source_sum_binary.rs"]
mod binary;
use binary::SourceBinaryTransferV1;
#[path = "ordinary_new_borrowed_formal_source_sum_graph.rs"]
mod graph;
use graph::{Graph, Node, OriginalSourceSumGraphV1, project_graph_v1, project_field_sums_v1};
#[path = "ordinary_new_borrowed_formal_source_sum_loans.rs"]
mod loans;
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) use loans::OriginalReceiverSumsV1;
pub(in crate::mir) use crate::mir::resolved_semantics::source_value_class::{
    SourceValueAlternativeV1, SourceValueClassFactsV1, SourceValueSumV1,
};
pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call) use loans::OriginalIntegerBasisV1;

pub(super) enum SourcePointExpansionV1 {
    Entry(BindingRefV1),
    Join(Vec<SourceValueRefV1>),
    Seed(OriginalFormalActualSeedV1),
    Unknown,
}
type MapReceiverLender<'a> = dyn FnMut(&std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1>) -> Option<Rc<crate::mir::normal_callable_semantic_package::core_method_source::FieldMapReceiverSourceV1>> + 'a;
type StaticSource = crate::mir::normal_callable_semantic_package::qualified_static_call_claim::incoming_source::StaticIncomingSourceV1;
type ReturnExpander<'a> = dyn FnMut(
        &Rc<StaticSource>,
        bool,
    ) -> Result<Option<Vec<(OwnedExprSiteV1, OriginalFormalActualSeedV1)>>, String>
    + 'a;
type PointExpander<'a> =
    dyn FnMut(FunctionOwnerIdV1, SourceValueRefV1) -> Result<SourcePointExpansionV1, String> + 'a;

type FieldSource = crate::mir::normal_callable_semantic_package::ordinary_new_coseal::field_write_claim::DeclaredFieldValueSourceV1;
pub(super) type FieldSourceSeedsV1 = (Rc<FieldSource>, Vec<OriginalFormalActualSeedV1>);
type ClosedFieldSumsV1 = BTreeMap<hakorune_mir_defs::CanonicalFieldRefV1, (Rc<FieldSource>, Rc<SourceValueSumV1>)>;

#[derive(Debug)]
pub(super) struct OriginalSourceSumsV1 {
    pub(super) new_calls: Rc<new_seeds::OriginalNewSeedsV1>,
    pub(super) values: BTreeMap<BindingRefV1, Rc<SourceValueSumV1>>,
    fields: ClosedFieldSumsV1,
    /// The solved element union of each array field whose every writer is captured.
    array_elements: BTreeMap<hakorune_mir_defs::CanonicalFieldRefV1, Rc<SourceValueSumV1>>,
    pub(super) core_calls: BTreeMap<OwnedExprSiteV1, Rc<ClosedOriginalCoreSourceV1>>,
    pub(super) static_sources: BTreeMap<OwnedExprSiteV1, Rc<StaticSource>>,
    pub(super) return_sites: BTreeMap<FunctionOwnerIdV1, Box<[OwnedExprSiteV1]>>,
    /// The solved union of each box method's value Returns; absent while open.
    return_nodes: BTreeMap<FunctionOwnerIdV1, usize>,
    method_returns: BTreeMap<FunctionOwnerIdV1, SourceValueSumV1>,
    /// Methods with a Return which forwards an entry value.
    forwarding_returns: BTreeSet<FunctionOwnerIdV1>,
    pub(super) points: BTreeMap<(FunctionOwnerIdV1, SourceValueRefV1), Rc<SourceValueSumV1>>,
    pub(super) flows: BTreeMap<
        FunctionOwnerIdV1,
        std::sync::Arc<
            crate::mir::resolved_semantics::source_value_flow::VerifiedSourceValueFlowV1,
        >,
    >,
    carrier_points: BTreeSet<(FunctionOwnerIdV1, SourceValueRefV1)>,
    graph: OriginalSourceSumGraphV1,
}
fn method_returns_v1(nodes: &BTreeMap<FunctionOwnerIdV1, usize>, all: &[Option<SourceValueSumV1>])
    -> BTreeMap<FunctionOwnerIdV1, SourceValueSumV1> {
    nodes.iter().filter_map(|(owner, node)| all[*node].clone().map(|sum| (*owner, sum))).collect()
}

impl OriginalSourceSumsV1 {
    pub(super) fn method_return_v1(&self, owner: FunctionOwnerIdV1) -> Option<&SourceValueSumV1> {
        self.method_returns.get(&owner)
    }
    /// The same class for a method which returns its own values only. A forwarded
    /// entry value keeps its carrier whatever class the callers pass into it.
    pub(super) fn owned_return_v1(&self, owner: FunctionOwnerIdV1) -> Option<&SourceValueSumV1> {
        self.method_return_v1(owner).filter(|_| !self.forwarding_returns.contains(&owner))
    }
    /// Close only the graph's original Object-result demands. This reuses the
    /// result owner's exact call/root loan before live input eligibility exists.
    pub(super) fn join_original_object_results_v1(
        &mut self, inventory: &BorrowedIncomingInventoryV1,
        batch: &VerifiedResolvedCallableSemanticBatchV1,
        selected: &VerifiedSelectedCallableBatchMapV1,
        facts: &crate::mir::normal_callable_semantic_package::ordinary_new_coseal::result_class_claim::OrdinaryNewResultClassClaimsV1,
    ) -> Result<(), String> {
        use crate::mir::normal_callable_semantic_package::{
            callee_result_kind::{nullable_nominal_alternatives_v1, CallResultSumSourceV1},
            ordinary_new_coseal::result_class_claim::OrdinaryNewResultClassV1 as Class,
        };
        let mut classes = BTreeMap::new();
        for reference in self.instance_result_references_v1() {
            if classes.contains_key(&reference.call_site) { continue; }
            let mut rows = inventory.source_rows_v1().filter(|row| row.call == reference.call_site);
            let row = rows.next().ok_or_else(|| freeze("source-sum/caller-owner"))?;
            if rows.next().is_some() || row.callee != reference.callee_owner
                || row.source.original_instance_reference_v1().as_ref() != Some(reference) {
                return Err(freeze("source-sum/caller-owner"));
            }
            if let Some(loan) = row.source.original_borrowed_call_result_v1() {
                if let Some(declaration) = loan.declared_read_result_v1() {
                    if reference.call_identity_v1() != loan.call_identity_v1()
                        || !loan.declared_result_matches_v1(facts.borrowed_result_declaration_v1(&reference.target)) {
                        return Err(freeze("source-sum/caller-owner"));
                    }
                    let values = nullable_nominal_alternatives_v1(declaration.declared_type());
                    classes.insert(reference.call_site.clone(), (reference.clone(), values));
                    continue;
                }
            }
            if !matches!(facts.get(row.source.target()), Some(Class::Object(_) | Class::NullableObject(_))) { continue; }
            let acquired;
            let roots = if let Some(loan) = row.source.original_owning_object_input_v1() {
                if reference.call_identity_v1() != loan.call_identity_v1()
                    || !loan.matches_arguments_v1(&reference.argument_sites) {
                    return Err(freeze("source-sum/caller-owner"));
                }
                facts.recheck_owning_object_local_input_roots_v1(loan).map_err(freeze)?
            } else if let Some(target) = row.source.instance() {
                acquired = facts.object_call_source_v1(batch, selected, target).map_err(freeze)?;
                acquired.roots()
            } else { continue; };
            let values = CallResultSumSourceV1::OwningReturns(roots).original_call_sum_alternatives_v1()
                .ok_or_else(|| freeze("source-sum/caller-owner"))?;
            classes.insert(reference.call_site.clone(), (reference.clone(), values));
        }
        let classes: Vec<_> = classes.into_values().collect();
        if !classes.is_empty() && !self.join_instance_result_classes_v1(&classes, true) {
            return Err(freeze("source-sum/caller-owner"));
        }
        Ok(())
    }
    pub(super) fn field_object_class_v1(&self, source: &Rc<FieldSource>) -> Option<&str> {
        let (original, sum) = self.fields.get(&source.field())?;
        Rc::ptr_eq(original, source).then_some(())?;
        sum.nullable_object_class_v1().map(|(class, _)| class)
    }
    pub(super) fn join_instance_result_classes_v1(
        &mut self,
        classes: &[(
            crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::CallTargetReferenceV1,
            BTreeSet<SourceValueAlternativeV1>,
        )],
        original_roots: bool,
    ) -> bool {
        let mut nodes = self.graph.nodes.clone();
        for node in &mut nodes {
            let Some(reference) = &node.instance_result else { continue; };
            let mut matches = classes.iter().filter(|(candidate, _)| candidate == reference);
            let Some((_, class)) = matches.next() else { continue; };
            let primitive = class.len() == 1 && class.iter().all(|value| matches!(value,
                SourceValueAlternativeV1::SignedI64 | SourceValueAlternativeV1::Bool | SourceValueAlternativeV1::Text));
            let nominal = SourceValueSumV1::nullable_object_alternatives_v1(class).is_some();
            let null_only = class.len() == 1 && class.contains(&SourceValueAlternativeV1::Null);
            if matches.next().is_some() || !(primitive || nominal || null_only) { return false; }
            // One complete original result cohort, including its Null exits.
            node.atoms.extend(class.iter().cloned());
            node.unconditional = true;
        }
        let (all, points, formals, mut core_calls) = project_graph_v1(
            &nodes,
            &self.graph.points,
            &self.graph.formals,
            &self.graph.core_requests,
            &self.graph.array_fields,
        );
        // Already-closed Core receipts retain this exact canonical allocation.
        // Re-solving unchanged premises must not reissue their source proof.
        for (site, current) in &mut core_calls {
            if let Some(original) = self.core_calls.get(site).filter(|original| original.matches(current)) {
                *current = Rc::clone(original);
            }
        }
        if original_roots {
            self.graph.nodes = nodes;
        }
        self.method_returns = method_returns_v1(&self.return_nodes, &all);
        self.fields = project_field_sums_v1(&self.graph, &all, Some(&self.fields));
        self.values = formals;
        self.points = points;
        self.core_calls = core_calls;
        true
    }
    pub(super) fn instance_result_references_v1(
        &self,
    ) -> impl Iterator<Item = &crate::mir::normal_callable_semantic_package::ordinary_new_coseal::lexical_instance_call::CallTargetReferenceV1>
{
        self.graph
            .nodes
            .iter()
            .filter_map(|node| node.instance_result.as_ref())
    }
}
/// Closed source premises, not an evaluation, ABI or cleanup capability.
#[derive(Debug)]
pub(in crate::mir::normal_callable_semantic_package)
struct ClosedOriginalCoreSourceV1 {
    result: SourceValueSumV1,
    method: std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1>,
    request: OriginalCoreOperandRequestV1,
    map_receiver: Option<crate::mir::normal_callable_semantic_package::core_method_source::MapReceiverEvidenceV1>,
    receiver_core: Option<Rc<ClosedOriginalCoreSourceV1>>,
    field_array_access: Option<Rc<crate::mir::normal_callable_semantic_package::CheckedFieldArrayAccessSourceV1>>,
    local_array: Option<crate::mir::resolved_semantics::NamedArrayHolderSourceLoanV1>,
    text: Box<[SourceValueSumV1]>,
    i64: Box<[SourceValueSumV1]>,
}
impl ClosedOriginalCoreSourceV1 {
    pub(in crate::mir::normal_callable_semantic_package) fn for_counted_map_read_v1(
        input: crate::mir::compiler::function_input::ResolvedOwnerLoweringInputV1<'_>,
        method: std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1>,
        binding: crate::mir::resolved_semantics::BindingRefV1,
    ) -> Option<Rc<Self>> {
        use crate::mir::normal_callable_semantic_package::core_method_source::MapReceiverEvidenceV1;
        use crate::mir::resolved_semantics::{ResolvedLiteralSourceV1, source_value_class::SourceValueAlternativeV1 as Alt};
        let request = OriginalCoreOperandRequestV1::checked_with_local_map_v1(input, &method, Some(binding))?;
        if request.local_map() != Some(binding) {
            return None;
        }
        let key = method.arguments().first()?;
        if !matches!(input.core().expression_source().literal(key.site()), Some(ResolvedLiteralSourceV1::String(_))) {
            return None;
        }
        Some(Rc::new(Self {
            result: SourceValueSumV1([Alt::SignedI64].into_iter().collect()),
            method,
            request,
            map_receiver: Some(MapReceiverEvidenceV1::Local(binding)),
            receiver_core: None,
            field_array_access: None,
            local_array: None,
            text: Box::new([SourceValueSumV1([Alt::Text].into_iter().collect())]),
            i64: Box::new([]),
        }))
    }

    pub(in crate::mir::normal_callable_semantic_package) fn for_named_array_read_v1(
        holder: crate::mir::resolved_semantics::NamedArrayHolderSourceLoanV1,
        method: std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1>,
        dynamic_index: bool,
    ) -> Option<Rc<Self>> {
        use crate::mir::core_method_op::CoreMethodOp;
        use crate::mir::resolved_semantics::source_value_class::SourceValueAlternativeV1 as Alt;
        if !holder.accepts_plain_read_v1(&method) {
            return None;
        }
        let request = OriginalCoreOperandRequestV1::named_array_read_v1(&method)?;
        let (result, i64) = match request.manifest().row().op {
            CoreMethodOp::ArrayGet => (
                if holder.is_text_copy_v1() {
                    SourceValueSumV1([Alt::Text, Alt::Null].into_iter().collect())
                } else {
                    SourceValueSumV1([Alt::Text, Alt::SignedI64, Alt::Bool, Alt::Null].into_iter().collect())
                },
                vec![SourceValueSumV1([if dynamic_index { Alt::TaggedDynamic } else { Alt::SignedI64 }].into_iter().collect())].into_boxed_slice(),
            ),
            CoreMethodOp::ArrayLen => (SourceValueSumV1([Alt::SignedI64].into_iter().collect()), Box::new([]) as Box<[_]>),
            _ => return None,
        };
        Some(Rc::new(Self {
            result, method, request, map_receiver: None, receiver_core: None,
            field_array_access: None, local_array: Some(holder), text: Box::new([]), i64,
        }))
    }

    pub(in crate::mir::normal_callable_semantic_package) fn local_array_v1(
        &self,
    ) -> Option<&crate::mir::resolved_semantics::NamedArrayHolderSourceLoanV1> {
        self.local_array.as_ref()
    }

    pub(in crate::mir::normal_callable_semantic_package) fn result_sum_v1(&self) -> &SourceValueSumV1 { &self.result }
    pub(in crate::mir::normal_callable_semantic_package) fn field_array_access_v1(&self)
        -> Option<&Rc<crate::mir::normal_callable_semantic_package::CheckedFieldArrayAccessSourceV1>> { self.field_array_access.as_ref() }
    pub(in crate::mir::normal_callable_semantic_package) fn receiver_core(&self) -> Option<&Rc<Self>> {
        self.receiver_core.as_ref()
    }
    pub(in crate::mir::normal_callable_semantic_package) fn method(
        &self,
    ) -> &std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1> {
        &self.method
    }
    pub(in crate::mir::normal_callable_semantic_package) fn manifest(
        &self,
    ) -> crate::mir::core_method_result_kind::CoreMethodManifestRowRefV2 {
        self.request.manifest()
    }
    pub(in crate::mir::normal_callable_semantic_package) fn local_map(&self)
        -> Option<crate::mir::resolved_semantics::BindingRefV1> { self.map_receiver.as_ref().and_then(|map| map.local()) }
    pub(in crate::mir::normal_callable_semantic_package) fn field_map(&self)
    -> Option<&Rc<crate::mir::normal_callable_semantic_package::core_method_source::FieldMapReceiverSourceV1>>{
        self.map_receiver.as_ref().and_then(|map| map.field())
    }
    pub(in crate::mir::normal_callable_semantic_package) fn dynamic_i64_operand_contains(
        &self,
        site: &SourceExprSiteV1,
    ) -> bool {
        self.request
            .i64_ordinals()
            .iter()
            .zip(self.i64.iter())
            .any(|(ordinal, sum)| {
                sum.tagged_dynamic_only()
                    && self
                        .method
                        .arguments()
                        .get(*ordinal as usize)
                        .is_some_and(|argument| {
                            site.node()
                                .segments()
                                .starts_with(argument.site().node().segments())
                        })
            })
    }
    fn matches(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.method, &other.method)
            && std::ptr::eq(self.manifest().row(), other.manifest().row())
            && self.manifest().arity() == other.manifest().arity()
            && self.text == other.text
            && self.result == other.result
            && self.i64 == other.i64
            && match (&self.receiver_core, &other.receiver_core) {
                (None, None) => true,
                (Some(left), Some(right)) => left.matches(right),
                _ => false,
            }
            && self.field_array_access == other.field_array_access
            && self.local_array == other.local_array
            && match (&self.map_receiver, &other.map_receiver) {
                (None, None) => true,
                (Some(left), Some(right)) => left.matches(right),
                _ => false,
            }
    }
}
#[derive(Debug, Clone)]
struct CoreRequestNode {
    node: usize,
    map_receiver: Option<crate::mir::normal_callable_semantic_package::core_method_source::MapReceiverEvidenceV1>,
    receiver_core: Option<std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1>>,
    field_array_access: Option<Rc<crate::mir::normal_callable_semantic_package::CheckedFieldArrayAccessSourceV1>>,
    text: Vec<usize>,
    i64: Vec<usize>,
    method: std::sync::Arc<crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1>,
    request: OriginalCoreOperandRequestV1,
}
impl CoreRequestNode {
    /// Source site of text operand `ordinal`: the receiver first when it is text,
    /// then the text arguments, the same order `required_text` seeds are built in.
    fn text_operand_site(&self, ordinal: usize) -> Option<&SourceExprSiteV1> {
        let receiver = usize::from(self.request.receiver_is_text());
        if ordinal < receiver {
            return Some(self.method.receiver_site());
        }
        let argument = *self.request.text_ordinals().get(ordinal - receiver)?;
        self.method.arguments().get(argument as usize).map(|argument| argument.site())
    }
}
pub(super) fn resolve_original_source_sums_v1(
    source: &OriginalFormalSeedProductV1,
    inventory: &BorrowedIncomingInventoryV1,
    contracts: &crate::mir::normal_callable_semantic_package::model::OwnedCallableParameterContractsV1,
    constructors: &crate::mir::normal_callable_semantic_package::VerifiedInstanceConstructorSemanticBatchV1,
    initializer_roots: &[OriginalFormalActualSeedV1],
    receiver_reads: &BTreeSet<(FunctionOwnerIdV1, SourceValueRefV1)>,
    field_roots: &[FieldSourceSeedsV1],
    array_field_roots: &BTreeMap<
        hakorune_mir_defs::CanonicalFieldRefV1,
        Vec<OriginalFormalActualSeedV1>,
    >,
    flows: BTreeMap<
        FunctionOwnerIdV1,
        std::sync::Arc<
            crate::mir::resolved_semantics::source_value_flow::VerifiedSourceValueFlowV1,
        >,
    >,
    expand: &mut PointExpander<'_>,
    expand_returns: &mut ReturnExpander<'_>,
    map_receiver: &mut MapReceiverLender<'_>,
    return_roots: &[(FunctionOwnerIdV1, bool, Vec<OriginalFormalActualSeedV1>)],
) -> Result<OriginalSourceSumsV1, String> {
    let mut graph = Graph {
        points: BTreeMap::new(),
        expand,
        expansion_error: None,
        nodes: Vec::new(),
        formals: BTreeMap::new(),
        constructors,
        array_fields: BTreeMap::new(),
        fields: BTreeMap::new(),
        core_requests: Vec::new(),
        map_receiver,
        expand_returns,
        returns: BTreeMap::new(),
        static_sources: BTreeMap::new(),
        return_sites: BTreeMap::new(),
        flow_owners: flows.keys().copied().collect(),
    };
    // Reserve every original all-writer field before expanding any actual.
    // Field reads and mutually dependent writers share these same nodes.
    for (source, _) in field_roots {
        let node = graph.nodes.len();
        if graph.fields.insert(source.field(), (Rc::clone(source), node)).is_some() {
            return Err(freeze("source-sum/caller-owner"));
        }
        graph.nodes.push(Node::default());
    }
    for field in array_field_roots.keys() {
        if graph.array_fields.insert(*field, graph.nodes.len()).is_some() {
            return Err(freeze("source-sum/array-field-duplicate"));
        }
        graph.nodes.push(Node::default());
    }
    for (field, seeds) in array_field_roots {
        let node = *graph.array_fields.get(field)
            .ok_or_else(|| freeze("source-sum/array-field-owner"))?;
        if seeds.is_empty() {
            graph.nodes[node].invalid = true;
            continue;
        }
        let union = seeds.iter().map(|seed| graph.seed(seed)).collect();
        graph.nodes[node].union = union;
    }
    let mut registered = BTreeSet::new();
    let mut declared_text = BTreeSet::new();
    for contract in contracts
        .iter()
        .filter(|row| source.source_owners.contains(&row.owner))
    {
        for formal in &contract.parameters {
            let node = graph.formal(formal.binding);
            registered.insert(formal.binding);
            if contract.mode == crate::mir::callable_parameter_contract::CallableParameterDeclarationModeV1::StaticBoxMethod
                && formal.kind.is_exact_text_v1()
            {
                declared_text.insert(formal.binding);
            }
            graph.nodes[node].invalid |= source.sum_vetoes.contains(&contract.owner);
            if let CallableParameterContractKindV1::DeclaredObject(name) = &formal.kind {
                let node = &mut graph.nodes[node];
                node.constraints.push(name.clone());
                if formal.nullable_object {
                    node.atoms.insert(SourceValueAlternativeV1::Null);
                }
            }
        }
    }
    for ctor in constructors
        .rows()
        .iter()
        .filter(|row| row.kind() == crate::parser::ConstructorSourceKindV1::Birth)
    {
        for formal in ctor.formal_contracts() {
            graph.formal(formal.binding());
            registered.insert(formal.binding());
        }
    }
    for row in &source.rows {
        if crate::config::env::builder_debug_enabled() {
            eprintln!("[source-sum] incoming row call={:?} callee={:?} formals={:?} seeds={}", row.incoming.call, row.incoming.callee, row.incoming.arguments.iter().map(|(ordinal, _, formal)| (*ordinal, formal.binding())).collect::<Vec<_>>(), row.seeds.len());
        }
        for ((_, _, formal), seed) in row.incoming.arguments.iter().zip(&row.seeds) {
            if !declared_text.contains(formal) {
                graph.actual(*formal, Some(seed));
            }
        }
        // A checked guard may classify an argument as Scalar while its source
        // forward still retains the exact read. Demand that point separately:
        // the guard's class must not erase the original reaching-value proof.
        if let Some(target) = row.incoming.source.instance() {
            for forward in target.object_source_forwards().into_iter().flatten() {
                if forward.call() != &row.incoming.call
                    || forward.target() != target.target()
                    || target.argument_sites().get(forward.ordinal() as usize)
                        != Some(forward.site().site())
                    || forward.binding().owner() != row.incoming.call.owner()
                {
                    return Err(freeze("source-sum/caller-owner"));
                }
                if let Some(value) = flows.get(&row.incoming.call.owner())
                    .filter(|flow| flow.owner() == row.incoming.call.owner() && flow.is_complete())
                    .and_then(|flow| flow.read(forward.site().site(), forward.binding()))
                {
                    graph.point(row.incoming.call.owner(), value);
                }
            }
        }
    }
    source
        .new_calls
        .visit_raw_source_seeds_v1(constructors, |formal, seed| graph.actual(formal, seed));
    for root in initializer_roots {
        graph.seed(root);
    }
    let return_nodes: BTreeMap<_, _> = return_roots.iter().map(|(owner, _, seeds)| {
        let union = seeds.iter().map(|seed| graph.seed(seed)).collect();
        let node = graph.nodes.len();
        graph.nodes.push(Node { union, ..Node::default() });
        (*owner, node)
    }).collect();
    for (source, seeds) in field_roots {
        let node = graph.fields.get(&source.field())
            .filter(|(original, _)| Rc::ptr_eq(original, source))
            .map(|(_, node)| *node).ok_or_else(|| freeze("source-sum/caller-owner"))?;
        let union = seeds.iter().map(|seed| graph.seed(seed)).collect();
        graph.nodes[node] = Node { union, invalid: seeds.is_empty(), ..Node::default() };
    }
    graph.link_core_text_points(&flows, 0);
    let core_requests = graph.core_requests.len();
    let carrier_points = graph.points.keys().copied().collect();
    // Selecting a receiver demands its value but gives no permission to
    // change how the caller's other arguments are stored or forwarded.
    for &(owner, value) in receiver_reads {
        graph.point(owner, value);
    }
    graph.link_core_text_points(&flows, core_requests);
    if let Some(error) = graph.expansion_error.take() {
        return Err(error);
    }
    for (binding, node) in &graph.formals {
        let row = &mut graph.nodes[*node];
        if !registered.contains(binding) {
            row.invalid = true;
        } else if declared_text.contains(binding) && !row.invalid {
            // Reads in the body are on the Normal edge of the typed ingress.
            // The original actual still drives any Dynamic check at the call.
            row.union.clear();
            row.atoms.insert(SourceValueAlternativeV1::Text);
            row.unconditional = true;
        } else if row.union.is_empty() && !row.invalid {
            let untyped = contracts.for_owner(binding.owner())
                .flat_map(|contract| &contract.parameters)
                .any(|formal| {
                    formal.binding == *binding
                        && formal.kind == CallableParameterContractKindV1::OpaqueHandle
                });
            let declared_i64 = contracts.for_owner(binding.owner())
                .flat_map(|contract| &contract.parameters)
                .any(|formal| {
                    formal.binding == *binding
                        && matches!(&formal.kind, CallableParameterContractKindV1::ExactTrivial(abi) if abi.is_i64())
                });
            if untyped {
                if crate::config::env::builder_debug_enabled() {
                    eprintln!("[source-sum] untyped formal {binding:?} has no incoming row; defaulting to TaggedDynamic");
                }
                row.atoms.insert(SourceValueAlternativeV1::TaggedDynamic);
                row.unconditional = true;
            } else if declared_i64 {
                // A formal declared `i64` has the declared class by rule, whether or not
                // a call site supplies a seed for it.
                row.atoms.insert(SourceValueAlternativeV1::SignedI64);
                row.unconditional = true;
            } else if let Some(class) = row.constraints.first()
                .filter(|_| inventory.has_completed_empty_source_v1(binding.owner()))
            {
                // A completed empty census supplies a nominal class only.
                // Keep null possible until actual incoming values prove otherwise.
                row.atoms.insert(SourceValueAlternativeV1::Null);
                row.atoms.insert(SourceValueAlternativeV1::Object(class.clone()));
                row.unconditional = true;
            } else {
                row.invalid = true;
            }
        }
    }
    let static_sources = graph.static_sources;
    let return_sites = graph.return_sites;
    let resolved_graph = OriginalSourceSumGraphV1 {
        fields: graph.fields,
        array_fields: graph.array_fields,
        nodes: graph.nodes,
        points: graph.points,
        formals: graph.formals,
        core_requests: graph.core_requests,
    };
    let (all, points, values, core_calls) = project_graph_v1(
        &resolved_graph.nodes,
        &resolved_graph.points,
        &resolved_graph.formals,
        &resolved_graph.core_requests,
        &resolved_graph.array_fields,
    );
    let fields = project_field_sums_v1(&resolved_graph, &all, None);
    let array_elements = resolved_graph.array_fields.iter()
        .filter_map(|(field, node)| all[*node].as_ref().map(|sum| (*field, Rc::new(sum.clone()))))
        .collect();
    Ok(OriginalSourceSumsV1 {
        method_returns: method_returns_v1(&return_nodes, &all),
        return_nodes,
        forwarding_returns: return_roots.iter().filter(|row| row.1).map(|row| row.0).collect(),
        fields,
        array_elements,
        new_calls: Rc::clone(&source.new_calls),
        static_sources,
        return_sites,
        flows,
        points,
        core_calls,
        values,
        carrier_points,
        graph: resolved_graph,
    })
}

#[path = "ordinary_new_borrowed_formal_source_sum_solver.rs"]
mod solver;
use solver::solve;
