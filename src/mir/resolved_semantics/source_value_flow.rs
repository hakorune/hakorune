//! Passive source reaching definitions from the sole resolver traversal.
//! These are source identities and predecessor relations, never types or MIR.
use super::shadow::{ShadowBindingOrdinalV0, ShadowRegionIdV0};
use super::{
    BindingRefV1, FunctionOwnerIdV1, ResolvedLexicalRefV1, SourceExprSiteV1, SourceStmtSiteV1,
    VerifiedResolvedFunctionV1,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

impl VerifiedResolvedFunctionV1 {
    /// Distinguish an inconsistent read identity from a read with no entry provenance.
    pub(crate) fn entry_read_origin(
        &self,
        site: &SourceExprSiteV1,
        binding: BindingRefV1,
    ) -> Result<Option<(Arc<VerifiedSourceValueFlowV1>, SourceValueRefV1, BindingRefV1)>, ()> {
        if self.variable_ref(site) != Some(ResolvedLexicalRefV1::Local(binding)) {
            return Err(());
        }
        Ok((|| {
            let flow = self.expression_source().value_flow()?;
            let value = flow.read(site, binding)?;
            let origin = flow.alias_entry_origin(value, |site| self.variable_ref(site))?;
            Some((Arc::clone(flow), value, origin))
        })())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct SourceValueRefV1 {
    owner: FunctionOwnerIdV1,
    slot: usize,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct SourceValueSlotV0(usize);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceValueJoinKindV1 {
    BranchNormal,
    LoopHeader,
    LoopAfter,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SourceValueEdgeV1 {
    ThenNormal,
    ElseNormal,
    LoopEntry,
    Backedge,
    ConditionFalse,
    Break(SourceStmtSiteV1),
    Continue(SourceStmtSiteV1),
}
#[derive(Debug, Clone)]
pub(crate) enum SourceValueOriginV1<B = BindingRefV1, V = SourceValueRefV1> {
    Entry(B),
    Expression(SourceExprSiteV1),
    Join {
        binding: B,
        site: SourceExprSiteV1,
        kind: SourceValueJoinKindV1,
        incoming: Box<[(SourceValueEdgeV1, V)]>,
    },
    Unknown,
}
#[derive(Debug)]
pub(crate) struct VerifiedSourceValueFlowV1 {
    owner: FunctionOwnerIdV1,
    complete: bool,
    nodes: Box<[SourceValueOriginV1]>,
    reads: BTreeMap<SourceExprSiteV1, (BindingRefV1, SourceValueRefV1)>,
}
impl VerifiedSourceValueFlowV1 {
    pub(crate) fn owner(&self) -> FunctionOwnerIdV1 {
        self.owner
    }
    pub(crate) fn is_complete(&self) -> bool {
        self.complete
    }
    pub(crate) fn read_entry_origin(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<(BindingRefV1, Option<BindingRefV1>)> {
        let (binding, value) = self.read_at(site)?;
        let origin = self.alias_entry_origin(value, |site| {
            self.read_at(site)
                .map(|(binding, _)| ResolvedLexicalRefV1::Local(binding))
        });
        Some((binding, origin))
    }

    /// The exact original read, without a guessed binding or value class.
    pub(crate) fn read_at(
        &self,
        site: &SourceExprSiteV1,
    ) -> Option<(BindingRefV1, SourceValueRefV1)> {
        if !self.complete {
            return None;
        }
        self.reads
            .get(site)
            .copied()
            .filter(|(binding, _)| binding.owner() == self.owner)
    }
    pub(crate) fn read(
        &self,
        site: &SourceExprSiteV1,
        binding: BindingRefV1,
    ) -> Option<SourceValueRefV1> {
        if !self.complete || binding.owner() != self.owner {
            return None;
        }
        self.reads
            .get(site)
            .filter(|(original, _)| *original == binding)
            .map(|(_, value)| *value)
    }
    /// Whether this exact generation reaches a read or a subsequent join.
    pub(crate) fn has_consumer_v1(&self, value: SourceValueRefV1) -> bool {
        self.complete && value.owner == self.owner
            && (self.reads.values().any(|(_, read)| *read == value)
                || self.nodes.iter().any(|node| matches!(node,
                    SourceValueOriginV1::Join { incoming, .. }
                        if incoming.iter().any(|(_, input)| *input == value))))
    }

    /// Original Loop join and its complete predecessor census. Readonly
    /// normalization may redirect reads while retaining this original node.
    /// This passive query never picks an incoming or grants a value class.
    pub(crate) fn loop_join(
        &self,
        statement: &SourceStmtSiteV1,
        binding: BindingRefV1,
        kind: SourceValueJoinKindV1,
    ) -> Option<(SourceValueRefV1, &[(SourceValueEdgeV1, SourceValueRefV1)])> {
        if !self.complete
            || binding.owner() != self.owner
            || !matches!(
                kind,
                SourceValueJoinKindV1::LoopHeader | SourceValueJoinKindV1::LoopAfter
            )
        {
            return None;
        }
        let site = SourceExprSiteV1::from_node(statement.node().clone());
        let mut matching =
            self.nodes
                .iter()
                .enumerate()
                .filter_map(|(slot, origin)| match origin {
                    SourceValueOriginV1::Join {
                        binding: original,
                        site: original_site,
                        kind: original_kind,
                        incoming,
                    } if *original == binding
                        && original_site == &site
                        && *original_kind == kind =>
                    {
                        Some((
                            SourceValueRefV1 {
                                owner: self.owner,
                                slot,
                            },
                            incoming.as_ref(),
                        ))
                    }
                    _ => None,
                });
        let result = matching.next()?;
        matching.next().is_none().then_some(result)
    }

    /// Exact original normal-branch join for one source statement and local.
    /// This is passive reaching-definition evidence; consumers still prove
    /// the producer and value class for both ordered arms.
    pub(crate) fn branch_join(
        &self,
        statement: &SourceStmtSiteV1,
        binding: BindingRefV1,
    ) -> Option<(SourceValueRefV1, &[(SourceValueEdgeV1, SourceValueRefV1)])> {
        if !self.complete || binding.owner() != self.owner {
            return None;
        }
        let site = SourceExprSiteV1::from_node(statement.node().clone());
        let mut matching =
            self.nodes
                .iter()
                .enumerate()
                .filter_map(|(slot, origin)| match origin {
                    SourceValueOriginV1::Join {
                        binding: original,
                        site: original_site,
                        kind: SourceValueJoinKindV1::BranchNormal,
                        incoming,
                    } if *original == binding && original_site == &site => Some((
                        SourceValueRefV1 {
                            owner: self.owner,
                            slot,
                        },
                        incoming.as_ref(),
                    )),
                    _ => None,
                });
        let result = matching.next()?;
        matching.next().is_none().then_some(result)
    }

    /// Exact alias provenance only. Computed definitions, joins, unknowns and
    /// cycles cannot claim an entry origin from a convenient predecessor.
    pub(crate) fn alias_entry_origin(
        &self,
        value: SourceValueRefV1,
        reference: impl FnMut(&SourceExprSiteV1) -> Option<ResolvedLexicalRefV1>,
    ) -> Option<BindingRefV1> {
        match self.origin(self.alias_origin(value, reference)?)? {
            SourceValueOriginV1::Entry(binding) => Some(*binding),
            _ => None,
        }
    }
    /// Follow only exact lexical aliases. Terminal expression identity is
    /// retained; branches, unknowns and cycles never select a predecessor.
    pub(crate) fn alias_origin(
        &self,
        value: SourceValueRefV1,
        reference: impl FnMut(&SourceExprSiteV1) -> Option<ResolvedLexicalRefV1>,
    ) -> Option<SourceValueRefV1> {
        self.alias_origin_with_expression_boundary(value, reference, |_| false)
    }
    /// Exact terminal identities across complete Normal branch inputs. The
    /// original flow remains the edge graph; this set grants no common type,
    /// lifetime, read permission, or representative predecessor.
    pub(crate) fn alias_origins_v1(
        &self,
        value: SourceValueRefV1,
        mut reference: impl FnMut(&SourceExprSiteV1) -> Option<ResolvedLexicalRefV1>,
    ) -> Option<BTreeSet<SourceValueRefV1>> {
        fn visit(
            flow: &VerifiedSourceValueFlowV1,
            value: SourceValueRefV1,
            reference: &mut impl FnMut(&SourceExprSiteV1) -> Option<ResolvedLexicalRefV1>,
            active: &mut BTreeSet<SourceValueRefV1>,
            complete: &mut BTreeMap<SourceValueRefV1, bool>,
            origins: &mut BTreeSet<SourceValueRefV1>,
        ) -> bool {
            let Some(value) =
                flow.alias_terminal_with_expression_boundary(value, &mut *reference, |_| false)
            else {
                return false;
            };
            if let Some(valid) = complete.get(&value) {
                return *valid;
            }
            if !active.insert(value) {
                return false;
            }
            let valid = match flow.origin(value) {
                Some(SourceValueOriginV1::Entry(_) | SourceValueOriginV1::Expression(_)) => {
                    origins.insert(value);
                    true
                }
                Some(SourceValueOriginV1::Join {
                    kind: SourceValueJoinKindV1::BranchNormal,
                    incoming,
                    ..
                }) if matches!(
                    incoming.as_ref(),
                    [
                        (SourceValueEdgeV1::ThenNormal, _),
                        (SourceValueEdgeV1::ElseNormal, _)
                    ]
                ) =>
                {
                    let left = visit(flow, incoming[0].1, reference, active, complete, origins);
                    let right = visit(flow, incoming[1].1, reference, active, complete, origins);
                    left && right
                }
                _ => false,
            };
            active.remove(&value);
            complete.insert(value, valid);
            valid
        }
        let mut origins = BTreeSet::new();
        visit(
            self,
            value,
            &mut reference,
            &mut BTreeSet::new(),
            &mut BTreeMap::new(),
            &mut origins,
        )
        .then_some(origins)
    }
    /// Opt-in alias equality uses the SAME complete-input traversal. Distinct
    /// terminal identities stay distinct even when their values compare equal.
    pub(crate) fn unanimous_alias_origin(
        &self,
        value: SourceValueRefV1,
        reference: impl FnMut(&SourceExprSiteV1) -> Option<ResolvedLexicalRefV1>,
    ) -> Option<SourceValueRefV1> {
        let mut origins = self.alias_origins_v1(value, reference)?.into_iter();
        let first = origins.next()?;
        origins.next().is_none().then_some(first)
    }
    /// Retain an original expression boundary selected by its source consumer.
    /// This remains an alias-only walk: no join predecessor can be selected,
    /// and an expression identity alone grants no type/Home/physical evidence.
    pub(crate) fn alias_origin_with_expression_boundary(
        &self,
        value: SourceValueRefV1,
        reference: impl FnMut(&SourceExprSiteV1) -> Option<ResolvedLexicalRefV1>,
        preserve: impl FnMut(&SourceExprSiteV1) -> bool,
    ) -> Option<SourceValueRefV1> {
        let terminal = self.alias_terminal_with_expression_boundary(value, reference, preserve)?;
        matches!(
            self.origin(terminal)?,
            SourceValueOriginV1::Entry(_) | SourceValueOriginV1::Expression(_)
        )
        .then_some(terminal)
    }

    /// A join itself is an exact passive terminal, never a selected incoming.
    /// Consumers must independently prove its complete entry/update/exit law.
    pub(crate) fn alias_terminal_with_expression_boundary(
        &self,
        value: SourceValueRefV1,
        mut reference: impl FnMut(&SourceExprSiteV1) -> Option<ResolvedLexicalRefV1>,
        preserve: impl FnMut(&SourceExprSiteV1) -> bool,
    ) -> Option<SourceValueRefV1> {
        self.alias_terminal_with_read_site(
            value,
            |site| reference(site).map(|reference| (site.clone(), reference)),
            preserve,
        )
    }

    /// Follow an exact expression's read site, which may be a child operand.
    /// This remains passive provenance, never ownership authority.
    pub(crate) fn alias_terminal_with_read_site(
        &self,
        mut value: SourceValueRefV1,
        mut reference: impl FnMut(&SourceExprSiteV1) -> Option<(SourceExprSiteV1, ResolvedLexicalRefV1)>,
        mut preserve: impl FnMut(&SourceExprSiteV1) -> bool,
    ) -> Option<SourceValueRefV1> {
        let mut seen = BTreeSet::new();
        while seen.insert(value) {
            match self.origin(value)? {
                SourceValueOriginV1::Entry(_) | SourceValueOriginV1::Join { .. } => {
                    return Some(value)
                }
                SourceValueOriginV1::Expression(site) => {
                    if preserve(site) {
                        return Some(value);
                    }
                    match reference(site) {
                        Some((read, ResolvedLexicalRefV1::Local(binding))) => {
                            value = self.read(&read, binding)?
                        }
                        None => return Some(value),
                        _ => return None,
                    }
                }
                _ => return None,
            }
        }
        None
    }
    pub(crate) fn origin(&self, value: SourceValueRefV1) -> Option<&SourceValueOriginV1> {
        if !self.complete || value.owner != self.owner {
            return None;
        }
        self.nodes.get(value.slot)
    }
}

type Binding = ShadowBindingOrdinalV0;
pub(super) type SourceFlowStateV0 = Option<BTreeMap<Binding, SourceValueSlotV0>>;
#[derive(Debug, Clone)]
struct LoopFrame {
    region: Option<ShadowRegionIdV0>,
    site: SourceExprSiteV1,
    head: BTreeMap<Binding, SourceValueSlotV0>,
    condition: SourceFlowStateV0,
    exits: Vec<(SourceValueEdgeV1, SourceFlowStateV0)>,
    continues: Vec<(SourceValueEdgeV1, SourceFlowStateV0)>,
}
#[derive(Debug, Clone)]
pub(super) struct SourceValueFlowDraftV1 {
    nodes: Vec<SourceValueOriginV1<Binding, SourceValueSlotV0>>,
    reads: BTreeMap<SourceExprSiteV1, (Binding, SourceValueSlotV0)>,
    state: SourceFlowStateV0,
    loops: Vec<LoopFrame>,
    // Source-owner-local trivial Phi reductions, proved from closed ORIGINAL
    // predecessor snapshots. No type/Home/physical permission is stored here.
    invariant_values: BTreeMap<SourceValueSlotV0, SourceValueSlotV0>,
    complete: bool,
}
impl Default for SourceValueFlowDraftV1 {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            reads: BTreeMap::new(),
            state: Some(BTreeMap::new()),
            loops: Vec::new(),
            invariant_values: BTreeMap::new(),
            complete: true,
        }
    }
}
impl SourceValueFlowDraftV1 {
    fn node(
        &mut self,
        origin: SourceValueOriginV1<Binding, SourceValueSlotV0>,
    ) -> SourceValueSlotV0 {
        let value = SourceValueSlotV0(self.nodes.len());
        self.nodes.push(origin);
        value
    }
    pub(super) fn unavailable(&mut self) {
        self.complete = false;
    }
    pub(super) fn declare(&mut self, binding: Binding, entry: bool) {
        let value = self.node(if entry {
            SourceValueOriginV1::Entry(binding)
        } else {
            SourceValueOriginV1::Unknown
        });
        if let Some(state) = &mut self.state {
            state.insert(binding, value);
        }
    }
    pub(super) fn initialize(&mut self, binding: Binding, expression: Option<SourceExprSiteV1>) {
        let value = self.node(
            expression
                .map(SourceValueOriginV1::Expression)
                .unwrap_or(SourceValueOriginV1::Unknown),
        );
        if let Some(state) = &mut self.state {
            state.insert(binding, value);
        }
    }
    pub(super) fn read(&mut self, site: SourceExprSiteV1, binding: Binding) {
        let value = self
            .state
            .as_ref()
            .and_then(|state| state.get(&binding))
            .copied()
            .unwrap_or_else(|| self.node(SourceValueOriginV1::Unknown));
        if self.reads.insert(site, (binding, value)).is_some() {
            self.unavailable();
        }
    }
    pub(super) fn snapshot(&self) -> SourceFlowStateV0 {
        self.state.clone()
    }
    pub(super) fn restore(&mut self, state: SourceFlowStateV0) {
        self.state = state;
    }
    pub(super) fn drop_bindings(&mut self, bindings: impl IntoIterator<Item = Binding>) {
        if let Some(state) = &mut self.state {
            for binding in bindings {
                state.remove(&binding);
            }
        }
    }
    fn join(
        &mut self,
        site: SourceExprSiteV1,
        kind: SourceValueJoinKindV1,
        bindings: impl IntoIterator<Item = Binding>,
        predecessors: &[(SourceValueEdgeV1, SourceFlowStateV0)],
    ) -> SourceFlowStateV0 {
        if !predecessors.iter().any(|(_, state)| state.is_some()) {
            return None;
        }
        let mut joined = BTreeMap::new();
        for binding in bindings {
            let mut incoming = Vec::new();
            for (edge, state) in predecessors {
                let Some(state) = state else {
                    continue;
                };
                let value = state
                    .get(&binding)
                    .copied()
                    .unwrap_or_else(|| self.node(SourceValueOriginV1::Unknown));
                incoming.push((edge.clone(), value));
            }
            let value = if kind == SourceValueJoinKindV1::BranchNormal
                && incoming.iter().all(|(_, value)| *value == incoming[0].1)
            {
                incoming[0].1
            } else {
                self.node(SourceValueOriginV1::Join {
                    binding,
                    site: site.clone(),
                    kind,
                    incoming: incoming.into_boxed_slice(),
                })
            };
            joined.insert(binding, value);
        }
        Some(joined)
    }
    pub(super) fn branch(
        &mut self,
        site: SourceExprSiteV1,
        entry: &SourceFlowStateV0,
        then_state: SourceFlowStateV0,
        else_state: SourceFlowStateV0,
    ) {
        self.state = self.join(
            site,
            SourceValueJoinKindV1::BranchNormal,
            entry.iter().flat_map(|state| state.keys().copied()),
            &[
                (SourceValueEdgeV1::ThenNormal, then_state),
                (SourceValueEdgeV1::ElseNormal, else_state),
            ],
        );
    }
    pub(super) fn begin_loop(&mut self, site: SourceExprSiteV1) {
        let entry = self.state.clone();
        let mut head = BTreeMap::new();
        for (binding, value) in entry.iter().flat_map(|state| state.iter()) {
            let phi = self.node(SourceValueOriginV1::Join {
                binding: *binding,
                site: site.clone(),
                kind: SourceValueJoinKindV1::LoopHeader,
                incoming: Box::new([(SourceValueEdgeV1::LoopEntry, *value)]),
            });
            head.insert(*binding, phi);
        }
        self.state = entry.map(|_| head.clone());
        self.loops.push(LoopFrame {
            region: None,
            site,
            head,
            condition: None,
            exits: Vec::new(),
            continues: Vec::new(),
        });
    }
    pub(super) fn enter_loop_body(&mut self, region: ShadowRegionIdV0) {
        let frame = self.loops.last_mut().expect("source Loop header exists");
        frame.region = Some(region);
        frame.condition = self.state.clone();
    }
    pub(super) fn exit_loop(
        &mut self,
        region: ShadowRegionIdV0,
        site: SourceStmtSiteV1,
        is_continue: bool,
    ) {
        let state = self.state.take();
        let Some(frame) = self
            .loops
            .iter_mut()
            .rev()
            .find(|frame| frame.region == Some(region))
        else {
            self.unavailable();
            return;
        };
        if is_continue {
            frame
                .continues
                .push((SourceValueEdgeV1::Continue(site), state));
        } else {
            frame.exits.push((SourceValueEdgeV1::Break(site), state));
        }
    }
    pub(super) fn terminate(&mut self) {
        self.state = None;
    }
    /// Compare all original reachable Loop snapshots, not a filtered join
    /// array. Nested readonly loops may lend only their already-proved reduction.
    fn invariant_loop_bindings(&self, frame: &LoopFrame) -> Vec<(Binding, SourceValueSlotV0)> {
        if !self.complete {
            return Vec::new();
        }
        frame
            .head
            .iter()
            .filter_map(|(binding, header)| {
                let SourceValueOriginV1::Join {
                    binding: original,
                    site,
                    kind: SourceValueJoinKindV1::LoopHeader,
                    incoming,
                } = self.nodes.get(header.0)?
                else {
                    return None;
                };
                if original != binding || site != &frame.site {
                    return None;
                }
                let mut entries = incoming
                    .iter()
                    .filter(|(edge, _)| *edge == SourceValueEdgeV1::LoopEntry);
                let (_, entry) = entries.next()?;
                if entries.next().is_some() || entry.0 >= header.0 {
                    return None;
                }
                let anchor = canonical_slot(&self.invariant_values, *entry)?;
                let mut edges = Vec::new();
                for (edge, state) in frame.continues.iter().chain(frame.exits.iter()) {
                    let Some(state) = state else {
                        continue;
                    };
                    if edges.contains(edge)
                        || canonical_slot(&self.invariant_values, *state.get(binding)?)? != *header
                    {
                        return None;
                    }
                    edges.push(edge.clone());
                }
                if edges
                    .iter()
                    .filter(|edge| **edge == SourceValueEdgeV1::ConditionFalse)
                    .count()
                    != 1
                {
                    return None;
                }
                Some((*binding, anchor))
            })
            .collect()
    }
    pub(super) fn finish_loop(&mut self, region: ShadowRegionIdV0) {
        let mut frame = self.loops.pop().expect("source Loop header exists");
        if frame.region != Some(region) {
            self.unavailable();
        }
        frame
            .continues
            .push((SourceValueEdgeV1::Backedge, self.state.take()));
        for (binding, value) in &frame.head {
            let mut extra = Vec::new();
            for (edge, state) in &frame.continues {
                if let Some(state) = state {
                    let incoming = state
                        .get(binding)
                        .copied()
                        .unwrap_or_else(|| self.node(SourceValueOriginV1::Unknown));
                    extra.push((edge.clone(), incoming));
                }
            }
            if let SourceValueOriginV1::Join { incoming, .. } = &mut self.nodes[value.0] {
                *incoming = incoming.iter().cloned().chain(extra).collect();
            } else {
                self.unavailable();
            }
        }
        frame
            .exits
            .push((SourceValueEdgeV1::ConditionFalse, frame.condition.take()));
        let invariant = self.invariant_loop_bindings(&frame);
        let after = self.join(
            frame.site,
            SourceValueJoinKindV1::LoopAfter,
            frame.head.keys().copied(),
            &frame.exits,
        );
        if let Some(after) = &after {
            for (binding, anchor) in invariant {
                // Both original port values share the same pre-Loop anchor.
                // All active snapshots remain untouched until final sealing.
                self.invariant_values.insert(frame.head[&binding], anchor);
                self.invariant_values.insert(after[&binding], anchor);
            }
        }
        self.state = after;
    }

    pub(super) fn seal(
        self,
        owner: FunctionOwnerIdV1,
        binding: impl Fn(Binding) -> BindingRefV1,
        expressions: &BTreeSet<SourceExprSiteV1>,
        statements: &BTreeSet<SourceStmtSiteV1>,
        uses: &BTreeMap<SourceExprSiteV1, ResolvedLexicalRefV1>,
    ) -> Result<VerifiedSourceValueFlowV1, &'static str> {
        if !self.loops.is_empty() {
            return Err("source value flow has unfinished Loop");
        }
        let invariant_values = if self.complete {
            self.invariant_values
        } else {
            BTreeMap::new()
        };
        let canonical =
            |slot| canonical_slot(&invariant_values, slot).ok_or("cyclic source value reduction");
        let count = self.nodes.len();
        let value_ref = |slot: SourceValueSlotV0| SourceValueRefV1 {
            owner,
            slot: slot.0,
        };
        let nodes = self
            .nodes
            .into_iter()
            .map(|node| {
                Ok(match node {
                    SourceValueOriginV1::Entry(original) => {
                        let original = binding(original);
                        if original.owner() != owner {
                            return Err("foreign source value entry");
                        }
                        SourceValueOriginV1::Entry(original)
                    }
                    SourceValueOriginV1::Expression(site) => {
                        if !expressions.contains(&site) {
                            return Err("source value expression not observed");
                        }
                        SourceValueOriginV1::Expression(site)
                    }
                    SourceValueOriginV1::Join {
                        binding: original,
                        site,
                        kind,
                        incoming,
                    } => {
                        let original = binding(original);
                        if original.owner() != owner
                            || incoming.is_empty()
                            || (!expressions.contains(&site)
                                && !statements.iter().any(|stmt| stmt.node() == site.node()))
                            || incoming.iter().any(|(edge, value)| {
                                value.0 >= count
                                    || match edge {
                                        SourceValueEdgeV1::Break(site)
                                        | SourceValueEdgeV1::Continue(site) => {
                                            !statements.contains(site)
                                        }
                                        _ => false,
                                    }
                            })
                        {
                            return Err("invalid source value predecessor");
                        }
                        SourceValueOriginV1::Join {
                            binding: original,
                            site,
                            kind,
                            incoming: incoming
                                .into_vec()
                                .into_iter()
                                .map(|(edge, value)| Ok((edge, value_ref(canonical(value)?))))
                                .collect::<Result<_, &'static str>>()?,
                        }
                    }
                    SourceValueOriginV1::Unknown => SourceValueOriginV1::Unknown,
                })
            })
            .collect::<Result<Box<[_]>, _>>()?;
        let reads = self.reads.into_iter().map(|(site, (original, value))| {
            let original = binding(original);
            if original.owner() != owner || value.0 >= count || !expressions.contains(&site)
                || !matches!(uses.get(&site), Some(ResolvedLexicalRefV1::Local(binding)) if *binding == original) {
                return Err("invalid source value read");
            }
            Ok((site, (original, value_ref(canonical(value)?))))
        }).collect::<Result<_, _>>()?;
        let reads: BTreeMap<_, _> = reads;
        if uses.iter().any(|(site, reference)| {
            matches!(reference, ResolvedLexicalRefV1::Local(_)) && !reads.contains_key(site)
        }) {
            return Err("source value local read missing");
        }
        Ok(VerifiedSourceValueFlowV1 {
            owner,
            complete: self.complete,
            nodes,
            reads,
        })
    }
}

/// Every recorded anchor predates its Header/After, so substitution chains
/// strictly decrease. Corrupted cycles never silently select a predecessor.
fn canonical_slot(
    values: &BTreeMap<SourceValueSlotV0, SourceValueSlotV0>,
    mut value: SourceValueSlotV0,
) -> Option<SourceValueSlotV0> {
    while let Some(next) = values.get(&value) {
        if next.0 >= value.0 {
            return None;
        }
        value = *next;
    }
    Some(value)
}

/// Existing source coordinates, named for query-local graph traversal only.
pub(crate) type SourceBranchIdentityV1 = (usize, SourceValueRefV1, BindingRefV1, SourceStmtSiteV1);

/// Share completed immutable node work; callers retain their domain checks.
pub(crate) fn with_completed_source_node_v1<K: Ord + Clone, V: Clone, E>(
    key: K,
    active: &mut BTreeSet<K>,
    completed: &mut BTreeMap<K, V>,
    cycle: impl FnOnce() -> E,
    evaluate: impl FnOnce(&mut BTreeSet<K>, &mut BTreeMap<K, V>) -> Result<V, E>,
) -> Result<V, E> {
    if !active.insert(key.clone()) {
        return Err(cycle());
    }
    let result = match completed.get(&key) {
        Some(value) => Ok(value.clone()),
        None => evaluate(active, completed),
    };
    active.remove(&key);
    if let Ok(value) = &result {
        completed.insert(key, value.clone());
    }
    result
}
