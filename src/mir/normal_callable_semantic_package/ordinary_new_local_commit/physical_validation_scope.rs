//! A lexical analysis/proof scope for one immutable MIR and projection.
//! Source ownership is still independently checked by each consumer.
use super::physical_boundary::FinishedBindings;
use super::*;
use crate::mir::verification::geometry::{FunctionVerificationFacts, FunctionVerificationGeometry};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

// The retained receipt keeps its address unique for the lifetime of the query.
// An empty entry marks a dynamic proof currently being checked.
type BranchValidationCache = RefCell<BTreeMap<*const (), Option<Rc<dyn Any>>>>;

#[derive(Debug)]
pub(in crate::mir) struct PhysicalValidationState {
    function: *const MirFunction,
    projection: Option<*const FinishedBindings>,
    finalized: bool,
    facts: Rc<FunctionVerificationFacts>,
    completed: BranchValidationCache,
    pub(super) fault_paths: Rc<RefCell<super::root_cleanup_graph::FaultPaths>>,
    complete: Cell<bool>,
}
impl PhysicalValidationState {
    pub(super) fn current(
        ledger: &OrdinaryNewClaimLedgerV1,
        function: &MirFunction,
        projection: Option<&FinishedBindings>,
    ) -> Option<Rc<Self>> {
        ledger.physical_validation_scope.active.borrow().as_ref().filter(|scope| {
            std::ptr::eq(scope.function, function)
                && scope.projection == projection.map(|row| row as *const _)
        }).cloned()
    }
}
/// The emitted Fault tables and temporary indexes used by physical validation.
#[derive(Debug, Default)]
pub(in super::super) struct PhysicalValidationScopeV1 {
    active: RefCell<Option<Rc<PhysicalValidationState>>>,
    shared_fault: RefCell<BTreeMap<FunctionOwnerIdV1, FunctionFaultTailV1>>,
}

pub(in crate::mir) struct PhysicalValidationGuard<'a> {
    owner: &'a PhysicalValidationScopeV1,
    // These borrows prevent mutation until the guard restores the old scope.
    _function: &'a MirFunction,
    _projection: Option<&'a FinishedBindings>,
    previous: Option<Option<Rc<PhysicalValidationState>>>,
}
impl PhysicalValidationGuard<'_> {
    pub(super) fn begin_complete_function_checks(&self) {
        self.owner.active.borrow().as_ref()
            .expect("active physical validation").complete.set(true);
    }
    pub(super) fn validate_fault_incoming(
        &self, owner: FunctionOwnerIdV1, wrapper: &crate::mir::builder::BodyFaultExit,
    ) -> Result<(), String> {
        let active = self.owner.active.borrow();
        let state = active.as_ref().expect("active physical validation");
        let geometry = FunctionVerificationGeometry::borrow(self._function, &state.facts);
        let paths = state.fault_paths.borrow();
        // Only a Fault edge may lead to ReturnFault; the argv failure sits behind one too.
        if geometry.normal_reachable().iter().any(|id| matches!(
            self._function.blocks.get(id).and_then(|block| block.terminator.as_ref()),
            Some(MirInstruction::ReturnFault { .. })))
        {
            return Err(freeze("root-cleanup-graph/normal-fault-return"));
        }
        paths.check_incoming(&geometry)?;
        if let Some(table) = self.owner.shared_fault.borrow().get(&owner) {
            paths.require_normal_inlets(&geometry, wrapper)?;
            // A shared terminal follows a proved inlet or stays unused.
            if table.borrow().terminals().any(|id| !paths.checked_fault_block(id)
                && geometry.actual_incoming_edges(id).next().is_some())
            {
                return Err(freeze("shared-fault/unproved-terminal"));
            }
        }
        Ok(())
    }

    pub(super) fn validate_shared_fault_draft(
        &self, owner: FunctionOwnerIdV1, outer: Option<&MirInstruction>,
    ) -> Result<(), String> {
        let tables = self.owner.shared_fault.borrow();
        if let Some(table) = tables.get(&owner) {
            let active = self.owner.active.borrow();
            let proofs = active.as_ref().expect("active physical validation").fault_paths.borrow();
            table.borrow().validate_draft(self._function, &proofs, outer)?;
        }
        Ok(())
    }
}
impl Drop for PhysicalValidationGuard<'_> {
    fn drop(&mut self) {
        if let Some(previous) = self.previous.take() {
            self.owner.active.replace(previous);
        }
    }
}
impl PhysicalValidationScopeV1 {
    pub(super) fn validate_fault_table_owners(
        &self, root: Option<FunctionOwnerIdV1>, children: &[FunctionOwnerIdV1],
    ) -> Result<(), String> {
        for owner in self.shared_fault.borrow().keys() {
            if Some(*owner) != root && !children.contains(owner) {
                return Err(freeze("shared-fault/owner-missing"));
            }
        }
        Ok(())
    }

    pub(super) fn open<'a>(
        &'a self,
        function: &'a MirFunction,
        projection: Option<&'a FinishedBindings>,
        finalized: bool,
    ) -> PhysicalValidationGuard<'a> {
        let same = self
            .active
            .borrow()
            .as_ref()
            .is_some_and(|scope| {
                scope.finalized == finalized
                    && std::ptr::eq(scope.function, function)
                    && scope.projection == projection.map(|p| p as *const _)
            });
        let previous = if same {
            None
        } else {
            Some(
                self.active
                    .replace(Some(Rc::new(PhysicalValidationState {
                        function,
                        projection: projection.map(|p| p as *const _),
                        finalized,
                        facts: Rc::default(),
                        completed: RefCell::new(BTreeMap::new()),
                        fault_paths: Rc::default(),
                        complete: Cell::new(false),
                    }))),
            )
        };
        PhysicalValidationGuard {
            owner: self,
            _function: function,
            _projection: projection,
            previous,
        }
    }
    pub(super) fn with_shared_fault_bindings<R>(
        &self, owner: FunctionOwnerIdV1, read: impl FnOnce(&[(BasicBlockId, MirInstruction)]) -> R,
    ) -> R {
        let tables = self.shared_fault.borrow();
        match tables.get(&owner) {
            Some(table) => read(table.borrow().bindings()),
            None => read(&[]),
        }
    }

    pub(super) fn shared_fault_owners(&self) -> Vec<FunctionOwnerIdV1> {
        self.shared_fault.borrow().iter().filter_map(|(&owner, table)| {
            (!table.borrow().bindings().is_empty()).then_some(owner)
        }).collect()
    }

    pub(super) fn shared_fault_stages(&self, owner: FunctionOwnerIdV1) -> Vec<BasicBlockId> {
        self.shared_fault.borrow().get(&owner).map_or_else(Vec::new, |table| {
            table.borrow().stages().collect()
        })
    }

    pub(super) fn is_checking_complete_function(&self, function: &MirFunction) -> bool {
        self.active.borrow().as_ref().is_some_and(|scope|
            std::ptr::eq(scope.function, function) && scope.complete.get())
    }

    pub(super) fn checks_complete_function(&self, function: &MirFunction) -> bool {
        self.active.borrow().as_ref().is_none_or(|scope|
            !std::ptr::eq(scope.function, function) || scope.complete.get())
    }
}

pub(crate) fn function_fault_tail_v1(
    ledger: &OrdinaryNewClaimLedgerV1, owner: FunctionOwnerIdV1,
) -> FunctionFaultTailV1 {
    Rc::clone(ledger.physical_validation_scope.shared_fault.borrow_mut().entry(owner).or_default())
}

impl OrdinaryNewClaimLedgerV1 {
    pub(in crate::mir) fn with_function_geometry_v1<R>(
        &self,
        function: &MirFunction,
        check: impl FnOnce(&FunctionVerificationGeometry<'_>) -> R,
    ) -> R {
        let state = self
            .physical_validation_scope
            .active
            .borrow()
            .as_ref()
            .filter(|scope| std::ptr::eq(scope.function, function))
            .cloned();
        match state {
            Some(scope) => check(&FunctionVerificationGeometry::borrow(
                function,
                &scope.facts,
            )),
            None => check(&FunctionVerificationGeometry::new(function)),
        }
    }
    pub(in crate::mir) fn verify_relation_geometry_v1(
        &self,
        relation: &crate::mir::builder::LocalSsaPhysicalRelationV1,
        function: &MirFunction,
        projection: Option<&FinishedBindings>,
    ) -> Result<(), String> {
        self.with_function_geometry_v1(function, |geometry| match projection {
            Some(projection) => relation.verify_projected_with_geometry(geometry, &mut |row| {
                projection.relation_binding_with_geometry(geometry, row)
            }),
            None => relation.verify_with_geometry(geometry),
        })
    }
}

impl CallValidationContextV1<'_> {
    pub(super) fn with_physical_geometry_v1<R>(
        &self,
        function: &MirFunction,
        projection: Option<&FinishedBindings>,
        check: impl FnOnce(
            &FunctionVerificationGeometry<'_>,
            &BranchValidationCache,
        ) -> Result<R, String>,
    ) -> Result<R, String> {
        let ledger = self.ledger();
        let _scope = ledger.physical_validation_scope.open(function, projection, self.is_finalized());
        let scope = Rc::clone(ledger.physical_validation_scope.active.borrow().as_ref().unwrap());
        check(
            &FunctionVerificationGeometry::borrow(function, &scope.facts),
            &scope.completed,
        )
    }
}

#[derive(Debug)]
pub(in super::super) enum RootNewValidation {
    Unregistered,
    Pending(FunctionOwnerIdV1),
    Checked(FunctionOwnerIdV1, physical_boundary::PhysicalBoundary),
    FinishingChecked {
        owner: FunctionOwnerIdV1,
        symbol: String,
        projection: Rc<physical_boundary::FinishedBindings>,
    },
    ArtifactFinalized {
        owner: FunctionOwnerIdV1,
        symbol: String,
        projection: Rc<physical_boundary::FinishedBindings>,
    },
    /// A declaration-only entry has no source function: the handoff was
    /// finalized over the children only.
    ArtifactFinalizedWithoutRoot,
}

/// Physical validation retained for one selected ordinary child.  This is
/// request-local finishing state, not a source receipt or a second owner.
#[derive(Debug)]
pub(in super::super) enum ChildPhysicalValidation {
    Checked {
        symbol: String,
        boundary: physical_boundary::PhysicalBoundary,
    },
    FinishingChecked {
        symbol: String,
        projection: physical_boundary::FinishedBindings,
    },
}

pub(super) use placement::validate_draft_placement;

#[cfg(test)]
#[path = "physical_validation_scope/draft_placement_tests.rs"]
mod draft_placement_tests;

mod placement {
    use super::*;
    use crate::mir::resolved_semantics::home_new_prefix::LifecyclePrefixSourceV1;
    use crate::mir::resolved_semantics::SourcePathSegmentV1 as Step;
    use std::collections::{BTreeSet, HashSet};
    use crate::mir::verification::geometry::normal_successors;

    type Point = (BasicBlockId, usize);
    type Interval = (Point, Option<Point>);
    type Binding = (BasicBlockId, MirInstruction);

    pub(super) fn contains<B: Copy + Eq>(
        (entry, exit): ((B, usize), Option<(B, usize)>),
        effect: (B, usize),
        dominates: impl Fn(B, B) -> bool,
    ) -> bool {
        let reaches = |(block, offset)| {
            if block == effect.0 {
                offset <= effect.1
            } else {
                dominates(block, effect.0)
            }
        };
        reaches(entry) && !exit.is_some_and(reaches)
    }

    struct Placement<'a> {
        mir: &'a MirFunction,
        physical: Option<Rc<PhysicalValidationState>>,
        fault_blocks: BTreeSet<BasicBlockId>,
        geometry: &'a FunctionVerificationGeometry<'a>,
        normal: &'a HashSet<BasicBlockId>,
        regions: BTreeMap<Vec<Step>, Vec<(Option<Step>, Interval)>>,
    }

    impl Placement<'_> {
        fn terminal(&self, block: BasicBlockId) -> Result<Point, String> {
            let body = self
                .mir
                .blocks
                .get(&block)
                .ok_or_else(|| freeze("control-placement/block"))?;
            Ok((block, body.draft_instruction_count()))
        }
        fn region(
            &mut self,
            site: &SourceNodeSiteV1,
            arm: Option<Step>,
            leading: Point,
            trailing: Option<Point>,
        ) -> Result<(), String> {
            if !self.normal.contains(&leading.0) || !self.mir.blocks.contains_key(&leading.0) {
                return Err(format!(
                    "{} {site:?} {leading:?}",
                    freeze("control-placement/entry")
                ));
            }
            self.regions
                .entry(site.segments().to_vec())
                .or_default()
                .push((arm, (leading, trailing)));
            Ok(())
        }
        fn branch(
            &self,
            block: BasicBlockId,
            arms: (BasicBlockId, BasicBlockId),
        ) -> Result<(), String> {
            if !matches!(self.mir.blocks.get(&block).and_then(|body| body.terminator.as_ref()), Some(MirInstruction::Branch { then_bb, else_bb, .. }) if (*then_bb, *else_bb) == arms)
                || [arms.0, arms.1].iter().any(|arm| {
                    self.geometry
                        .actual_predecessors()
                        .get(arm)
                        .is_none_or(|p| p.as_slice() != [block])
                })
            {
                return Err(freeze("control-placement/branch-edge"));
            }
            Ok(())
        }
        fn if_arms(
            &mut self,
            site: &SourceNodeSiteV1,
            arms: (BasicBlockId, BasicBlockId),
            exit: Option<Point>,
        ) -> Result<(), String> {
            self.region(site, Some(Step::IfThenBody), (arms.0, 0), exit)?;
            self.region(site, Some(Step::IfElseBody), (arms.1, 0), exit)
        }
        fn effect(&self, site: &SourceNodeSiteV1, point: Point) -> Result<(), String> {
            if !self.geometry.dominators().is_reachable(point.0) {
                return Err(format!(
                    "{} {site:?} {point:?}",
                    freeze("control-placement/unreachable")
                ));
            }
            let steps = site.segments();
            for index in 0..=steps.len() {
                for (arm, (entry, exit)) in self.regions.get(&steps[..index]).into_iter().flatten()
                {
                    if arm
                        .as_ref()
                        .is_some_and(|arm| !within_arm(arm, steps.get(index)))
                    {
                        continue;
                    }
                    if !contains((*entry, *exit), point, |a, b| {
                        self.geometry.dominators().dominates(a, b)
                    }) {
                        return Err(format!(
                            "{} {site:?} {point:?} {} {entry:?} {exit:?}",
                            freeze("control-placement/interval"),
                            index
                        ));
                    }
                }
            }
            Ok(())
        }
        fn required(&self, site: &SourceNodeSiteV1, point: Point) -> Result<(), String> {
            let steps = site.segments();
            // Use the innermost recorded region with a normal continuation.
            // Conditional operands must run only on the source paths entering their arm.
            let interval = (0..=steps.len()).rev().find_map(|index| {
                self.regions.get(&steps[..index])?.iter().rev()
                    .find_map(|(arm, (entry, exit))| {
                        if arm.as_ref().is_some_and(|arm| !within_arm(arm, steps.get(index))) {
                            return None;
                        }
                        exit.map(|exit| (*entry, exit))
                    })
            });
            if let Some((entry, exit)) = interval {
                let mut visited = BTreeSet::new();
                let mut pending = vec![entry];
                while let Some(cursor) = pending.pop() {
                    if !visited.insert(cursor) {
                        continue;
                    }
                    if cursor.0 == exit.0 && cursor.1 <= exit.1 {
                        if cursor.0 != point.0 || point.1 < cursor.1 || exit.1 <= point.1 {
                            return Err(format!("{} {site:?} {point:?} {entry:?} {exit:?}",
                                freeze("control-placement/effect-bypass")));
                        }
                        continue;
                    }
                    if cursor.0 != point.0 || point.1 < cursor.1 {
                        pending.extend(normal_successors(self.mir, cursor.0).into_iter()
                            .filter(|next| *next != entry.0).map(|next| (next, 0)));
                    }
                }
            }
            Ok(())
        }

        fn bindings(&self, site: &SourceNodeSiteV1, rows: &[Binding]) -> Result<(), String> {
            for binding in rows.iter().filter(|(_, row)| {
                (row.requires_lifecycle_validation() || matches!(row,
                    MirInstruction::Call(_) | MirInstruction::ArrayElementWrite { .. }
                    | MirInstruction::MapLiteralEntryWrite { .. }))
                    && !matches!(
                        row,
                        MirInstruction::FaultFrameEnter { .. }
                            | MirInstruction::ReturnFault { .. }
                            | MirInstruction::InvokeNormalResult { .. }
                    )
            }) {
                self.binding(site, binding)?;
            }
            Ok(())
        }

        fn binding(&self, site: &SourceNodeSiteV1, (block, row): &Binding) -> Result<(), String> {
            let body = self
                .mir
                .blocks
                .get(block)
                .ok_or_else(|| freeze("control-placement/block"))?;
            let leading = body.instructions.len() - body.draft_instruction_count();
            let index = body
                .all_instructions()
                .skip(leading)
                .position(|actual| actual == row)
                .ok_or_else(|| freeze("control-placement/effect-position"))?;
            let point = (*block, index);
            let proved_fault_effect = !self.normal.contains(block) && self.fault_blocks.contains(block)
                && self.physical.as_ref().is_some_and(|scope| {
                scope.fault_paths.borrow().contains_effect(*block, leading + index)
            });
            if !proved_fault_effect {
                self.effect(site, point).map_err(|error| format!("{error} {row:?}"))?;
            }
            if is_primary_effect(row) {
                self.required(site, point)?;
            }
            Ok(())
        }
    }

    fn within_arm(arm: &Step, next: Option<&Step>) -> bool {
        next == Some(arm)
            || matches!(
                (arm, next),
                (Step::IfThenBody, Some(Step::IfThen(_)))
                    | (Step::IfElseBody, Some(Step::IfElse(_)))
                    | (Step::LoopBodyRoot, Some(Step::LoopBody(_)))
            )
    }

    /// Check the ordinary statement stack along Normal edges. An open
    /// statement can leave the stack at its continuation, or across a proved
    /// source transfer. Record only statements that span blocks.
    fn statement_continuations(
        mir: &MirFunction,
        statements: &BTreeMap<&[Step], (Point, Point)>,
        transfers: &BTreeMap<BasicBlockId, (&[Step], &[Step])>,
        returns: &BTreeMap<BasicBlockId, Option<&[Step]>>,
    ) -> Result<(), String> {
        if statements.is_empty() {
            return Ok(());
        }
        let parent = |site: &[Step]| {
            (0..site.len()).rev().find_map(|n| statements.get_key_value(&site[..n]).map(|(key, _)| *key))
        };
        let mut points: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for (&site, &(entry, end)) in statements {
            let parent = parent(site);
            points.entry(entry.0).or_default().push((entry.1, true, site, parent));
            points.entry(end.0).or_default().push((end.1, false, site, parent));
        }
        for points in points.values_mut() {
            points.sort_unstable_by_key(|(offset, enter, site, _)| {
                (*offset, *enter, if *enter { site.len() } else { usize::MAX - site.len() })
            });
        }
        let mut visited = BTreeMap::new();
        let mut pending = vec![(mir.entry_block, None)];
        while let Some((block, mut open)) = pending.pop() {
            if let Some(previous) = visited.insert(block, open) {
                if previous != open {
                    return Err(format!("{} {block:?} {previous:?} {open:?}",
                        freeze("control-placement/statement-continuation")));
                }
                continue;
            }
            for &(_, enter, site, parent) in points.get(&block).into_iter().flatten() {
                let (expected, next) = if enter { (parent, Some(site)) } else { (Some(site), parent) };
                if open != expected {
                    return Err(format!("{} {block:?} {site:?} {expected:?} {open:?}",
                        freeze("control-placement/statement-continuation")));
                }
                open = next;
            }
            if let Some(&site) = returns.get(&block) {
                if open != site.and_then(parent) {
                    return Err(format!("{} {block:?} {site:?} {open:?}",
                        freeze("control-placement/statement-continuation")));
                }
            }
            if let Some(&(exit, loop_site)) = transfers.get(&block) {
                if open != parent(exit) {
                    return Err(format!("{} {block:?} {exit:?} {open:?}",
                        freeze("control-placement/statement-continuation")));
                }
                open = statements.get_key_value(loop_site).map(|(key, _)| *key)
                    .or_else(|| parent(loop_site));
            }
            pending.extend(normal_successors(mir, block).into_iter().map(|target| (target, open)));
        }
        Ok(())
    }

    fn is_primary_effect(row: &MirInstruction) -> bool {
        use crate::mir::instruction::{InvokeOperation, MapInvokeOperation, StringInvokeOperation};
        use hakorune_runtime::box_callable::BoxCallableRole;

        if let MirInstruction::Invoke { operation: InvokeOperation::PluginInvoke(call), .. } = row {
            return call.declaration.role != BoxCallableRole::Fini;
        }
        matches!(row,
            MirInstruction::Call(_) | MirInstruction::ArrayElementWrite { .. }
            | MirInstruction::MapLiteralEntryWrite { .. }
            | MirInstruction::Invoke { operation:
                InvokeOperation::Call { .. } | InvokeOperation::Birth(_)
                | InvokeOperation::DynamicInvocation(_)
                | InvokeOperation::DynamicArrayGet { .. }
                | InvokeOperation::String(StringInvokeOperation::Print { .. })
                | InvokeOperation::Map(MapInvokeOperation::FieldInstallIndexed { .. }
                    | MapInvokeOperation::InstallIndexed { .. } | MapInvokeOperation::InstallCounted { .. }
                    | MapInvokeOperation::InstallValue { .. } | MapInvokeOperation::InstallText { .. }
                    | MapInvokeOperation::InstallEmptyArray { .. } | MapInvokeOperation::InstallBorrowedArray { .. }),
                .. })
    }

    #[cfg(test)]
    pub(super) fn condition_binding_for_test(
        mir: &MirFunction, site: &SourceNodeSiteV1, interval: Interval, binding: &Binding,
    ) -> Result<(), String> {
        let geometry = FunctionVerificationGeometry::new(mir);
        let mut placement = Placement {
            mir,
            geometry: &geometry,
            physical: None,
            fault_blocks: BTreeSet::new(),
            normal: geometry.normal_reachable(),
            regions: BTreeMap::new(),
        };
        placement.region(site, None, interval.0, interval.1)?;
        placement.binding(site, binding)
    }

    pub(in crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit) fn validate_draft_placement(
        ledger: &OrdinaryNewClaimLedgerV1,
        owner: FunctionOwnerIdV1,
        mir: &MirFunction,
    ) -> Result<(), String> {
        CallValidationContextV1::Lowering(ledger).with_local_call_group_tree_v2(owner, |groups| {
            validate_groups(ledger, owner, mir, groups)
        })
    }

    pub(super) fn validate_groups(
        ledger: &OrdinaryNewClaimLedgerV1,
        owner: FunctionOwnerIdV1,
        mir: &MirFunction,
        groups: &[RootLifecyclePrefixBindingGroupV1],
    ) -> Result<(), String> {
        let source = ledger
            .lifecycle_local_call_sites
            .borrow()
            .effects
            .get(&owner)
            .cloned();
        let mut expected = BTreeMap::new();
        let flow = ledger.completion_for_owner(owner)
            .and_then(|completion| completion.cleanup().root_flow());
        for product in flow.into_iter().flat_map(|flow| flow.expression_plans())
            .filter_map(|plan| plan.loop_product_v2())
        {
            let condition = product.source.condition.source();
            let site = OwnedExprSiteV1::new(condition.owner(), condition.nodes()[0].site().clone());
            super::super::insert_free_v1(&mut expected, site, product, || {
                freeze("loop-census/duplicate-source")
            })?;
        }
        let loops = ledger.loop_cond_after_roles.borrow();
        let mut completed = 0;
        for group in groups {
            let Some(packet) = group.source_loop_rc() else { continue; };
            let Some(product) = expected.remove(group.site()) else {
                return Err(freeze("loop-census/extra-or-duplicate"));
            };
            let site = product.source.source.site();
            let role = loops.get(&(owner, site.clone())).ok_or_else(|| freeze("loop-census/role-missing"))?;
            if product.source.source.owner() != owner || role.owner() != owner || role.site() != site
                || !Rc::ptr_eq(packet.product(), product)
                || packet.completed_graph().is_none_or(|graph| !std::ptr::eq(graph, &role.source_proof_v2().graph))
            {
                return Err(freeze("loop-census/source-drift"));
            }
            completed += 1;
        }
        if !expected.is_empty() {
            return Err(freeze("loop-census/group-missing"));
        }
        if completed != loops.keys().filter(|(function, _)| *function == owner).count() {
            return Err(freeze("loop-census/extra-role"));
        }
        let records = ledger.branch_emissions.0.borrow();
        if records.is_empty() && groups.is_empty() {
            return Ok(());
        }
        ledger.with_function_geometry_v1(mir, |geometry| {
            let physical = PhysicalValidationState::current(ledger, mir, None);
            let fault_blocks = physical.as_ref().map_or_else(BTreeSet::new, |scope|
                scope.fault_paths.borrow().all_entry_blocks(mir));
            let mut placement = Placement {
                mir,
                geometry,
                physical,
                fault_blocks,
                normal: geometry.normal_reachable(),
                regions: BTreeMap::new(),
            };
            for ((site, _), row) in records
                .iter()
                .filter(|((_, function), _)| *function == owner)
            {
                let expression_entry = row.split.filter(|(_, _, _, right)| right.is_some()).and(row.condition_entry);
                if let Some(entry) = row.entry.or(expression_entry) {
                    placement.region(site, None, entry, row.statement_end)?;
                }
                if let Some((block, arms, exit, right)) = row.split {
                    placement.branch(block, arms)?;
                    let exit = exit.map(|block| (block, 0));
                    if let Some(entry) = row.condition_entry.or(row.entry) {
                        let condition = if right.is_some() {
                            Step::Lhs
                        } else {
                            Step::IfCondition
                        };
                        placement.region(
                            site,
                            Some(condition),
                            entry,
                            Some(placement.terminal(block)?),
                        )?;
                    }
                    if let Some(right) = right {
                        placement.region(site, Some(Step::Rhs), (right, 0), exit)?;
                    } else {
                        placement.if_arms(site, arms, exit)?;
                    }
                }
            }
            for ((site, _), row) in records
                .iter()
                .filter(|((_, function), _)| *function == owner)
            {
                for point in row.dynamic.values() {
                    for binding in point.acquisition_bindings() {
                        placement.bindings(site, std::slice::from_ref(binding))?;
                    }
                }
            }
            for projection in groups
                .iter()
                .filter_map(RootLifecyclePrefixBindingGroupV1::bool_condition)
            {
                if let Some((site, start, branch, arms)) = projection.loop_draft_split() {
                    let role = loops
                        .get(&(owner, site.clone()))
                        .ok_or_else(|| freeze("control-placement/loop-role"))?;
                    if start != role.source_proof_v2().header() {
                        return Err(freeze("control-placement/loop-condition-start"));
                    }
                    placement.branch(branch, arms)?;
                    placement.region(
                        site.node(),
                        Some(Step::LoopCondition),
                        (start, 0),
                        Some(placement.terminal(branch)?),
                    )?;
                }
            }
            for ((_, site), role) in loops.iter().filter(|((function, _), _)| *function == owner) {
                let graph = &role.source_proof_v2().graph;
                graph.validate_boundary_v2(mir)?;
                // Prove the original live producers before the finished
                // projection can capture a changed definition as its input.
                for (block, row) in role.source_proof_v2().source_dependency_bindings_v2()? {
                    if !geometry.matches_exact_definition(block, &row, true) {
                        return Err(freeze("source-loop/original-producer-drift"));
                    }
                }
                placement.region(
                    site.node(),
                    Some(Step::LoopBodyRoot),
                    (graph.body, 0),
                    graph.after_block().map(|block| (block, 0)),
                )?;
                placement.effect(site.node(), (graph.header, 0))?;
                placement.required(site.node(), (graph.header, 0))?;
                if let Some(after) = graph.after_block() {
                    placement.required(site.node(), (after, 0))?;
                }
            }
            let mut expected = BTreeMap::new();
            match &source {
                Some(Ok(Ok(effects))) => {
                    for effect in ledger
                        .active_lifecycle_effects_v1(effects)
                        .filter(|source| !matches!(source, LifecyclePrefixSourceV1::Loop { .. }))
                    {
                        super::super::insert_free_v1(&mut expected, effect.site(), effect, || {
                            freeze("effect-census/duplicate-source")
                        })?;
                    }
                }
                Some(Ok(Err(reason))) if !groups.is_empty() => return Err(freeze(reason)),
                Some(Err(reason)) if !groups.is_empty() => return Err(reason.clone()),
                _ => {}
            }
            for group in groups
                .iter()
                .filter(|group| group.source_loop_rc().is_none())
            {
                let source = expected.remove(group.site()).ok_or_else(|| {
                    format!(
                        "{} {:?}",
                        freeze("effect-census/extra-or-duplicate"),
                        group.site()
                    )
                })?;
                if !group.matches_source(source) {
                    return Err(freeze("effect-census/source-drift"));
                }
                let original = source.site().site().node();
                if let Some(condition) = group.bool_condition() {
                    for (binding, site) in condition.draft_call_sites() {
                        placement.binding(site, binding)?;
                    }
                    for read in condition.draft_array_reads() {
                        let (binding, site) = read?;
                        placement.binding(site, binding)?;
                    }
                } else {
                    placement.bindings(original, group.bindings())?;
                }
            }
            let mut transfers = BTreeMap::new();
            for ((_, site), role) in loops.iter().filter(|((function, _), _)| *function == owner) {
                use crate::mir::resolved_semantics::source_value_flow::SourceValueEdgeV1 as Edge;
                for edge in &role.source_proof_v2().graph.edges {
                    let from = edge
                        .cleanup
                        .as_ref()
                        .map_or(edge.from, |cleanup| cleanup.from);
                    match &edge.source {
                        Edge::Break(exit) | Edge::Continue(exit) => {
                            placement.effect(exit.node(), placement.terminal(from)?)?;
                            transfers.insert(edge.predecessor, (exit.node().segments(), site.node().segments()));
                        }
                        Edge::Backedge => {
                            let tail = crate::mir::resolved_semantics::SourcePathV1::from_node(
                                site.node(),
                            )
                            .child(Step::LoopBodyRoot)
                            .node();
                            placement.effect(&tail, placement.terminal(from)?)?;
                        }
                        _ => {}
                    }
                }
            }
            for (site, row) in ledger
                .local_commits
                .borrow()
                .iter()
                .filter(|(site, _)| site.owner() == owner)
            {
                let root = site.site().node();
                match row {
                    LocalCommitV1::Counted(row) => {
                        placement.bindings(
                            row.effect.statement.node(),
                            std::slice::from_ref(row.retain()?),
                        )?;
                        for (call, range) in &row.map_store_ranges {
                            let rows = row
                                .bindings
                                .get(range.clone())
                                .ok_or_else(|| freeze("control-placement/store-range"))?;
                            placement.bindings(call.site().node(), rows)?;
                        }
                    }
                    LocalCommitV1::Map(row) => {
                        use super::super::map::MapProgress;
                        if let MapProgress::Emitted {
                            bindings, detail, ..
                        } = &row.progress
                        {
                            for (position, row) in bindings.iter().enumerate() {
                                let source = detail
                                    .iter()
                                    .find(|(_, range)| range.contains(&position))
                                    .map_or(root, |(call, _)| call.site().node());
                                placement.bindings(source, std::slice::from_ref(row))?;
                            }
                        }
                    }
                    LocalCommitV1::OwnedArray(row) => {
                        placement.bindings(root, row.checked_bindings()?)?
                    }
                    LocalCommitV1::Ordinary(_) | LocalCommitV1::Result(_) => {
                        if let Some(NewEmissionProgress::Emitted { bindings, .. }) =
                            row.new_emission()
                        {
                            placement.bindings(root, bindings)?;
                        }
                    }
                    _ => {}
                }
            }
            for ((exit_owner, exit), progress) in ledger.root_exits.borrow().iter() {
                if *exit_owner != owner {
                    continue;
                }
                if let (Some(site), RootHomeExitProgress::Emitted { bindings, .. }) =
                    (exit.explicit_site(), progress)
                {
                    for (block, row) in bindings {
                        if matches!(row, MirInstruction::Return { .. }) {
                            placement.effect(site.node(), placement.terminal(*block)?)?;
                        }
                    }
                    placement.bindings(site.node(), bindings)?;
                }
            }
            if let Some(scopes) = ledger.lexical_cleanup.borrow().get(&owner) {
                for scope in scopes
                    .iter()
                    .filter(|scope| !scope.normal_origins.is_empty())
                {
                    let site = &scope.plan.exit;
                    let start = placement.terminal(scope.from)?;
                    placement.region(site, None, start, Some((scope.continuation, 0)))?;
                    placement.bindings(site, &scope.bindings)?;
                }
            }
            if !expected.is_empty() {
                return Err(freeze("effect-census/missing"));
            }
            let statements = records.iter().filter_map(|((site, function), row)| {
                let (entry, end) = row.entry.zip(row.statement_end)?;
                (*function == owner && entry.0 != end.0).then_some((site.segments(), (entry, end)))
            }).collect();
            let exits = ledger.root_exits.borrow();
            let returns = exits.iter().filter_map(|((function, key), exit)| {
                let RootHomeExitProgress::Emitted { bindings, .. } = exit else { return None };
                if *function != owner { return None; }
                let (block, _) = bindings.iter().find(|(_, row)| matches!(row, MirInstruction::Return { .. }))?;
                Some((*block, key.explicit_site().map(|site| site.node().segments())))
            }).collect();
            statement_continuations(mir, &statements, &transfers, &returns)
        })
    }
}
