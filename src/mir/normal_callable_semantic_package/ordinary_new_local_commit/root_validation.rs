//! Final-root validation is separate from local New emission state changes.

use super::*;
use std::collections::BTreeSet;

#[path = "scalar_finishing_liveness.rs"]
mod scalar_finishing_liveness;

#[cfg(test)]
#[path = "terminal_field_projection_tests.rs"]
mod terminal_field_projection_tests;

#[cfg(test)]
#[path = "terminal_literal_storage_tests.rs"]
mod terminal_literal_storage_tests;

impl OrdinaryNewClaimLedgerV1 {
    pub(super) fn seal_physical_observations_v1(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> Result<(), String> {
        let roots = self
            .root_local_call_bindings
            .borrow()
            .get(&owner)
            .cloned()
            .unwrap_or_default();
        for group in RootLifecyclePrefixBindingGroupV1::snapshot_tree_v2(&roots) {
            group.seal_physical_observations_v1()?;
        }
        Ok(())
    }
    /// Called on the exact physical root after all module finalization passes.
    /// Script-only packages never register a callable root; an empty New set
    /// does not erase a registered root's validation obligation.
    pub(crate) fn validate_finalized_new_root(
        &self,
        function: &MirFunction,
    ) -> Result<RootOrdinaryNewObservation, String> {
        let mut state = self.root_validation.borrow_mut();
        let owner = match *state {
            RootNewValidation::Unregistered => return Ok(RootOrdinaryNewObservation::NotIssued),
            RootNewValidation::Pending(owner) => owner,
            RootNewValidation::Checked(..)
            | RootNewValidation::FinishingChecked { .. }
            | RootNewValidation::ArtifactFinalized { .. }
            | RootNewValidation::ArtifactFinalizedWithoutRoot => {
                return Err(freeze("duplicate-root-validation"));
            }
        };
        self.seal_physical_observations_v1(owner)?;
        self.main_arguments_projected_bindings_v1(function, |row| Ok(row.clone()))?;
        let _physical_scope = self.physical_validation_scope.open(function, None, false);
        self.validate_terminal_unit_return(owner, function)?;
        self.validate_field_reads(owner, function)?;
        self.validate_terminal_scalar_literal_return_projected(owner, function, None)?;
        let observation = self.finalized_root_observation(owner)?;
        let boundary = self.capture_owner_physical_boundary_v1(owner, function)?;
        *state = RootNewValidation::Checked(owner, boundary);
        Ok(observation)
    }

    /// Recheck every selected ordinary child against the same physical
    /// boundary captured at draft finalization. The function symbol is only a
    /// physical draft locator; source ownership remains the owner-indexed
    /// ledger row.
    pub(crate) fn validate_finalized_child_functions(
        &self,
        module: &crate::mir::MirModule,
        artifact: bool,
    ) -> Result<BTreeSet<String>, String> {
        let owners: Vec<_> = self
            .child_physical_validation
            .borrow()
            .keys()
            .copied()
            .collect();
        self.physical_validation_scope.validate_fault_table_owners(self.root_owner(), &owners)?;
        let mut covered = BTreeSet::new();
        for owner in owners {
            let mut states = self.child_physical_validation.borrow_mut();
            let state = states
                .get_mut(&owner)
                .ok_or_else(|| freeze("child-physical-state-missing"))?;
            let ChildPhysicalValidation::Checked { symbol, boundary } = state else {
                return Err(freeze("duplicate-child-finishing-validation"));
            };
            let function = module
                .functions
                .get(symbol)
                .ok_or_else(|| freeze("child-definition-missing"))?;
            if function.signature.name != *symbol || !covered.insert(symbol.clone()) {
                return Err(freeze("child-definition-symbol-drift"));
            }
            let bindings = self.lifecycle_bindings(owner, CallValidationContextV1::Lowering(self))?;
            let mut projection = boundary.project(function)?;
            // Source consumers borrow only a completely checked physical
            // projection, including its exact dead-producer omissions.
            boundary.validate_complete(function, &mut projection, &bindings)?;
            let _physical_scope =
                self.physical_validation_scope.open(function, Some(&projection), false);
            _physical_scope.begin_complete_function_checks();
            self.validate_owner_body(owner, function, &projection, true)?;
            self.validate_finished_operations_v1(owner, function, &projection, true)?;
            if artifact {
                // Children share the root's inadmissibility contract: a
                // RetainedUnavailable commit row is source-unavailable, not a
                // stray coverage site. Mirror the root's observation ordering
                // so the same failure class reports the same terminal.
                let retained: Vec<_> = self
                    .local_commits
                    .borrow()
                    .values()
                    .filter(|row| row.owner() == owner)
                    .filter_map(|row| {
                        let row = row.ordinary()?;
                        matches!(
                            row.emission,
                            NewEmissionProgress::RetainedUnavailable { .. }
                        )
                        .then(|| {
                            format!(
                                "{:?} decl={:?} construction={:?} home_prefix_err={} children={}",
                                row.emission,
                                row.declaration,
                                &row.original.construction,
                                row.home_prefix.is_err(),
                                row.original.children.is_some()
                            )
                        })
                    })
                    .collect();
                if !retained.is_empty() {
                    return Err(format!(
                        "{} owner={owner:?} symbol={symbol} retained={retained:?}",
                        freeze("artifact-source-unavailable"),
                    ));
                }
                self.validate_artifact_lifecycle_coverage(owner, function, projection.recorded())?;
            }
            super::root_cleanup_graph::complete_fault_inlet_checks(self, owner, function, Some(&projection), &_physical_scope)?;
            drop(_physical_scope);
            *state = ChildPhysicalValidation::FinishingChecked {
                symbol: symbol.clone(),
                projection,
            };
        }
        Ok(covered)
    }

    fn validate_owner_body(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
        projection: &super::physical_boundary::FinishedBindings,
        child: bool,
    ) -> Result<(), String> {
        self.validate_new_emissions(owner, function, Some(projection))?;
        if !child {
            self.validate_terminal_unit_return(owner, function)?;
            self.validate_root_home_exit(owner, function, Some(projection))?;
        }
        self.validate_field_reads_with_projection_v1(
            owner,
            function,
            CallValidationContextV1::Lowering(self),
            Some(projection),
            |binding| projection.binding(binding.0, &binding.1),
            |copy| projection.borrowed_copy_coordinate(function, copy).map(|_| ()),
        )?;

        self.validate_terminal_scalar_literal_return_projected(owner, function, Some(projection))?;
        if child {
            self.validate_root_home_exit(owner, function, Some(projection))?;
        }

        let context = CallValidationContextV1::Lowering(self);
        for point in self.branch_emissions.0.borrow().iter()
            .filter(|((_, branch_owner), _)| *branch_owner == owner)
            .flat_map(|(_, branch)| branch.dynamic.values())
        {
            point.validate(context, function, Some(projection))?;
        }

        Ok(())
    }

    /// The exit ownership rows of the finished root and children, by their
    /// finished symbol. An owner whose exits were never validated after
    /// finishing stays unconfirmed.
    pub(crate) fn finished_exit_ownership_rows_v1(
        &self,
    ) -> crate::mir::verification::ownership_coverage::ExitOwnershipRowsV1 {
        use crate::mir::verification::ownership_coverage::{ExitOwnershipRowV1, UnconfirmedOwnershipV1};
        let rows = self.exit_ownership_rows.borrow();
        let birth_takes = self.finished_birth_takes_v1();
        let row = |owner: FunctionOwnerIdV1, symbol: &String| ExitOwnershipRowV1 {
            owner,
            birth_takes: birth_takes.clone(),
            take: None,
            exits: rows.get(&owner).cloned().unwrap_or(Err((None, "exit-validation-not-run"))).map_err(|(exit, reason)| {
                UnconfirmedOwnershipV1 { function: symbol.clone(), exit: exit.map(|site| format!("{:?}", site.node().segments())), reason }
            }),
        };
        let mut finished = crate::mir::verification::ownership_coverage::ExitOwnershipRowsV1::new();
        match &*self.root_validation.borrow() {
            RootNewValidation::FinishingChecked { owner, symbol, .. }
            | RootNewValidation::ArtifactFinalized { owner, symbol, .. } => {
                finished.insert(symbol.clone(), row(*owner, symbol));
            }
            _ => {}
        }
        for (owner, state) in self.child_physical_validation.borrow().iter() {
            if let ChildPhysicalValidation::FinishingChecked { symbol, .. } = state {
                finished.insert(symbol.clone(), row(*owner, symbol));
            }
        }
        finished
    }

    /// Recheck the same retained source obligations after compiler finishing.
    /// The early observation cannot authorize a modified function. No source
    /// products are reconstructed from the final CFG or its metadata.
    pub(crate) fn validate_after_compiler_finishing(
        &self,
        function: &MirFunction,
    ) -> Result<(), String> {
        self.validate_finished_root(function, false)
    }

    pub(crate) fn validate_artifact_after_compiler_finishing(
        &self,
        function: &MirFunction,
    ) -> Result<(), String> {
        self.validate_finished_root(function, true)
    }

    /// Shared finished operations retain each role's historical check order.
    /// Only child functions carry the borrowed comparison obligation here.
    fn validate_finished_operations_v1(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
        projection: &super::physical_boundary::FinishedBindings,
        child: bool,
    ) -> Result<(), String> {
        self.verify_finished_scalar_operations_v1(owner, function, |original| {
            projection.relation_binding(function, original)
        })?;
        if child {
            self.verify_finished_borrowed_compares_v1(owner, function, |original| {
                projection.required_recorded_binding(original, "borrowed-compare")
            })?;
        }
        self.verify_finished_borrowed_muls_v1(owner, function, |original| {
            projection.required_recorded_binding(original, "borrowed-mul")
        })?;
        self.validate_forwarded_copies(owner, function, projection)
    }

    fn validate_finished_root(&self, function: &MirFunction, artifact: bool) -> Result<(), String> {
        let mut state = self.root_validation.borrow_mut();
        if artifact && !matches!(*state, RootNewValidation::Checked(..)) {
            return Err(freeze("artifact-root-not-checked"));
        }
        let (owner, boundary) = match &*state {
            RootNewValidation::Unregistered => return Ok(()),
            RootNewValidation::Checked(owner, boundary) => (*owner, boundary),
            RootNewValidation::Pending(_) => return Err(freeze("root-before-draft-validation")),
            RootNewValidation::FinishingChecked { .. }
            | RootNewValidation::ArtifactFinalized { .. }
            | RootNewValidation::ArtifactFinalizedWithoutRoot => {
                return Err(freeze("duplicate-finishing-validation"));
            }
        };
        let bindings = self.lifecycle_bindings(owner, CallValidationContextV1::Lowering(self))?;
        let mut projection = boundary.project(function)?;
        boundary.validate_complete(function, &mut projection, &bindings)?;
        let _physical_scope = self.physical_validation_scope.open(function, Some(&projection), false);
        _physical_scope.begin_complete_function_checks();
        self.validate_owner_body(owner, function, &projection, false)?;
        self.main_arguments_projected_bindings_v1(function, |original| {
            projection.required_recorded_binding(original, "main-arguments")
        })?;
        self.validate_finished_operations_v1(owner, function, &projection, false)?;
        // The finishing projection may rewrite block identities. Rebind each
        // already-issued Call payload at its own exit before the handoff
        // moves it affinely.
        for site in self.terminal_relation.keys() {
            if self
                .verified_terminal_call_source_v1(owner, site)?
                .is_some()
            {
                self.rebind_root_call_entry(owner, site, &projection)?;
            }
        }
        let observation = self.finalized_root_observation(owner)?;
        if artifact
            && !matches!(
                observation,
                RootOrdinaryNewObservation::SourceCompleteAtFinalization
                    | RootOrdinaryNewObservation::NoSelectedLocalNew
            )
        {
            return Err(format!(
                "{} owner={owner:?} debug={:?} pending_return={} homes={:?}",
                freeze("artifact-source-unavailable"),
                observation,
                self.has_pending_object_return_v1(owner),
                self.root_completion
                    .get()
                    .and_then(|row| row.as_ref().ok())
                    .and_then(|row| row.cleanup().root_flow())
                    .map(|flow| flow.terminal_homes().map(|homes| homes.len())),
            ));
        }
        if observation != function.root_ordinary_new_observation() {
            return Err(freeze("root-observation-drift"));
        }
        if artifact {
            self.validate_artifact_lifecycle_coverage(owner, function, projection.recorded())?;
        }
        super::root_cleanup_graph::complete_fault_inlet_checks(self, owner, function, Some(&projection), &_physical_scope)?;
        drop(_physical_scope);
        *state = RootNewValidation::FinishingChecked {
            owner,
            symbol: function.signature.name.clone(),
            projection: Rc::new(projection),
        };
        Ok(())
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(super) fn validate_terminal_unit_return(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
    ) -> Result<(), String> {
        let units: Vec<&TerminalUnitReturnV1> = self
            .terminal_relation
            .values()
            .filter_map(|relation| match relation {
                TerminalRelationV1::Unit(row) => Some(row),
                _ => None,
            })
            .collect();
        if units.is_empty() {
            return Ok(());
        }
        if units.iter().any(|relation| relation.owner() != owner) {
            return Err(freeze("unit-return-owner-drift"));
        }
        let count = function
            .blocks
            .values()
            .flat_map(|block| block.all_instructions())
            .filter(|instruction| matches!(instruction, MirInstruction::Return { value: None }))
            .count();
        if count != units.len() {
            return Err(freeze("unit-return-control-drift"));
        }
        Ok(())
    }
}

impl OrdinaryNewClaimLedgerV1 {

    pub(super) fn validate_terminal_scalar_literal_return_projected(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
        projection: Option<&super::physical_boundary::FinishedBindings>,
    ) -> Result<(), String> {
        let relations: Vec<_> = self
            .terminal_relations_for_owner(owner)
            .into_iter()
            .filter_map(|relation| match relation {
                TerminalRelationV1::IntegerLiteral(row) => Some((
                    row.return_site(),
                    crate::mir::ConstValue::Integer(row.value()),
                )),
                TerminalRelationV1::BoolLiteral(row) => {
                    Some((row.return_site(), crate::mir::ConstValue::Bool(row.value())))
                }
                _ => None,
            })
            .collect();
        if relations.is_empty() {
            return Ok(());
        }
        for (site, literal) in relations {
            let value = if self.terminal_scalar_uses_child_storage(owner, site) {
                self.terminal_scalar_literal_values
                    .borrow()
                    .get(&(owner, site.clone()))
                    .cloned()
            } else {
                self.terminal_scalar_literal_value
                    .borrow()
                    .get(site)
                    .cloned()
            };
            let Some(value) = value else {
                return Err(freeze("literal-unconsumed"));
            };
            let emission = value;
            let value = emission.value;
            let producer = emission
                .producer
                .as_ref()
                .ok_or_else(|| freeze("literal-producer-unconsumed"))?;
            let returned_binding = emission
                .returned
                .as_ref()
                .ok_or_else(|| freeze("literal-return-unconsumed"))?;
            for original in [producer, returned_binding] {
                let binding = match projection {
                    Some(projection) => projection.required_binding(&original, || freeze("literal-physical-drift"))?,
                    None => original.clone(),
                };
                if !function.blocks.get(&binding.0).is_some_and(|block| {
                    block
                        .all_instructions()
                        .filter(|actual| *actual == &binding.1)
                        .count()
                        == 1
                }) {
                    return Err(freeze("literal-physical-drift"));
                }
            }
            let exact = function.blocks.values().flat_map(|block| block.all_instructions()).filter(|instruction|
                matches!(instruction, MirInstruction::Const { dst, value: actual } if *dst == value && actual == &literal)).count();
            let returned = function.blocks.values().flat_map(|block| block.all_instructions()).filter(|instruction|
                matches!(instruction, MirInstruction::Return { value: Some(actual) } if *actual == value)).count();
            if exact != 1 || returned != 1 {
                return Err(freeze("literal-physical-drift"));
            }
        }
        Ok(())
    }
}

impl OrdinaryNewClaimLedgerV1 {
    fn validate_artifact_lifecycle_coverage(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
        cleanup: &[(BasicBlockId, MirInstruction)],
    ) -> Result<(), String> {
        if self
            .local_commits
            .borrow()
            .values()
            .filter(|row| row.owner() == owner)
            .any(|row| !row.is_complete())
        {
            return Err(freeze("artifact-emission-unchecked"));
        }
        let mut expected = Vec::new();
        for (block, instruction) in cleanup {
            if instruction.requires_lifecycle_validation()
                && !expected.contains(&(*block, instruction))
            {
                expected.push((*block, instruction));
            }
        }
        for block in function.blocks.values() {
            for (instruction_index, actual) in block
                .all_instructions()
                .enumerate()
                .filter(|(_, i)| i.requires_lifecycle_validation())
            {
                let index = expected
                    .iter()
                    .position(|(id, instruction)| *id == block.id && *instruction == actual)
                    .ok_or_else(|| {
                        format!(
                            "{} function={} block={:?} instruction_index={} instruction={:?}",
                            freeze("artifact-unowned-lifecycle-site"),
                            function.signature.name,
                            block.id,
                            instruction_index,
                            actual
                        )
                    })?;
                expected.swap_remove(index);
            }
        }
        if !expected.is_empty() {
            return Err(freeze("artifact-lifecycle-residual"));
        }
        Ok(())
    }
}

impl OrdinaryNewClaimLedgerV1 {
    pub(super) fn source_local_copies(
        &self,
        owner: FunctionOwnerIdV1,
    ) -> Result<Vec<(ValueId, ValueId)>, String> {
        let mut result = Vec::new();
        for row in self
            .local_commits
            .borrow()
            .values()
            .filter(|row| row.owner() == owner)
        {
            let LocalCommitV1::Ordinary(row) = row else {
                continue;
            };
            let NewEmissionProgress::Emitted {
                result: emitted, ..
            } = &row.emission
            else {
                continue;
            };
            let local = row
                .emission
                .local()
                .ok_or_else(|| freeze("source-copy-local-unavailable"))?;
            result.push((local, *emitted));
        }
        // Evaluated and nonowning get Locals retain the same completed receipt
        // and boundary Copy law. Text reuse has no Copy.
        CallValidationContextV1::Lowering(self).with_local_call_group_tree_v2(owner, |groups| {
            result.extend(groups.iter()
                .filter_map(|group| group.initializer_copy_receipt_v1())
                .map(|(local, value, _)| (local, value)));
            Ok(result)
        })
    }

    pub(super) fn validate_forwarded_copies(
        &self,
        owner: FunctionOwnerIdV1,
        function: &MirFunction,
        projection: &super::physical_boundary::FinishedBindings,
    ) -> Result<(), String> {
        for ((row_owner, _), progress) in self.root_exits.borrow().iter() {
            if *row_owner != owner {
                continue;
            }
            let RootHomeExitProgress::Emitted { entry, .. } = progress else {
                continue;
            };
            for original in entry.copy_dependencies(self)? {
                let finished = projection.required_binding(&original, || freeze("forwarded-copy/removed"))?;
                let MirInstruction::Copy { .. } = &finished.1 else {
                    return Err(freeze("forwarded-copy/finished-instruction"));
                };
                if !function.blocks.contains_key(&finished.0) {
                    return Err(freeze("forwarded-copy/finished-block"));
                }
                if !self.with_function_geometry_v1(function, |geometry| {
                    geometry.matches_exact_definition(finished.0, &finished.1, false)
                }) {
                    return Err(freeze("forwarded-copy/finished-unique"));
                }
            }
        }
        Ok(())
    }

    pub(super) fn lifecycle_bindings(
        &self,
        owner: FunctionOwnerIdV1,
        context: CallValidationContextV1<'_>,
    ) -> Result<Vec<(BasicBlockId, MirInstruction)>, String> {
        context.require_ledger(self)?;
        let mut result = self.main_arguments_original_bindings_v1(owner);
        context.with_local_call_group_tree_v2(owner, |groups| {
            for group in groups {
                result.extend_from_slice(group.bindings());
                if let Some(graph) = group.source_loop_rc().and_then(|packet| packet.completed_graph()) {
                    result.extend(graph.edges.iter().filter_map(|edge| edge.cleanup.as_ref())
                        .flat_map(|cleanup| &cleanup.bindings)
                        .filter(|(_, row)| matches!(row, MirInstruction::FaultFrameEnter { .. })).cloned());
                }
            }
            Ok(())
        })?;
        for row in self
            .local_commits
            .borrow()
            .values()
            .filter(|r| r.owner() == owner)
        {
            let bindings = match row {
                LocalCommitV1::TextResidence(_) | LocalCommitV1::DynamicCarrierResidence(_)
                | LocalCommitV1::ReboundCarrier { .. } => {
                    continue
                }
                LocalCommitV1::Shared(row) => row.bindings.as_slice(),
                LocalCommitV1::Counted(row) => row.bindings.as_slice(),
                LocalCommitV1::Map(map) => map.checked_bindings()?,
                LocalCommitV1::OwnedArray(row) => row.checked_bindings()?,
                LocalCommitV1::CallReceived(row) => row.checked_bindings()?,
                LocalCommitV1::Ordinary(_) | LocalCommitV1::Result(_) => {
                    match row.new_emission().expect("new row carries emission") {
                        NewEmissionProgress::Emitted { bindings, .. } => bindings.as_slice(),
                        NewEmissionProgress::RetainedUnavailable { .. } => continue,
                        _ => return Err(freeze("emission-residual")),
                    }
                }
            };
            result.extend_from_slice(bindings);
        }
        for ((row_owner, _), progress) in self.root_exits.borrow().iter() {
            if *row_owner != owner {
                continue;
            }
            if let RootHomeExitProgress::Emitted {
                bindings,
                entry,
                order,
                ..
            } = progress
            {
                result.extend_from_slice(bindings);
                entry.append_bindings(&mut result);
                if let Some(frame) = &order.original_frame {
                    if !result.contains(frame) {
                        result.push(frame.clone());
                    }
                }
                if let Some((_, original, _)) = &order.body_end_value {
                    result.push(original.clone());
                }
                result.extend(
                    order.return_value_bindings_v1(context)?,
                );
                if let Some(original) = order.text_return_hold_binding() {
                    result.push(original.clone());
                }
                if let Some(packet) = order.installed_map_return() {
                    result.push(packet.alias().clone());
                }
                if let Some(original) = order.null_return_binding() {
                    result.push(original.clone());
                }
                for dependency in entry.copy_dependencies(self)? {
                    if !result.contains(&dependency) {
                        result.push(dependency);
                    }
                }
            }
        }
        if let Some(groups) = self.map_read_bindings.borrow().get(&owner) {
            for (_, bindings) in groups {
                result.extend_from_slice(bindings);
            }
        }
        self.visit_array_field_read_originals_v1(owner, |_, _, binding| {
            if !result.contains(binding) {
                result.push(binding.clone());
            }
            Ok(())
        })?;
        result.extend(self.original_borrowed_field_write_guard_bindings_v1(owner)?);
        result.extend(self.original_borrowed_array_set_bindings_v1(owner)?);
        result.extend(self.borrowed_compare_bindings_v1(owner)?);
        self.append_borrowed_integer_checks(owner, &mut result);
        result.extend(self.borrowed_mul_bindings_v1(owner)?);
        result.extend(self.scalar_operation_bindings_v1(owner)?);
        result.extend(self.original_checked_field_bindings_v1(owner)?);
        self.external_call_bindings_v1(owner, &mut result)?;

        if let Some(scopes) = self.lexical_cleanup.borrow().get(&owner) {
            for binding in scopes.iter().flat_map(|scope| &scope.bindings) {
                if !result.contains(binding) {
                    result.push(binding.clone());
                }
            }
        }
        for relation in self.terminal_relations_for_owner(owner) {
            if !matches!(
                relation,
                TerminalRelationV1::IntegerLiteral(_) | TerminalRelationV1::BoolLiteral(_)
            ) {
                continue;
            }
            let site = relation.return_site();
            let literal = if self.terminal_scalar_uses_child_storage(owner, site) {
                self.terminal_scalar_literal_values
                    .borrow()
                    .get(&(owner, site.clone()))
                    .cloned()
            } else {
                self.terminal_scalar_literal_value
                    .borrow()
                    .get(site)
                    .cloned()
            };
            if let Some(literal) = literal {
                for binding in [literal.producer, literal.returned].into_iter().flatten() {
                    if !result.contains(&binding) {
                        result.push(binding);
                    }
                }
            }
        }
        let branches = self.branch_emissions.0.borrow();
        for ((_, branch_owner), row) in branches.iter() {
            if *branch_owner != owner {
                continue;
            }
            if let Some(merge) = &row.if_merge {
                // The merge census validates every draft predecessor. Only actual
                // carrier definitions seed the finished lifecycle projection.
                for point in merge.scalars.iter().filter(|point| point.relation().is_indexed_phi_v1()) {
                    result.push(point.relation().identity_phi_binding_v1()?.clone());
                }
            }
            for point in row.text.values().filter(|point| point.relation().is_indexed_phi_v1()) {
                result.push(point.relation().identity_phi_binding_v1()?.clone());
            }
            for point in row.dynamic.values() {
                result.push(point.relation().identity_phi_binding_v1()?.clone());
                result.extend(point.ownership_bindings_v1()?.into_iter().cloned());
            }
            for binding in row.dynamic.values().flat_map(|point| point.acquisition_bindings()) {
                if !result.contains(binding) {
                    result.push(binding.clone());
                }
            }
        }
        self.physical_validation_scope.with_shared_fault_bindings(owner, |shared| {
            result.extend_from_slice(shared);
        });
        let mut frames = Vec::new();
        result.retain(|row| {
            if !matches!(row.1, MirInstruction::FaultFrameEnter { .. }) {
                return true;
            }
            if frames.contains(row) {
                return false;
            }
            frames.push(row.clone());
            true
        });
        Ok(result)
    }
}
