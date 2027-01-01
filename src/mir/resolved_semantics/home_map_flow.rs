//! Map responsibility successors from the existing caller ownership walk.
//! No physical ID, package descriptor, or runtime storage policy is issued here.
use super::local_call_flow::LocalCallObservationV1;
use super::terminal_relation::{array_literal_element_count, map_literal_keys};
use super::*;
use crate::mir::resolved_semantics::home_new_prefix::LiveHomeV1;
use crate::mir::resolved_semantics::{RegionId, SourcePathSegmentV1};

#[path = "home_lifecycle_prefix.rs"]
mod lifecycle_prefix;
pub(crate) use lifecycle_prefix::LifecyclePrefixSourceV1;

#[path = "home_map_value_flow.rs"]
mod value_flow;
use value_flow::{map_value_leaf, observe_array_elements};
pub(super) use value_flow::{observe_field_get_local_v1, observe_field_install_v1};
pub(crate) use value_flow::{MapFieldGetLocalV1, MapFieldInstallV1};

#[path = "home_map_entry.rs"]
mod entry;
use entry::MapEntryOwnership;
pub(crate) use entry::{ArrayElementKindV1, ArrayElementSource, MapEntryBorrowKindV1,
    MapEntryStoreClassV1, MapHomeEntry, MapValueSource};

#[path = "home_map_local_store.rs"]
mod local_store;
pub(super) use local_store::{observe_local_store_v1, observe_counted_child_read_v1};
pub(crate) use local_store::MapLocalStoreV1;

/// One verified explicit exit's site-bound obligation: the live Homes this
/// path must release (reverse live order) plus the local-call sites the
/// path observed, for the consumer's per-exit binding-group expectation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RootHomeExitV1 {
    homes: Box<[LiveHomeV1]>,
    implicit_origin: Option<(crate::mir::compiler::located::SourceBodySiteV1, u32)>,
    covered_calls: Box<[OwnedExprSiteV1]>,
    covered_statements: Box<[SourceStmtSiteV1]>,
}

impl RootHomeExitV1 {
    /// Every source exit snapshots the same newest-first Home obligation.
    pub(super) fn from_live_v1(
        homes: &[LiveHomeV1],
        covered_calls: Box<[OwnedExprSiteV1]>,
        covered_statements: Box<[SourceStmtSiteV1]>,
    ) -> Self {
        Self::issue(
            homes.iter().rev().cloned().collect(),
            covered_calls,
            covered_statements,
        )
    }
    pub(super) fn issue(
        homes: Box<[LiveHomeV1]>,
        covered_calls: Box<[OwnedExprSiteV1]>,
        covered_statements: Box<[SourceStmtSiteV1]>,
    ) -> Self {
        Self {
            homes,
            implicit_origin: None,
            covered_calls,
            covered_statements,
        }
    }
    pub(super) fn implicit_from_live_v1(
        body: crate::mir::compiler::located::SourceBodySiteV1,
        end: u32,
        homes: &[LiveHomeV1],
        calls: Box<[OwnedExprSiteV1]>,
        statements: Box<[SourceStmtSiteV1]>,
    ) -> Self {
        let mut row = Self::from_live_v1(homes, calls, statements);
        row.implicit_origin = Some((body, end));
        row
    }
    pub(crate) fn implicit_origin(
        &self,
    ) -> Option<(&crate::mir::compiler::located::SourceBodySiteV1, u32)> {
        self.implicit_origin
            .as_ref()
            .map(|(body, end)| (body, *end))
    }
    pub(crate) fn homes(&self) -> &[LiveHomeV1] {
        &self.homes
    }
    pub(crate) fn covered_calls(&self) -> &[OwnedExprSiteV1] {
        &self.covered_calls
    }
    pub(crate) fn covers_statement(&self, site: &SourceStmtSiteV1) -> bool {
        self.covered_statements.contains(site)
    }
}

/// One normal-exit identity within its original function owner.
/// The implicit row retains original body/end provenance in its source payload.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum RootHomeExitKeyV1 {
    Explicit(SourceStmtSiteV1),
    ImplicitBodyEnd,
}
impl RootHomeExitKeyV1 {
    pub(crate) fn explicit_site(&self) -> Option<&SourceStmtSiteV1> {
        match self {
            Self::Explicit(site) => Some(site),
            Self::ImplicitBodyEnd => None,
        }
    }
}
impl PartialEq<SourceStmtSiteV1> for RootHomeExitKeyV1 {
    fn eq(&self, site: &SourceStmtSiteV1) -> bool {
        self.explicit_site() == Some(site)
    }
}
impl From<SourceStmtSiteV1> for RootHomeExitKeyV1 {
    fn from(site: SourceStmtSiteV1) -> Self {
        Self::Explicit(site)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RootHomeFlow {
    pub(super) lexical_ends: super::LexicalBodyEndsV1,
    pub(super) named_arrays: Vec<super::NamedArrayHomeObservationV1>,
    /// One site-bound obligation per verified explicit exit. A completion
    /// with no statement site (implicit body end) keeps the obligation
    /// uncovered instead of borrowing another exit's evidence.
    pub(super) exits: BTreeMap<RootHomeExitKeyV1, Result<RootHomeExitV1, HomePrefixUnavailableV1>>,
    pub(super) maps: Vec<MapHomeObservation>,
    pub(super) local_calls: Vec<LocalCallObservationV1>,
    pub(in crate::mir) plugin_calls: super::PluginHomeCallsV1,
    pub(super) expression_plans: Vec<HomeExpressionPlanV1>,
    pub(super) expression_consumers: super::expression_plan::ExpressionConsumerIndexV1,
    pub(super) initializer_scalar_call_dependencies: BTreeSet<OwnedExprSiteV1>,
    pub(super) comparison_prefix_homes: crate::mir::resolved_semantics::borrowed_integer_comparison::ComparisonPrefixHomes,
    pub(super) null_comparisons: BTreeMap<super::SourceExprSiteV1, super::NullComparisonEvidenceV1>,
    pub(super) comparison_operand_classes: BTreeMap<super::SourceExprSiteV1, crate::mir::dynamic_operator_contract::DynamicOperatorValueClassV1>,
}
impl RootHomeFlow {
    pub(crate) fn branch_dynamic_sources_v1(
        &self, site: &SourceStmtSiteV1,
    ) -> Vec<std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalDynamicSourceV1>> {
        let mut sources = Vec::new();
        for home in self.retained_homes_v1() {
            if let LiveHomeV1::DynamicBranch(source) = home {
                if source.site() == site && !sources.iter().any(|old| std::rc::Rc::ptr_eq(old, source)) {
                    sources.push(std::rc::Rc::clone(source));
                }
            }
        }
        // Retained homes may first be found at different exits. The
        // acquisition order is the order of the original lexical bindings.
        sources.sort_by_key(|source| source.binding());
        sources
    }
    fn retained_homes_v1(&self) -> impl Iterator<Item = &LiveHomeV1> {
        self.exits.values().filter_map(|row| row.as_ref().ok()).flat_map(|row| row.homes())
            .chain(self.lexical_ends.values().filter_map(|row| row.as_ref().ok()).flat_map(|row| row.homes()))
            .chain(self.expression_plans.iter().filter_map(|plan| plan.evaluation()).flat_map(|row| row.prior_homes()))
    }

    pub(crate) fn retained_text_joins_v1(&self) -> impl Iterator<Item = &std::rc::Rc<super::BranchNormalTextSourceV1>> {
        self.retained_homes_v1()
            .chain(self.expression_plans.iter().filter_map(|plan| plan.loop_product_v2())
                .flat_map(|product| product.source.entry_homes.iter()))
            .filter_map(|home| match home {
                LiveHomeV1::TextBranch(source) => Some(source),
                _ => None,
            })
    }
    pub(crate) fn named_arrays(&self) -> &[super::NamedArrayHomeObservationV1] {
        &self.named_arrays
    }
    pub(crate) fn original_array_append_at_v1(
        &self, site: &OwnedExprSiteV1,
    ) -> Result<Option<&super::NamedArrayHomeObservationV1>, String> {
        let mut rows = self.named_arrays().iter().filter(|row| row.append_call_v1() == Some(site));
        let original = rows.next();
        if rows.next().is_some() {
            return Err("[freeze:contract][field-array-append/append-source-duplicate]".into());
        }
        Ok(original)
    }
    pub(crate) fn statement_prefix_issue(&self, site: &SourceStmtSiteV1) -> Option<&HomePrefixUnavailableV1> {
        self.exits.values().find_map(|row| match row {
            Err(issue @ HomePrefixUnavailableV1::PrefixNotCovered(first, _)) if first == site => Some(issue),
            _ => None,
        })
    }
    /// The sole exit's homes — only when the flow observed exactly one
    /// explicit site with no uncovered implicit end. Multi-exit functions
    /// must read `exit_row` per site.
    pub(crate) fn terminal_homes(&self) -> Result<&[LiveHomeV1], &HomePrefixUnavailableV1> {
        if self.exits.contains_key(&RootHomeExitKeyV1::ImplicitBodyEnd) || self.exits.len() != 1 {
            return Err(&HomePrefixUnavailableV1::TerminalNotCovered);
        }
        self.exits
            .values()
            .next()
            .expect("one exit")
            .as_ref()
            .map(RootHomeExitV1::homes)
    }

    /// The site-bound obligation for one verified explicit exit.
    pub(crate) fn exit_row(
        &self,
        site: &SourceStmtSiteV1,
    ) -> Option<Result<&RootHomeExitV1, &HomePrefixUnavailableV1>> {
        self.exits
            .get(&RootHomeExitKeyV1::Explicit(site.clone()))
            .map(|row| row.as_ref())
    }

    /// The body has no implicit end and every explicit exit has a proven
    /// obligation: the only state where per-exit consumption may run. A body
    /// end is judged with it by the ledger's `root_home_flow_ready_v1`.
    pub(crate) fn explicit_exits_only_ready(&self) -> bool {
        !self.exits.contains_key(&RootHomeExitKeyV1::ImplicitBodyEnd)
            && !self.exits.is_empty()
            && self.exits.values().all(|row| row.is_ok())
    }

    /// The first source construct a Home walk could not cover, read from the
    /// exit rows; `None` when every exit is ready.
    pub(crate) fn first_exit_issue(&self) -> Option<HomePrefixUnavailableV1> {
        self.exits.values().find_map(|row| row.as_ref().err().cloned())
    }

    /// A source ownership violation or the bounded move surface's refusal is
    /// terminal. Other existing prefix failures keep their previous routing.
    pub(crate) fn explicit_ownership_failure(&self) -> Option<HomePrefixUnavailableV1> {
        self.exits.values().find_map(|row| match row {
            Err(HomePrefixUnavailableV1::PrefixNotCovered(site, Some(
                crate::mir::resolved_value_profile::expression_class::INDEX_NOT_INTEGER,
            ))) => Some(HomePrefixUnavailableV1::ArrayIndexKind(
                SourceExprSiteV1::from_node(site.node().clone()),
            )),
            Err(issue @ HomePrefixUnavailableV1::PrefixNotCovered(_, Some(
                crate::mir::resolved_semantics::home_new_prefix::TEXT_ACQUISITION_OUTSIDE_DECLARATION_ORDER,
            ))) => Some(issue.clone()),
            Err(issue @ (HomePrefixUnavailableV1::UseAfterMove(_) | HomePrefixUnavailableV1::MoveUnsupported(_) | HomePrefixUnavailableV1::ArrayIndexKind(_) | HomePrefixUnavailableV1::SharedOperandUnsupported { .. })) => Some(issue.clone()),
            Err(HomePrefixUnavailableV1::HomeFlowBranchDivergent { site, then_homes, else_homes })
                if then_homes.iter().chain(else_homes.iter()).any(|home| matches!(home, LiveHomeV1::Moved { .. })) =>
                    Some(HomePrefixUnavailableV1::UseAfterMove(SourceExprSiteV1::from_node(site.node().clone()))),
            _ => None,
        })
    }
    /// The row of one explicit or implicit exit.
    pub(crate) fn exit_row_v1(
        &self,
        exit: &RootHomeExitKeyV1,
    ) -> Option<Result<&RootHomeExitV1, &HomePrefixUnavailableV1>> {
        self.exits.get(exit).map(Result::as_ref)
    }
    pub(crate) fn implicit_exit(
        &self,
    ) -> Option<Result<&RootHomeExitV1, &HomePrefixUnavailableV1>> {
        self.exits
            .get(&RootHomeExitKeyV1::ImplicitBodyEnd)
            .map(Result::as_ref)
    }
    pub(crate) fn maps(&self) -> &[MapHomeObservation] {
        &self.maps
    }
    pub(crate) fn local_calls(&self) -> &[LocalCallObservationV1] {
        &self.local_calls
    }
}

/// Every encountered Map requires the consumer, even if its ownership analysis
/// is unavailable. Unavailable is not an accepted partial transfer plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MapHomeObservation {
    Complete(MapHomeFlow),
    /// Normal source delta for a checked procedural field install, not a Map allocation.
    FieldInstall(std::rc::Rc<MapFieldInstallV1>),
    FieldGet(std::rc::Rc<MapFieldGetLocalV1>),
    SlotMapStore(MapLocalStoreV1),
    Unavailable {
        site: OwnedExprSiteV1,
    },
}
impl MapHomeObservation {
    pub(crate) fn field_key_v1(&self) -> Option<&CheckedExpressionEvaluationV1> {
        match self {
            Self::FieldInstall(frame) => Some(frame.key()),
            Self::FieldGet(frame) => Some(frame.key()),
            _ => None,
        }
    }


    pub(crate) fn site(&self) -> &OwnedExprSiteV1 {
        match self {
            Self::Complete(row) => row.site(),
            Self::FieldInstall(row) => row.site(),
            Self::FieldGet(row) => row.site(),
            Self::SlotMapStore(row) => row.call(),
            Self::Unavailable { site } => site,
        }
    }
    pub(crate) fn complete(&self) -> Option<&MapHomeFlow> {
        match self {
            Self::Complete(row) => Some(row),
            Self::FieldGet(_) | Self::FieldInstall(_) | Self::SlotMapStore(_) | Self::Unavailable { .. } => None,
        }
    }
}

/// Where the constructed Map flows. A `local x = %{...}` initializer binds a
/// Local destination; a `return %{...}` transfers construction to the caller
/// through the function-return boundary — recorded exactly, never minted as a
/// binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MapDestinationV1 {
    LocalBinding(BindingRefV1),
    ReturnBoundary(SourceStmtSiteV1),
    /// A `%{...}` literal bound to a parent map's `EntryValue(ordinal)` slot.
    /// The slot is identified by the parent's exact map site and ordinal; the
    /// row's own `site` is the EntryValue child site.
    EntrySlot {
        parent_map: OwnedExprSiteV1,
        ordinal: u32,
    },
    /// A `%{...}` literal bound to a call's `Argument(ordinal)` slot. The
    /// slot is identified by the parent call's exact site and ordinal; the
    /// row's own `site` is the Argument child site. Destination evidence
    /// only — argument transfer semantics stay unclaimed.
    CallArgument {
        call: OwnedExprSiteV1,
        ordinal: u32,
    },
    /// A `%{...}` literal contained at an arbitrary sealed child position:
    /// `parent.node + role` is the map's exact site. Used for containment
    /// families without a more specific destination (array elements, call
    /// arguments under non-call-row parents, deeper nests). Destination
    /// evidence only.
    ContainedIn {
        parent: OwnedExprSiteV1,
        role: SourcePathSegmentV1,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MapHomeFlow {
    site: OwnedExprSiteV1,
    destination: MapDestinationV1,
    target_function: RegionId,
    outer: Box<[MapOuterHome]>,
    entries: Box<[MapHomeEntry]>,
    stores: Vec<MapLocalStoreV1>,
    counted: bool,
}
impl MapHomeFlow {
    pub(crate) fn placement(&self) -> crate::mir::instruction::MapPlacementV1 {
        use crate::mir::instruction::MapPlacementV1;
        if self.counted { MapPlacementV1::DirectCounted } else { MapPlacementV1::Local }
    }

    pub(super) fn supports_counted_shares(&self) -> bool {
        self.local_binding().is_some()
            && self.entries.iter().all(|entry| entry.store_class() == MapEntryStoreClassV1::Scalar)
    }

    pub(super) fn require_counted_placement(&mut self) {
        self.counted = true;
    }

    pub(crate) fn site(&self) -> &OwnedExprSiteV1 {
        &self.site
    }
    pub(crate) fn destination(&self) -> &MapDestinationV1 {
        &self.destination
    }
    /// The bound local when the destination is a `local x = %{...}`
    /// initializer; `None` for return-boundary maps.
    pub(crate) fn local_binding(&self) -> Option<BindingRefV1> {
        match self.destination {
            MapDestinationV1::LocalBinding(binding) => Some(binding),
            MapDestinationV1::ReturnBoundary(_)
            | MapDestinationV1::EntrySlot { .. }
            | MapDestinationV1::CallArgument { .. }
            | MapDestinationV1::ContainedIn { .. } => None,
        }
    }
    #[cfg(test)]
    pub(crate) fn target_function(&self) -> RegionId {
        self.target_function
    }
    /// No Map exists on allocation Fault. Normal acquires an empty construction Map.
    pub(crate) fn allocation_fault(&self) -> impl DoubleEndedIterator<Item = LiveHomeV1> + '_ {
        self.outer.iter().map(|home| home.home.clone())
    }
    /// Remaining outer Homes in cleanup order after exactly `installed` entries.
    /// Before entry i installs use i; after Normal (including displaced-end Fault)
    /// use i+1. Projection reads issued transfers, never reclassifies source keys.
    pub(crate) fn outer_after_installs(
        &self,
        installed: usize,
    ) -> Option<impl DoubleEndedIterator<Item = LiveHomeV1> + '_> {
        if installed > self.entries.len() {
            return None;
        }
        Some(
            self.outer
                .iter()
                .filter(move |home| home.transferred_at.is_none_or(|entry| entry >= installed))
                .map(|home| home.home.clone()),
        )
    }
    /// Source audit projection. Runtime cleanup consumes MapEnd, not this list.
    #[cfg(test)]
    pub(crate) fn live_after_installs(
        &self,
        installed: usize,
    ) -> Option<impl DoubleEndedIterator<Item = &SourceExprSiteV1> + '_> {
        let prefix = self.entries.get(..installed)?;
        Some(
            prefix
                .iter()
                .rev()
                .filter(move |entry| entry.replaced_at.is_none_or(|next| next >= installed))
                .map(|entry| &entry.site),
        )
    }
    pub(crate) fn entries(&self) -> &[MapHomeEntry] {
        &self.entries
    }
}

/// Initial reverse acquisition order, with the sole source-issued transfer point.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MapOuterHome {
    home: LiveHomeV1,
    transferred_at: Option<usize>,
}

/// Build all successors before changing the caller's Normal-path local state.
/// Rejection cannot publish a partly transferred Map. `used` and `nested_out`
/// are shared across the recursive nested-`%{...}` tree; a transfer consumes
/// the local at its point, and a home consumed inside a child subtree is
/// marked in the parent's `outer` at the parent's entry index.
pub(super) fn observe_map<E>(
    input: ResolvedOwnerLoweringInputV1<'_>,
    site: &OwnedExprSiteV1,
    destination: MapDestinationV1,
    keys: &[Box<str>],
    locals: &mut PrefixLocalFlow<'_>,
    homes: &[LiveHomeV1],
    used: &mut std::collections::BTreeSet<BindingRefV1>,
    nested_out: &mut Vec<MapHomeObservation>,
    compatible: &mut impl FnMut(&OwnedExprSiteV1, BindingRefV1) -> Result<bool, E>,
) -> Result<Result<(MapHomeFlow, HomesV1), HomePrefixUnavailableV1>, E> {
    let Some(shape) = input.body_shape() else {
        return Ok(Err(HomePrefixUnavailableV1::SourceMismatch));
    };
    let outward = match &destination {
        MapDestinationV1::LocalBinding(binding) => {
            crate::mir::resolved_control_flow::map_source_outward(input, site, *binding)
        }
        MapDestinationV1::ReturnBoundary(return_site) => {
            crate::mir::resolved_control_flow::map_return_outward(input, site, return_site)
        }
        MapDestinationV1::EntrySlot {
            parent_map,
            ordinal,
        } => {
            crate::mir::resolved_control_flow::map_entry_outward(input, site, parent_map, *ordinal)
        }
        MapDestinationV1::CallArgument { call, ordinal } => {
            crate::mir::resolved_control_flow::map_argument_outward(input, site, call, *ordinal)
        }
        MapDestinationV1::ContainedIn { parent, role } => {
            crate::mir::resolved_control_flow::map_contained_outward(input, site, parent, role)
        }
    };
    let Ok((_, target_function)) = outward else {
        return Ok(Err(HomePrefixUnavailableV1::SourceMismatch));
    };
    let mut remaining = HomesV1::snapshot(homes);
    let mut entries: Vec<MapHomeEntry> = Vec::new();
    let mut outer: Vec<_> = homes
        .iter()
        .rev()
        .map(|binding| MapOuterHome {
            home: binding.clone(),
            transferred_at: None,
        })
        .collect();
    // Key comparison stays at this source issuer; consumers see issued deltas.
    let mut last_install = std::collections::BTreeMap::<Box<str>, usize>::new();
    for (ordinal, key) in keys.iter().enumerate() {
        let Ok(ordinal) = u32::try_from(ordinal) else {
            return Ok(Err(HomePrefixUnavailableV1::SourceMismatch));
        };
        let mut relations = shape.relations().iter().filter(|row| {
            row.parent() == site.site().node()
                && row.role() == &SourcePathSegmentV1::EntryValue(ordinal)
        });
        let Some(relation) = relations.next() else {
            return Ok(Err(HomePrefixUnavailableV1::SourceMismatch));
        };
        if relations.next().is_some() {
            return Ok(Err(HomePrefixUnavailableV1::SourceMismatch));
        }
        let child = relation.child();
        let ownership = if let Some((binding, acquisition)) = locals
            .direct_available_home(child)
            .map(|(binding, acquisition)| (binding, acquisition.clone()))
        {
            if !used.insert(binding) || !compatible(&acquisition, binding)? {
                return Ok(Err(HomePrefixUnavailableV1::MapCandidateNotCovered(
                    child.clone(),
                )));
            }
            let Some(home) = outer.iter_mut().find(|home| home.home.binding() == binding) else {
                return Ok(Err(HomePrefixUnavailableV1::SourceMismatch));
            };
            if let Err(issue) = locals.transfer_out_exactly_one(&mut remaining, binding) {
                return Ok(Err(issue));
            }
            home.transferred_at = Some(entries.len());
            MapEntryOwnership::TransferHome {
                acquisition,
                binding,
            }
        } else if let Some(child_keys) = map_literal_keys(input, child) {
            // A nested `%{...}` is its own MapLiteral row, not a value leaf:
            // recurse so the child issues an EntrySlot-destination row, then
            // record the slot as the parent's entry ownership.
            let child_owned = OwnedExprSiteV1::new(input.owner(), child.clone());
            match observe_map(
                input,
                &child_owned,
                MapDestinationV1::EntrySlot {
                    parent_map: site.clone(),
                    ordinal,
                },
                child_keys,
                locals,
                &remaining,
                used,
                nested_out,
                compatible,
            )? {
                Ok((child_flow, child_remaining)) => {
                    for binding in child_flow
                        .outer
                        .iter()
                        .filter(|home| home.transferred_at.is_some())
                        .map(|home| home.home.clone())
                    {
                        let Some(home) = outer.iter_mut().find(|home| home.home == binding) else {
                            return Ok(Err(HomePrefixUnavailableV1::SourceMismatch));
                        };
                        home.transferred_at = Some(entries.len());
                    }
                    remaining = child_remaining;
                    nested_out.push(MapHomeObservation::Complete(child_flow));
                    MapEntryOwnership::NestedMap
                }
                Err(issue) => {
                    nested_out.push(MapHomeObservation::Unavailable { site: child_owned });
                    return Ok(Err(issue));
                }
            }
        } else if let Some(element_count) = array_literal_element_count(input, child) {
            // A `[...]` entry value carries classified elements: leaf
            // sources or nested `[...]` literals. Elements issue no
            // transfer and consume no Home.
            let elements = match observe_array_elements(
                input,
                shape,
                locals,
                child,
                element_count,
                used,
                nested_out,
                compatible,
            )? {
                Ok(elements) => elements,
                Err(issue) => return Ok(Err(issue)),
            };
            MapEntryOwnership::NestedArray {
                elements: elements.into_boxed_slice(),
            }
        } else {
            let Some(value) = map_value_leaf(input, locals, child) else {
                return Ok(Err(HomePrefixUnavailableV1::MapCandidateNotCovered(
                    child.clone(),
                )));
            };
            MapEntryOwnership::Value(value)
        };
        // Literal String key equality follows the existing canonical key law:
        // canonical integer spellings are unique; noncanonical spellings stay text.
        let entry_index = entries.len();
        let displaced = last_install.insert(key.clone(), entry_index).map(|prior| {
            entries[prior].replaced_at = Some(entry_index);
            entries[prior].site.clone()
        });
        entries.push(MapHomeEntry {
            site: child.clone(),
            key: key.clone(),
            ownership,
            replaced_at: None,
            displaced,
        });
    }
    Ok(Ok((
        MapHomeFlow {
            site: site.clone(),
            destination,
            target_function,
            outer: outer.into_boxed_slice(),
            entries: entries.into_boxed_slice(),
            stores: Vec::new(),
            counted: false,
        },
        remaining,
    )))
}
