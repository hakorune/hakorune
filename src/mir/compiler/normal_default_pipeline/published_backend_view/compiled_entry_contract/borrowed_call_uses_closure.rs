//! Final closure stage: per-function module scan, published corroboration,
//! coverage counts, and the sealed object-view map. Admission and operand
//! classification stay with the parent; this child only finishes.
//! What an input proof may claim for one entry formal is closed here too: the
//! set the callers reach and the set every incoming edge can verify differ.
use super::*;

impl BorrowedCallUses {
    /// A formal reached by a carrier is open, and so is every formal it
    /// forwards to; a sibling argument is not. An entry that publishes the
    /// Integer view checks each caller, so nothing opens it.
    fn open_formals_v1(&self) -> BTreeSet<BindingRefV1> {
        let checked: BTreeSet<_> = self.functions.values()
            .flat_map(|state| state.roots.iter().filter(|(value, _)|
                state.domains.get(value).is_some_and(BorrowedFormalDomainV1::signed_only)))
            .map(|(_, formal)| *formal).collect();
        let mut forwards = BTreeMap::<_, Vec<_>>::new();
        let mut pending = Vec::new();
        for (formal, arrival) in &self.arrivals {
            match arrival {
                Arrival::Carrier => pending.push(*formal),
                Arrival::Forwarded(source) => forwards.entry(*source).or_default().push(*formal),
                Arrival::Verifiable => {}
            }
        }
        let mut open = BTreeSet::new();
        while let Some(formal) = pending.pop() {
            if !checked.contains(&formal) && open.insert(formal) {
                pending.extend(forwards.get(&formal).into_iter().flatten().copied());
            }
        }
        open
    }

    /// Borrowing, forwarding and returning an owned result need no proof; an
    /// acquisition that creates an owner does, and an open formal has none.
    /// Returns, per function, the closed set each demanded formal may publish
    /// as a pair: an acquisition or computed actual demands it, and so it is
    /// demanded from every formal forwarded into it.
    fn close_entry_proofs_v1(&mut self) -> Result<BTreeMap<String, BTreeMap<u32, BorrowedFormalDomainV1>>, String> {
        use crate::mir::resolved_semantics::source_value_class::SourceValueAlternativeV1 as Kind;
        let open = self.open_formals_v1();
        let mut demanded = BTreeSet::new();
        let mut pending: Vec<_> = self.computed_targets.iter().copied().collect();
        for (name, state) in &self.functions {
            if state.acquired.iter().any(|formal| open.contains(formal)) {
                return Err(format!("{} function={name} scan=incoming",
                    fault("borrowed-use/carrier-materialization")));
            }
            pending.extend(state.acquired.iter().copied());
        }
        let mut sources = BTreeMap::<_, Vec<_>>::new();
        let mut targets = BTreeMap::<_, Vec<_>>::new();
        for (formal, arrival) in &self.arrivals {
            if let Arrival::Forwarded(source) = arrival {
                sources.entry(*formal).or_default().push(*source);
                targets.entry(*source).or_default().push(*formal);
            }
        }
        // Text reaches only a destination that states its set, so a formal that
        // lends a Text view or publishes Text demands it from what it feeds.
        let mut text = BTreeSet::new();
        for state in self.functions.values() {
            for (value, formal) in &state.roots {
                if state.domains.get(value).is_some_and(BorrowedFormalDomainV1::text_only) {
                    pending.extend(targets.get(formal).into_iter().flatten().copied());
                } else if state.input_sets.get(value).and_then(BorrowedFormalDomainV1::finite_alternatives_v1)
                    .is_some_and(|kinds| kinds.contains(&Kind::Text)) {
                    text.insert(*formal);
                }
            }
        }
        while let Some(formal) = pending.pop() {
            if demanded.insert(formal) {
                pending.extend(sources.get(&formal).into_iter().flatten().copied());
                if text.contains(&formal) {
                    pending.extend(targets.get(&formal).into_iter().flatten().copied());
                }
            }
        }
        // A published view stays as it is; only a formal without one gains the
        // pair, and only for kinds the C entry check can verify.
        Ok(self.functions.iter().map(|(name, state)| (name.clone(), state.roots.iter()
            .filter(|(value, formal)| demanded.contains(formal) && !open.contains(formal)
                && !state.domains.contains_key(value) && !state.object_views.contains_key(formal))
            .filter_map(|(value, _)| state.input_sets.get(value)
                .filter(|set| set.finite_alternatives_v1().is_some_and(|kinds| kinds.iter().all(|kind|
                    matches!(kind, Kind::Null | Kind::SignedI64 | Kind::Bool | Kind::Text))))
                .map(|set| (value.0, set.clone())))
            .collect())).collect())
    }

    /// Closes every recorded function and returns each callee's sealed
    /// formal object views as `function index -> param value -> canonical
    /// object` — the sealed view, not the physical row, is the authority.
    pub(in crate::mir::compiler::normal_default_pipeline::published_backend_view) fn finish(
        mut self,
        program: &PublishedLifecyclePhysicalProgramV1<'_>,
        module: &crate::mir::MirModule,
    ) -> Result<BTreeMap<u32, ClosedBorrowedEntryV1>, String> {
        let mut pair_proofs = self.close_entry_proofs_v1()?;
        let mut object_views = BTreeMap::new();
        for (name, mut state) in self.functions {
            state.completed_object_views_v1(module)?;
            state.prepare_finite_source_copies_v1()?;
            guarded_arguments::prepare(&mut state)?;
            let function = module
                .functions
                .get(&name)
                .ok_or_else(|| fault("borrowed-use/function-missing"))?;
            formal_return::prepare(&mut state, function, program.functions())?;
            if let Some(source) = program.handoff().root_source() {
                state.finite_birth_arguments_v1(source, program.handoff().birth_actuals().unwrap_or(&[]), function)?;
            }
            let tracked = state.tracked()?;
            state.verify_module(&tracked, function)?;
            state.verify_published(&tracked, function, program.functions())?;
            let views = object_field::object_view_values(&state)?;
            // Keep the admitted entry even when none of its formals has an
            // object class. A zero-call declaration has no Call actual row.
            if !state.roots.is_empty() {
                let index = program
                    .functions()
                    .iter()
                    .position(|function| function.name() == name)
                    .ok_or_else(|| fault("borrowed-use/object-view-function"))?;
                let is_static = program.functions()[index].role().ordinary_target().is_some_and(|key|
                    key.namespace() == hakorune_mir_defs::SameModuleCallableNamespaceV1::StaticBoxMethod);
                let mut formal_sets: BTreeMap<_, _> = state.domains.iter()
                    .map(|(value, domain)| (value.0, ClosedFormalSetV1::Used(domain.clone()))).collect();
                // Demanded pairs exist only for formals the uses did not close.
                for (value, set) in pair_proofs.remove(&name).filter(|_| is_static).unwrap_or_default() {
                    formal_sets.insert(value, ClosedFormalSetV1::DemandedPair(set));
                }
                object_views.insert(index as u32, ClosedBorrowedEntryV1 {
                    finite_input: state.finite_input,
                    object_views: views, formal_sets,
                });
            }
        }
        Ok(object_views)
    }
}

impl FunctionUses {
    /// Same final module scan for production and source-issued acceptance.
    /// Original coordinates and entry are never repaired by this consumer.
    pub(super) fn verify_module(
        &self,
        tracked: &BTreeMap<ValueId, BindingRefV1>,
        function: &MirFunction,
    ) -> Result<(), String> {
        let mut definitions = Scan::default();
        for (block, row) in &function.blocks {
            if *block != row.id {
                return Err(fault("borrowed-use/block-identity"));
            }
            if row
                .return_env
                .as_ref()
                .is_some_and(|values| values.iter().any(|value| tracked.contains_key(value)))
            {
                return Err(fault("borrowed-use/return-env"));
            }
        }
        let mut indexed = Vec::new();
        let mut successors: BTreeMap<BasicBlockId, Vec<BasicBlockId>> = BTreeMap::new();
        for (block, row) in &function.blocks {
            successors.entry(*block).or_default().extend(row.successors.iter().copied());
            for (index, instruction) in row.all_instructions().enumerate() {
                indexed.push(((*block, index), instruction));
            }
        }
        self.verify_text_occurrences_v1(&indexed)?;
        let views = self.scan_views(&tracked, &indexed)?;
        field_write::guards(self, tracked, &views, &indexed)?;
        array_set::guards(self, tracked, &views, &indexed)?;
        let dominates = |from: BasicBlockId, to: BasicBlockId| {
            path_dominates(function.entry_block, &successors, from, to)
        };
        for (coordinate, instruction) in &indexed {
            self.instruction(
                &tracked,
                &views,
                *coordinate,
                instruction,
                &mut definitions,
                &dominates,
            ).map_err(|issue| format!(
                "{issue} function={} scan=module coordinate={coordinate:?} instruction={instruction:?} {}",
                function.signature.name, definition_context(function, instruction),
            ))?;
        }
        self.definitions(tracked, &function.params, &definitions).map_err(|issue| {
            let comparisons: Vec<_> = indexed.iter().filter(|(_, row)| matches!(row, MirInstruction::Compare { .. } | MirInstruction::NullCompare { .. })).collect();
            format!("{issue} function={} scan=module comparisons={comparisons:?}", function.signature.name)
        })
    }

    pub(super) fn verify_published(
        &self,
        tracked: &BTreeMap<ValueId, BindingRefV1>,
        function: &MirFunction,
        rows: &[PublishedLifecyclePhysicalFunctionV1<'_>],
    ) -> Result<(), String> {
        let mut published_rows = rows.iter().filter(|row| row.name() == function.signature.name);
        let published = published_rows
            .next()
            .ok_or_else(|| fault("borrowed-use/published-missing"))?;
        if published_rows.next().is_some() {
            return Err(fault("borrowed-use/published-duplicate"));
        }
        // Publication is checked independently: projection-only operand or
        // definition drift must not inherit the module's proof.
        let mut definitions = Scan::default();
        let mut blocks = BTreeSet::new();
        let mut successors: BTreeMap<BasicBlockId, Vec<BasicBlockId>> = BTreeMap::new();
        let mut indexed = Vec::new();
        for block in published.blocks() {
            if !blocks.insert(block.id()) {
                return Err(fault("borrowed-use/published-block-duplicate"));
            }
            successors
                .entry(block.id())
                .or_default()
                .extend(block.edges().iter().map(|edge| edge.target()));
            for instruction in block
                .instructions()
                .iter()
                .copied()
                .chain(std::iter::once(block.terminator()))
            {
                indexed.push((
                    (block.id(), instruction.index() as usize),
                    instruction.instruction(),
                ));
            }
        }
        for (coordinate, instruction) in &indexed {
            if self.has_source_integer_compare(*coordinate)
                && function.blocks.get(&coordinate.0)
                    .and_then(|block| block.all_instructions().nth(coordinate.1)) != Some(*instruction) {
                return Err(fault("borrowed-use/published-compare-instruction"));
            }
        }
        self.verify_text_occurrences_v1(&indexed)?;
        let views = self.scan_views(tracked, &indexed)?;
        field_write::guards(self, tracked, &views, &indexed)?;
        array_set::guards(self, tracked, &views, &indexed)?;
        for block in published.blocks() {
            for edge in block.edges() {
                if edge.args().is_some_and(|args| {
                    args.values
                        .iter()
                        .any(|value| tracked.contains_key(value) || views.views.contains_key(value))
                }) {
                    return Err(fault("borrowed-use/published-edge"));
                }
            }
        }
        let dominates = |from: BasicBlockId, to: BasicBlockId| {
            path_dominates(published.entry(), &successors, from, to)
        };
        for (coordinate, instruction) in &indexed {
            self.instruction(
                tracked,
                &views,
                *coordinate,
                instruction,
                &mut definitions,
                &dominates,
            ).map_err(|issue| format!(
                "{issue} function={} scan=published coordinate={coordinate:?} instruction={instruction:?} {}",
                function.signature.name, definition_context(function, instruction),
            ))?;
        }
        self.definitions(tracked, published.params(), &definitions)
            .map_err(|issue| format!("{issue} function={} scan=published", function.signature.name))
    }
}

// Failure-only context for the original definition; no permission or rewrite.
fn definition_context(function: &MirFunction, instruction: &MirInstruction) -> String {
    let Some(dst) = instruction.dst_value() else { return String::new() };
    let uses: Vec<_> = function.blocks.iter().flat_map(|(block, body)|
        body.all_instructions().enumerate().filter_map(move |(index, row)|
            row.used_values().contains(&dst).then_some((*block, index, row))))
        .collect();
    let return_env: Vec<_> = function.blocks.iter().filter_map(|(block, body)|
        body.return_env.as_ref().is_some_and(|values| values.contains(&dst)).then_some(*block))
        .collect();
    format!("definition_uses={uses:?} return_env={return_env:?} origin={:?}",
        function.metadata.value_origin_callers.get(&dst))
}

impl FunctionUses {
    pub(super) fn scalar_operands_v1(&self, tracked: &BTreeMap<ValueId, BindingRefV1>, views: &ViewScan,
        instruction: &MirInstruction, accepts: impl Fn(&BorrowedFormalDomainV1) -> bool,
    ) -> bool {
        instruction.used_values().iter().all(|value| {
            let Some(formal) = tracked.get(value).or(views.views.get(value)) else { return true };
            let mut roots = self.roots.iter().filter(|(_, root)| *root == formal).peekable();
            roots.peek().is_some() && roots.all(|(value, _)| self.domains.get(value).is_some_and(&accepts))
        })
    }

    pub(super) fn finite_scalar_operand_v1(&self, tracked: &BTreeMap<ValueId, BindingRefV1>, views: &ViewScan,
        coordinate: Coordinate, instruction: &MirInstruction,
    ) -> bool {
        if matches!(instruction, MirInstruction::NullCompare { .. }) { return false; }
        if self.finite_scalar_bindings.get(&coordinate) != Some(instruction) { return false; }
        // Raw tag equality must consume the exact null-use admission even for
        // a signed-only/Bool-only incoming SUM. Scalar permission cannot skip it.
        if matches!(instruction, MirInstruction::Compare { op: crate::mir::CompareOp::Eq, lhs, rhs, .. }
            if views.null_consts.contains(lhs) || views.null_consts.contains(rhs)) { return false; }
        match instruction {
            MirInstruction::Branch { .. } => self.finite_input
                && self.scalar_operands_v1(tracked, views, instruction, BorrowedFormalDomainV1::bool_only),
            MirInstruction::BinOp { .. } => self.scalar_operands_v1(tracked, views, instruction,
                |domain| domain.caller_integer_check() || self.finite_input && domain.signed_only()),
            MirInstruction::Copy { .. } | MirInstruction::Phi { .. } | MirInstruction::Compare { .. } =>
                self.scalar_operands_v1(tracked, views, instruction, |domain|
                    domain.caller_integer_check() || self.finite_input && (domain.signed_only() || domain.bool_only())),
            _ => false,
        }
    }
}
