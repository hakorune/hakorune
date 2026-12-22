//! The one ownership-transition type of the caller-prefix walk (S3b-R1..R3, R8).
//! `HomesV1` is the list of responsibilities a Fault must still close; only the
//! operations here and in the other `local_flow` files change it, always together
//! with the stored-local state that says whether a name is still usable.
use super::*;
use std::ops::Deref;

/// Responsibilities still owed on the current path, in acquisition order.
/// The mutators are visible to the `local_flow` files only; observers go through
/// the `PrefixLocalFlow` operations below.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct HomesV1(Vec<LiveHomeV1>, Vec<BranchTextEndV1>);

impl Deref for HomesV1 {
    type Target = [LiveHomeV1];
    fn deref(&self) -> &[LiveHomeV1] {
        &self.0
    }
}

impl HomesV1 {
    pub(crate) fn entry(homes: Vec<LiveHomeV1>) -> Self {
        Self(homes, Vec::new())
    }
    /// One Call-entry transfer law. Canonical source facts identify each
    /// original Home; no consumer subtracts a different responsibility set.
    pub(crate) fn after_call_entry_v1<'a>(
        prior: &[LiveHomeV1],
        taken: impl IntoIterator<Item = (BindingRefV1, BindingRefV1, &'a OwnedExprSiteV1)>,
    ) -> Option<Self> {
        let mut bindings = std::collections::BTreeSet::new();
        for (binding, root, acquisition) in taken {
            if binding.owner() != root.owner() || acquisition.owner() != binding.owner()
                || !bindings.insert(binding)
                || prior.iter().filter(|home| home.binding() == binding
                    && home.stable_origin() == Some(root)).count() != 1 {
                return None;
            }
        }
        Some(Self::entry(prior.iter().filter(|home| !bindings.contains(&home.binding())).cloned().collect()))
    }

    /// A path-local copy of the current list; later changes stay on the copy until `commit`.
    pub(crate) fn snapshot(homes: &[LiveHomeV1]) -> Self {
        Self(homes.to_vec(), Vec::new())
    }
    /// S3b-R3a: the list a Fault edge closes, newest acquisition first.
    pub(crate) fn fault_order(&self) -> Box<[LiveHomeV1]> {
        self.0.iter().rev().cloned().collect()
    }
    /// S3b-R3a: the list a Normal edge keeps once `moved` have left the frame.
    pub(crate) fn normal_order_after(&self, moved: &[BindingRefV1]) -> Box<[LiveHomeV1]> {
        self.0.iter().rev().filter(|home| !moved.contains(&home.binding())).cloned().collect()
    }
    pub(crate) fn text_ends_v1(&self) -> Vec<BranchTextEndV1> {
        self.1.iter().map(|end| BranchTextEndV1 {
            source: end.source.clone(),
            older: end.older.iter().filter(|home| self.0.contains(home)).cloned().collect(),
        }).collect()
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn join_text_v1(
        then: &Self, otherwise: &Self, sources: &[std::rc::Rc<BranchNormalTextSourceV1>],
    ) -> Option<Self> {
        let (then_homes, mut ends) = then.project_text_arm_v1(sources, 0)?;
        let (else_homes, other) = otherwise.project_text_arm_v1(sources, 1)?;
        if then_homes != else_homes { return None; }
        // Every arm orders the carriers it can actually own. A Static input
        // contributes no acquisition; add that absent row at the other arm's
        // proved position while preserving the order of both subsequences.
        let mut cursor = 0;
        for end in other {
            if let Some(position) = ends.iter().position(|row| row.source.binding() == end.source.binding()) {
                if position < cursor || ends[position] != end { return None; }
                cursor = position + 1;
            } else {
                while cursor < ends.len() && ends[cursor].older.len() < end.older.len() {
                    cursor += 1;
                }
                ends.insert(cursor, end);
                cursor += 1;
            }
        }
        if !ends.windows(2).all(|pair| pair[0].older.len() <= pair[1].older.len()) {
            return None;
        }
        Some(Self(then_homes, ends))
    }

    /// Replay the selected lexical carrier write in the original acquisition slot.
    pub(crate) fn commit_dynamic_rebind_v1(
        &mut self,
        frame: &std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedBindingRebindFrameV1>,
    ) -> bool {
        if !frame.owns_lexical_dynamic_v2() {
            return false;
        }
        let home = LiveHomeV1::DynamicRebind(frame.clone());
        let before = frame.moved_dynamic_initializer_v2()
            .map(|original| LiveHomeV1::Stable(original.binding()))
            .or_else(|| frame.previous_dynamic_home_v2());
        if let Some(before) = before {
            let Some(index) = self.0.iter().position(|home| *home == before) else { return false; };
            self.move_at(index, home);
        } else {
            if self.0.iter().any(|existing| existing.binding() == home.binding()) {
                return false;
            }
            self.install(home);
        }
        true
    }

    pub(crate) fn join_branch_v1(
        then: &Self, otherwise: &Self,
        text: &[std::rc::Rc<BranchNormalTextSourceV1>],
        dynamic: &[std::rc::Rc<BranchNormalDynamicSourceV1>],
    ) -> Option<Self> {
        if dynamic.is_empty() {
            return Self::join_text_v1(then, otherwise, text);
        }
        let mut then = then.project_dynamic_arm_v1(dynamic, 0)?;
        let mut otherwise = otherwise.project_dynamic_arm_v1(dynamic, 1)?;
        let conditional = |home: &LiveHomeV1| matches!(home, LiveHomeV1::DynamicBranch(source)
            if dynamic.iter().any(|expected| std::rc::Rc::ptr_eq(expected, source)));
        let (mut left, mut right) = (then.0.iter().peekable(), otherwise.0.iter().peekable());
        let mut combined = Vec::new();
        while left.peek().is_some() || right.peek().is_some() {
            let home = match (left.peek().copied(), right.peek().copied()) {
                (Some(a), Some(b)) if a == b => { right.next(); left.next() }
                (Some(a), _) if conditional(a) && !otherwise.0.contains(a) => left.next(),
                (_, Some(b)) if conditional(b) && !then.0.contains(b) => right.next(),
                _ => return None,
            }?;
            combined.push(home.clone());
        }
        then.0 = combined.clone();
        otherwise.0 = combined;
        Self::join_text_v1(&then, &otherwise, text)
    }

    fn project_dynamic_arm_v1(
        &self, sources: &[std::rc::Rc<BranchNormalDynamicSourceV1>], arm: usize,
    ) -> Option<Self> {
        let mut homes = self.clone();
        for source in sources {
            let (_, _, input) = source.incoming().get(arm)?;
            let mut positions = self.0.iter().enumerate()
                .filter(|(_, home)| home.binding() == source.binding());
            use super::source_loop::DynamicBranchInputV1 as Input;
            match input {
                Input::Transfer { home, .. } => {
                    let (index, actual) = positions.next()?;
                    if actual != home || positions.next().is_some() { return None; }
                    homes.move_at(index, LiveHomeV1::DynamicBranch(source.clone()));
                }
                Input::Borrowed { support, .. } => {
                    if positions.next().is_some() || !support.supports_dynamic_read_v1(&self.0) {
                        return None;
                    }
                }
                Input::Acquire { prior, .. } => {
                    if prior[..] != self[..] || positions.next().is_some() { return None; }
                    homes.install(LiveHomeV1::DynamicBranch(source.clone()));
                }
            }
        }
        Some(homes)
    }

    fn project_text_arm_v1(
        &self, sources: &[std::rc::Rc<BranchNormalTextSourceV1>], arm: usize,
    ) -> Option<(Vec<LiveHomeV1>, Vec<BranchTextEndV1>)> {
        let mut transferred_homes = BTreeMap::new();
        let mut transferred_carriers = BTreeMap::new();
        for source in sources {
            let (_, _, producer) = source.incoming().get(arm)?;
            let binding = source.binding();
            let mut ordinary = self.0.iter().enumerate().filter(|(_, home)| home.binding() == binding);
            let conditional = self.1.iter().find(|row| row.source.binding() == binding);
            match producer {
                SourceLoopTextProducerV1::Residence(acquisition) => {
                    let (index, LiveHomeV1::Text(home)) = ordinary.next()? else { return None; };
                    if home != acquisition || ordinary.next().is_some() || conditional.is_some() {
                        return None;
                    }
                    transferred_homes.insert(index, source.clone());
                }
                SourceLoopTextProducerV1::BranchNormal(original) => {
                    if ordinary.next().is_some()
                        || conditional.is_none_or(|row| row.source != *original) { return None; }
                    transferred_carriers.insert(binding, source.clone());
                }
                SourceLoopTextProducerV1::Static { .. } => {
                    if ordinary.next().is_some() || conditional.is_some() { return None; }
                }
                _ => return None,
            }
        }
        let kept = |(index, _): &(usize, &LiveHomeV1)| !transferred_homes.contains_key(index);
        let mut ordered: Vec<_> = self.text_ends_v1().into_iter().map(|mut end| {
            if let Some(source) = transferred_carriers.get(&end.source.binding()) {
                end.source = source.clone();
            }
            (end.older.len(), false, end.source)
        }).collect();
        ordered.extend(transferred_homes.iter().map(|(index, source)| (*index, true, source.clone())));
        ordered.sort_by_key(|(position, ordinary, _)| (*position, *ordinary));
        let ends = ordered.into_iter().map(|(position, _, source)| BranchTextEndV1 {
            source,
            older: self.0.iter().take(position).enumerate().filter(&kept).map(|(_, home)| home.clone()).collect(),
        }).collect();
        Some((self.0.iter().enumerate().filter(kept).map(|(_, home)| home.clone()).collect(), ends))
    }

    pub(crate) fn into_boxed_slice(self) -> Box<[LiveHomeV1]> {
        self.0.into_boxed_slice()
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn retain_live_homes_v1(
        &mut self, homes: &[LiveHomeV1],
    ) {
        self.0.retain(|home| homes.contains(home));
    }

    /// Adopt a list computed by a transition on a snapshot or by a join.
    pub(crate) fn commit(&mut self, next: Self) {
        *self = next;
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix::local_flow) fn install(&mut self, home: LiveHomeV1) {
        self.0.push(home);
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix::local_flow) fn release(&mut self, binding: BindingRefV1) {
        self.0.retain(|home| home.binding() != binding);
        self.1.retain(|end| end.source.binding() != binding);
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix::local_flow) fn release_all(&mut self, bindings: &[BindingRefV1]) {
        self.0.retain(|home| !bindings.contains(&home.binding()));
        self.1.retain(|end| !bindings.contains(&end.source.binding()));
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix::local_flow) fn replace_known_v2(
        &mut self, previous: &LiveHomeV1, replacement: LiveHomeV1,
    ) {
        let index = self.0.iter().position(|home| home == previous)
            .expect("validated home slot");
        self.move_at(index, replacement);
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix::local_flow) fn remove_at(&mut self, index: usize) {
        self.0.remove(index);
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix::local_flow) fn move_at(&mut self, index: usize, moved: LiveHomeV1) {
        let original = std::mem::replace(&mut self.0[index], moved);
        for end in &mut self.1 {
            if let Some(older) = end.older.iter_mut().find(|home| **home == original) {
                *older = self.0[index].clone();
            }
        }
    }
}

/// A conditionally owned source carrier with the acquisition order proved at
/// its join. It has no Home; only still-live older Homes affect its End.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BranchTextEndV1 {
    pub(crate) source: std::rc::Rc<BranchNormalTextSourceV1>,
    pub(crate) older: Box<[LiveHomeV1]>,
}

impl<'source> PrefixLocalFlow<'source> {
    /// S3b-R2b: a local move or share keeps its responsibility only when the source,
    /// the destination and the statement sit in one lexical scope.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn same_scope_v1(
        &self,
        destination: BindingRefV1,
        source: BindingRefV1,
        statement: &SourceStmtSiteV1,
    ) -> bool {
        let function = self.input.core();
        let scope = function.binding(destination).map(|row| row.owner_scope());
        scope.is_some()
            && function.binding(source).map(|row| row.owner_scope()) == scope
            && function.exact_scope_containing(statement.node()) == scope
    }

    /// S3b-R2a: a selected `new` acquires its Home on the Normal successor only.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn acquire_selected_home(
        &mut self,
        homes: &mut HomesV1,
        binding: BindingRefV1,
        acquisition: OwnedExprSiteV1,
        construction_source: Option<
            std::rc::Rc<crate::mir::normal_callable_semantic_package::ConstructionSourceStructureV1>,
        >,
        exact: bool,
    ) {
        if exact {
            homes.release(binding);
            homes.install(LiveHomeV1::Acquired { binding, site: acquisition.clone() });
        } else {
            homes.install(LiveHomeV1::Stable(binding));
        }
        self.install_selected_normal_home(binding, acquisition, construction_source);
    }

    /// A selected external birth is a Home without a user-object layout.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn acquire_external_home(
        &mut self,
        homes: &mut HomesV1,
        binding: BindingRefV1,
    ) {
        self.install_bound_value(binding);
        homes.install(LiveHomeV1::Stable(binding));
    }

    /// S3b-R2a: a received call result is owned by the caller from the call site.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn acquire_received_handle(
        &mut self,
        homes: &mut HomesV1,
        binding: BindingRefV1,
        acquisition: &OwnedExprSiteV1,
    ) {
        homes.install(LiveHomeV1::Stable(binding));
        self.install_received_handle(binding, acquisition);
    }

    /// S3b-R2a: a nullable received result is owned only when non-null; the checked release stays.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn acquire_received_nullable(
        &mut self,
        homes: &mut HomesV1,
        binding: BindingRefV1,
        acquisition: &OwnedExprSiteV1,
    ) {
        homes.install(LiveHomeV1::Stable(binding));
        self.install_received_nullable(binding, acquisition);
    }

    /// S3b-R2a: a Map built or received on the Normal successor.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn acquire_map(
        &mut self,
        homes: &mut HomesV1,
        binding: BindingRefV1,
        origin: Option<OwnedExprSiteV1>,
    ) {
        homes.install(LiveHomeV1::Stable(binding));
        self.install_map(binding, origin);
    }

    /// S3b-R2a: a received Mixed is an outcome-dependent obligation whose own loan must survive End.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn acquire_received_mixed(
        &mut self,
        homes: &mut HomesV1,
        loan: crate::mir::normal_callable_semantic_package::MixedLocalCallSourceLoanV1,
        calls: &[super::super::LocalCallObservationV1],
        covered: &std::collections::BTreeSet<OwnedExprSiteV1>,
    ) -> bool {
        let binding = loan.destination();
        if !self.install_received_mixed(loan, calls, covered, homes) {
            return false;
        }
        homes.install(LiveHomeV1::Stable(binding));
        true
    }

    /// S3b-R2a: the holder of a named array is a conditional obligation on the construction's Normal successor.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn acquire_named_array_holder(
        &mut self,
        homes: &mut HomesV1,
        source: crate::mir::resolved_semantics::NamedArrayHolderSourceLoanV1,
    ) {
        let binding = source.binding();
        self.install_named_array_holder(source);
        homes.install(LiveHomeV1::Stable(binding));
    }

    /// S3b-R2a: an opaque Dynamic invocation result keeps its exact frame and lifecycle.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn acquire_dynamic_result(
        &mut self,
        homes: &mut HomesV1,
        binding: BindingRefV1,
        frame: std::rc::Rc<super::super::CheckedInitializerExpressionFrameV1>,
    ) {
        self.install_dynamic_invocation_result(binding, frame);
        homes.install(LiveHomeV1::Stable(binding));
    }

    /// S3b-R2a: a Text residence keeps the exact acquisition of its initializer.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn acquire_text_initializer(
        &mut self,
        homes: &mut HomesV1,
        frame: std::rc::Rc<super::super::CheckedInitializerExpressionFrameV1>,
    ) {
        homes.install(LiveHomeV1::Text(frame.text_acquisition_v1()));
        self.install_text_initializer(frame);
    }

    /// S3b-R2b: a rebind replaces the Home of its target; a loop carrier acquires none.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn rebind_text(
        &mut self,
        homes: &mut HomesV1,
        target: BindingRefV1,
        frame: &std::rc::Rc<super::super::CheckedBindingRebindFrameV1>,
    ) {
        homes.release(target);
        if let Some(previous) = frame.retired_scope_text_v1() {
            let binding = previous.binding();
            homes.release(binding);
            self.locals.remove(&binding);
        }
        if frame.text_loop_carrier_v1().is_none() {
            homes.install(LiveHomeV1::Text(frame.text_acquisition_v1()));
        }
        self.install_text_rebind(std::rc::Rc::clone(frame));
    }

    /// A scalar takes the place of an owned carrier: the Home leaves with it.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn release_replaced_carrier_v1(
        &mut self,
        homes: &mut HomesV1,
        target: BindingRefV1,
    ) {
        homes.release(target);
    }

    /// Arguments leave the caller at Call entry on both entered outcomes.
    /// Preparation retains the pre-entry responsibility list for its Faults.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn release_to_callee(
        &mut self,
        homes: &mut HomesV1,
        bindings: &[BindingRefV1],
    ) {
        homes.release_all(bindings);
        for binding in bindings {
            self.consume_argument_home(*binding);
        }
    }

    /// S3b-R2f: a Home that is returned or stored leaves the frame at that point.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn transfer_out(
        &mut self,
        homes: &mut HomesV1,
        binding: BindingRefV1,
    ) {
        homes.release(binding);
        self.consume_home(binding);
    }

    /// S3b-R2f with the precondition that the list holds the Home exactly once.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn transfer_out_exactly_one(
        &mut self,
        homes: &mut HomesV1,
        binding: BindingRefV1,
    ) -> Result<(), super::super::HomePrefixUnavailableV1> {
        if homes.iter().filter(|home| home.binding() == binding).count() != 1 {
            return Err(super::super::HomePrefixUnavailableV1::SourceMismatch);
        }
        self.transfer_out(homes, binding);
        Ok(())
    }
}
