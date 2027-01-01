//! The one ownership-transition type of the caller-prefix walk (S3b-R1..R3, R8).
//! `HomesV1` is the list of responsibilities a Fault must still close; only the
//! operations here and in the other `local_flow` files change it, always together
//! with the stored-local state that says whether a name is still usable.
use super::*;
use super::super::SourceLoopValueProducerV1;
use std::ops::Deref;

/// Responsibilities still owed on the current path, in acquisition order.
/// The mutators are visible to the `local_flow` files only; observers go through
/// the `PrefixLocalFlow` operations below.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct HomesV1(Vec<LiveHomeV1>);

impl Deref for HomesV1 {
    type Target = [LiveHomeV1];
    fn deref(&self) -> &[LiveHomeV1] {
        &self.0
    }
}

impl HomesV1 {
    pub(crate) fn entry(homes: Vec<LiveHomeV1>) -> Self {
        Self(homes)
    }
    /// The Header transfers the entry obligation to the Phi without changing
    /// its slot. Initially static Text takes its place at the merge.
    pub(crate) fn loop_header_v1(
        entry: &[LiveHomeV1],
        headers: &std::collections::BTreeMap<BindingRefV1, std::rc::Rc<LoopHeaderValueBasisV1>>,
        declaration_prefixes: &BTreeMap<BindingRefV1, BTreeSet<BindingRefV1>>,
    ) -> Self {
        let mut homes = Self::snapshot(entry);
        for basis in headers.values() {
            let producer = match basis.entry_producer() {
                SourceLoopValueProducerV1::Text(_) =>
                    SourceLoopValueProducerV1::Text(SourceLoopTextProducerV1::Header(basis.clone())),
                SourceLoopValueProducerV1::Dynamic(_) =>
                    SourceLoopValueProducerV1::Dynamic(SourceLoopDynamicProducerV1::Header(basis.clone())),
                SourceLoopValueProducerV1::Scalar(_) => continue,
            };
            let home = LiveHomeV1::LoopCarrier { binding: basis.binding(), producer };
            let index = homes.0.iter().position(|current| current.binding() == basis.binding());
            if let Some(index) = index {
                homes.move_at(index, home);
            } else if matches!(basis.entry_producer(), SourceLoopValueProducerV1::Dynamic(_)) {
                homes.insert_at_declaration(home, declaration_prefixes.get(&basis.binding()));
            } else {
                homes.install(home);
            }
        }
        homes
    }

    fn insert_at_declaration(
        &mut self, home: LiveHomeV1, prefix: Option<&BTreeSet<BindingRefV1>>,
    ) {
        let index = self.iter().position(|current| match prefix {
            Some(prefix) => !prefix.contains(&current.binding())
                && !current.stable_origin().is_some_and(|origin| prefix.contains(&origin)),
            None => current.binding() > home.binding(),
        }).unwrap_or(self.len());
        self.0.insert(index, home);
    }

    pub(crate) fn replace_loop_carrier_v1(&mut self, home: LiveHomeV1) -> bool {
        let Some(index) = self.0.iter().position(|current| {
            matches!(current, LiveHomeV1::LoopCarrier { binding, .. } if *binding == home.binding())
        }) else {
            return false;
        };
        self.move_at(index, home);
        true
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
        Self(homes.to_vec())
    }
    /// S3b-R3a: the list a Fault edge closes, newest acquisition first.
    pub(crate) fn fault_order(&self) -> Box<[LiveHomeV1]> {
        self.0.iter().rev().cloned().collect()
    }
    /// S3b-R3a: the list a Normal edge keeps once `moved` have left the frame.
    pub(crate) fn normal_order_after(&self, moved: &[BindingRefV1]) -> Box<[LiveHomeV1]> {
        self.0.iter().rev().filter(|home| !moved.contains(&home.binding())).cloned().collect()
    }
    /// Replay the selected lexical carrier write in the original acquisition slot.
    pub(crate) fn commit_dynamic_rebind_v1(
        &mut self,
        frame: &std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedBindingRebindFrameV1>,
        declaration_prefix: Option<&BTreeSet<BindingRefV1>>,
    ) -> bool {
        let home = LiveHomeV1::DynamicRebind(frame.clone());
        if frame.owned_dynamic_loop_carrier_v2().is_some() {
            let Some(index) = self.0.iter().position(|previous|
                previous.binding() == home.binding() && frame.evaluation().prior_homes().contains(previous)
            ) else { return false; };
            self.move_at(index, home);
            return true;
        }
        if !frame.owns_lexical_dynamic_v2() {
            return false;
        }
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
            self.insert_at_declaration(home, declaration_prefix);
        }
        true
    }

    /// An owned Text replacement inherits the slot of its exact previous
    /// acquisition. First acquisitions and other residence kinds append.
    pub(crate) fn commit_text_rebind_v1(
        &mut self,
        frame: &std::rc::Rc<super::super::CheckedBindingRebindFrameV1>,
    ) {
        let target = frame.target();
        if let Some(previous) = frame.previous_text_home_v1().filter(|previous| previous.binding() == target) {
            self.replace_known_v2(&previous, LiveHomeV1::Text(frame.text_acquisition_v1()));
            return;
        }
        let home = LiveHomeV1::Text(frame.text_acquisition_v1());
        if frame.text_loop_carrier_v1().is_some() {
            if let Some(index) = self.0.iter().position(|previous| previous.binding() == target
                && frame.evaluation().prior_homes().contains(previous))
            {
                self.move_at(index, home);
                return;
            }
        }
        self.release(target);
        if let Some(previous) = frame.retired_scope_text_v1() {
            self.release(previous.binding());
        }
        self.install(home);
    }

    pub(crate) fn join_branch_v1(
        then: &Self, otherwise: &Self,
        text: &[std::rc::Rc<BranchNormalTextSourceV1>],
        dynamic: &[std::rc::Rc<BranchNormalDynamicSourceV1>],
        declarations: &PrefixLocalFlow<'_>,
    ) -> Option<Self> {
        let project = |homes: &Self, arm| {
            let mut projected = homes.project_dynamic_arm_v1(dynamic, arm, declarations)?;
            for source in text {
                let (_, _, input) = source.incoming().get(arm)?;
                let mut positions = projected.iter().enumerate()
                    .filter(|(_, home)| home.binding() == source.binding());
                let existing = positions.next();
                if positions.next().is_some() {
                    return None;
                }
                match (input, existing) {
                    (SourceLoopTextProducerV1::Static { .. }, None) => {}
                    (SourceLoopTextProducerV1::Residence(expected), Some((index, LiveHomeV1::Text(actual))))
                        if expected == actual => projected.move_at(index, LiveHomeV1::TextBranch(source.clone())),
                    (SourceLoopTextProducerV1::BranchNormal(expected), Some((index, LiveHomeV1::TextBranch(actual))))
                        if expected == actual => projected.move_at(index, LiveHomeV1::TextBranch(source.clone())),
                    (expected, Some((index, LiveHomeV1::LoopCarrier {
                        producer: SourceLoopValueProducerV1::Text(actual), ..
                    }))) if expected == actual =>
                        projected.move_at(index, LiveHomeV1::TextBranch(source.clone())),
                    _ => return None,
                }
            }
            Some(projected)
        };
        let then = project(then, 0)?;
        let otherwise = project(otherwise, 1)?;
        let conditional = |home: &LiveHomeV1| match home {
            LiveHomeV1::DynamicBranch(source) => dynamic.iter().any(|row| std::rc::Rc::ptr_eq(row, source)),
            LiveHomeV1::TextBranch(source) => text.contains(source),
            _ => false,
        };
        let (mut left, mut right) = (then.iter().peekable(), otherwise.iter().peekable());
        let mut combined = Vec::new();
        // Shared rows must match in order. At a common boundary, retain the
        // established arm precedence for conditionally present obligations.
        while left.peek().is_some() || right.peek().is_some() {
            let home = match (left.peek().copied(), right.peek().copied()) {
                (Some(a), Some(b)) if a == b => { right.next(); left.next() }
                (Some(a @ LiveHomeV1::DynamicBranch(_)), _) if conditional(a) && !otherwise.contains(a) => left.next(),
                (_, Some(b)) if conditional(b) && !then.contains(b) => right.next(),
                (Some(a), _) if conditional(a) && !otherwise.contains(a) => left.next(),
                _ => return None,
            }?;
            combined.push(home.clone());
        }
        Some(Self(combined))
    }

    fn project_dynamic_arm_v1(
        &self, sources: &[std::rc::Rc<BranchNormalDynamicSourceV1>], arm: usize,
        declarations: &PrefixLocalFlow<'_>,
    ) -> Option<Self> {
        let mut homes = self.clone();
        for source in sources {
            let (_, _, input) = source.incoming().get(arm)?;
            // Earlier acquisitions can insert a slot ahead of this transfer.
            let mut positions = homes.iter().enumerate()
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
                    homes.insert_at_declaration(LiveHomeV1::DynamicBranch(source.clone()),
                        declarations.dynamic_declaration_prefixes.get(&source.binding()));
                }
            }
        }
        Some(homes)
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
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix::local_flow) fn release_all(&mut self, bindings: &[BindingRefV1]) {
        self.0.retain(|home| !bindings.contains(&home.binding()));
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
        self.0[index] = moved;
    }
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
        replacement: Option<&crate::mir::resolved_semantics::home_new_prefix::LocalHomeReplacementV1>,
    ) {
        let binding = source.binding();
        let home = if source.is_counted_local_v1() {
            LiveHomeV1::Acquired { binding, site: source.construction() }
        } else {
            LiveHomeV1::Stable(binding)
        };
        self.install_named_array_holder(source);
        match replacement {
            Some(replacement) => match &replacement.previous {
                Some(previous) => homes.replace_known_v2(previous, home),
                None => homes.insert_at_declaration(home, None),
            },
            None => homes.install(home),
        }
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
        frame: &std::rc::Rc<super::super::CheckedBindingRebindFrameV1>,
    ) {
        homes.commit_text_rebind_v1(frame);
        if let Some(previous) = frame.retired_scope_text_v1() {
            self.locals.remove(&previous.binding());
        }
        self.install_text_rebind(std::rc::Rc::clone(frame));
    }

    /// A non-owning write consumes the previous Home without acquiring one.
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn release_replaced_home_v1(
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
