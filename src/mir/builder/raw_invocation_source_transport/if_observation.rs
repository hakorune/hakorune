//! If observations share the existing condition, branch and merge writers.
use super::*;
use crate::mir::builder::if_form::{IfConditionMaterializationV1, IfFormPhysicalObserverV1};
use crate::mir::normal_callable_semantic_package::{BranchDynamicAcquisitionV1, OrdinaryNewClaimLedgerV1};
use crate::mir::resolved_semantics::{FunctionOwnerIdV1, OwnedExprSiteV1, SourceExprSiteV1,
    SourceNodeSiteV1, SourcePathV1, SourcePathSegmentV1};
use crate::mir::{BasicBlockId, MirFunction, MirInstruction};

struct WriteGuardObserverV1 {
    ledger: Rc<OrdinaryNewClaimLedgerV1>,
    owner: FunctionOwnerIdV1,
    guard: SourceNodeSiteV1,
}
impl IfFormPhysicalObserverV1 for WriteGuardObserverV1 {
    fn before_branches(&mut self, function: &MirFunction, pending: Rc<IfConditionMaterializationV1>) -> Result<(), String> {
        self.ledger.prepare_borrowed_field_write_guard_condition_v1(self.owner, &self.guard, pending, function)
    }
    fn emitted_branch(&mut self, _function: &MirFunction, pending: &Rc<IfConditionMaterializationV1>,
        branch: (BasicBlockId, MirInstruction),
    ) -> Result<(), String> {
        self.ledger.seal_borrowed_field_write_guard_branch_v1(self.owner, &self.guard, pending, branch)
    }
}
impl RawInvocationChildPortV1<'_, '_> {
    pub(super) fn observe_write_guard_binary_v1(&self, builder: &mut MirBuilder,
        children: (ValueId, ValueId), completed: &crate::mir::builder::ops::CompletedOrdinaryBinaryV1,
    ) -> Result<(), String> {
        let (Some(ledger), Some(owner)) = (&self.ordinary_new_claim_ledger, self.callable_owner_v1()) else { return Ok(()) };
        let Some(node) = self.current_source_site_v1() else { return Ok(()) };
        let site = OwnedExprSiteV1::new(owner, SourceExprSiteV1::from_node(node));
        if ledger.borrowed_field_write_guard_for_binary_v1(owner, &site)?.is_none() { return Ok(()) }
        let original = completed.comparison_original().ok_or("[freeze:contract][borrowed-write-guard/not-compare]")?;
        let MirInstruction::NullCompare { lhs, rhs, .. } = original.1 else {
            return Err("[freeze:contract][borrowed-write-guard/not-compare]".into());
        };
        let function = builder.function_state.current_function.as_ref().ok_or("[freeze:contract][borrowed-write-guard/no-function]")?;
        let index = &mut builder.function_state.local_ssa_correspondence;
        let operands = [index.loan(function, children.0, lhs).ok_or("[freeze:contract][borrowed-write-guard/left-relation]")?,
            index.loan(function, children.1, rhs).ok_or("[freeze:contract][borrowed-write-guard/right-relation]")?];
        for operand in &operands { index.require_member(operand)?; }
        ledger.record_borrowed_field_write_guard_compare_v1(owner, site, original.clone(), operands, function)
    }
    pub(super) fn write_guard_observer_v1(&self) -> Result<Option<Box<dyn IfFormPhysicalObserverV1>>, String> {
        let (Some(ledger), Some(owner)) = (&self.ordinary_new_claim_ledger, self.callable_owner_v1()) else { return Ok(None) };
        let Some(node) = self.current_source_site_v1() else { return Ok(None) };
        let condition = SourcePathV1::from_node(&node).child(SourcePathSegmentV1::IfCondition).expr();
        let site = OwnedExprSiteV1::new(owner, condition);
        let Some((guard, _, _)) = ledger.borrowed_field_write_guard_for_binary_v1(owner, &site)? else { return Ok(None) };
        Ok(Some(Box::new(WriteGuardObserverV1 { ledger: Rc::clone(ledger), owner, guard })))
    }
}

enum ReadBranchSourceV1 {
    Single(crate::mir::resolved_semantics::home_new_prefix::BranchCallResultSourceV1,
        crate::mir::normal_callable_semantic_package::BorrowedNullableLocalSourceLoanV1),
    Flow(Rc<crate::mir::resolved_semantics::home_new_prefix::BorrowedReadFlowV1>),
}
impl ReadBranchSourceV1 {
    fn binding(&self) -> crate::mir::resolved_semantics::BindingRefV1 {
        match self { Self::Single(source, _) => source.binding(), Self::Flow(source) => source.binding() }
    }
}
struct IfStateObserverV1 {
    state: Rc<std::cell::RefCell<crate::mir::builder::normal_callable_semantic_lowering_state::CallableSemanticLoweringState>>,
    claims: Option<Rc<OrdinaryNewClaimLedgerV1>>,
    site: Option<(SourceNodeSiteV1, FunctionOwnerIdV1)>,
    sources: Vec<Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalScalarSourceV1>>,
    scope_ends: Option<[SourceNodeSiteV1; 2]>,
    scope_ending: Vec<crate::mir::resolved_semantics::BindingRefV1>,
    scope_ending_names: Vec<String>,
    visibility: Option<Vec<(crate::mir::resolved_semantics::BindingRefV1, String)>>,
    text_sources: Vec<Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalTextSourceV1>>,
    dynamic_joins: Vec<DynamicBranchJoinV1>,
    loop_product: Option<Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>>,
    read_sources: Vec<ReadBranchSourceV1>,
    pending: Option<Rc<IfConditionMaterializationV1>>,
    branch: Option<(BasicBlockId, MirInstruction)>,
    slots: Vec<(crate::mir::resolved_semantics::BindingRefV1, String)>,
    baseline: Option<crate::mir::builder::normal_callable_semantic_lowering_state::MaterializedValuesV1>,
    arms: [Option<crate::mir::builder::normal_callable_semantic_lowering_state::MaterializedValuesV1>; 2],
}
struct DynamicBranchJoinV1 {
    source: Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalDynamicSourceV1>,
    flags: [Option<(BasicBlockId, MirInstruction)>; 2],
    acquisitions: [Option<BranchDynamicAcquisitionV1>; 2],
    prepared_phi: Option<(ValueId, [BasicBlockId; 2])>,
}
impl IfStateObserverV1 {
    fn acquire_dynamic_arm(&mut self, builder: &mut MirBuilder, index: usize) -> Result<(), String> {
        use crate::mir::builder::ordinary_new_admission::selected::{
            emit_dynamic_acquisition_v1, fault_frame_binding, FaultCleanupPlanV1,
        };
        use crate::mir::instruction::DynamicMaterializationOperandV1;
        use crate::mir::resolved_semantics::home_new_prefix::DynamicBranchInputV1;
        let mut earlier = Vec::new();
        for join in &mut self.dynamic_joins {
            let DynamicBranchInputV1::Acquire { value, .. } = &join.source.incoming()[index].2 else {
                continue;
            };
            let binding = join.source.binding();
            let name = &self.slots.iter().find(|(slot, _)| *slot == binding)
                .ok_or("Dynamic If source slot missing")?.1;
            let claims = self.claims.as_ref().ok_or("Dynamic If source claims missing")?;
            let mut state = self.state.borrow_mut();
            let input = state.observe_binding_value_v2(binding).map_err(|issue| issue.to_string())?;
            let original = input.loan_current_value_v1(binding)?;
            let operand = DynamicMaterializationOperandV1::for_constant(original, value)
                .ok_or("Dynamic If materialization operand missing")?;
            let loop_reads = self.loop_product.as_ref().map(|product| {
                let producers = product.branch_acquisition_fault_producers_v2(&join.source, index)?;
                state.observe_loop_carrier_reads_v2(producers).map(|reads| (Rc::clone(product), reads))
            }).transpose()?;
            let function = builder.function_state.current_function.as_ref().ok_or("Dynamic If function missing")?;
            let context = crate::mir::normal_callable_semantic_package::CallValidationContextV1::Lowering(claims);
            let pending = FaultCleanupPlanV1::unwind(claims.branch_acquisition_pending(
                &join.source, index, &earlier, loop_reads.as_ref(), context, function, None,
            )?);
            let frame = state.borrow_fault_frame(builder)?;
            let mut bindings = vec![fault_frame_binding(builder, &state, frame)?];
            let (value, pair) = emit_dynamic_acquisition_v1(builder, operand, frame, &pending, &mut bindings)?;
            state.project_if_normal_value_v1(binding, input.binding_value().1, value)?;
            builder.function_state.variable_ctx.variable_map.insert(name.clone(), value);
            join.acquisitions[index] = Some(BranchDynamicAcquisitionV1 {
                input, pair, bindings, earlier: earlier.clone(), loop_reads,
            });
            earlier.push(value);
        }
        Ok(())
    }
}

impl IfFormPhysicalObserverV1 for IfStateObserverV1 {
    fn source_slots_v1(&self) -> &[(crate::mir::resolved_semantics::BindingRefV1, String)] {
        &self.slots
    }
    fn prepare_source_slots(&mut self, builder: &mut MirBuilder) -> Result<(), String> {
        let state = self.state.borrow();
        let physical = &builder.function_state.variable_ctx.variable_map;
        self.slots = state.visible_branch_slots_v1(physical, self.visibility.as_deref())?;
        self.scope_ending_names.clear();
        for binding in &self.scope_ending {
            let index = self.slots.iter().position(|(slot, _)| slot == binding)
                .ok_or("If ending source has no original value slot")?;
            self.scope_ending_names.push(self.slots.remove(index).1);
        }
        self.read_sources.retain(|source| match source {
            ReadBranchSourceV1::Single(_, _) => self.slots.iter().any(|(slot, _)| *slot == source.binding()),
            ReadBranchSourceV1::Flow(_) => true,
        });
        for binding in self.sources.iter().map(|source| source.binding())
            .chain(self.text_sources.iter().map(|source| source.binding()))
            .chain(self.dynamic_joins.iter().map(|join| join.source.binding()))
            .chain(self.read_sources.iter().map(ReadBranchSourceV1::binding))
        {
            if !self.slots.iter().any(|(slot, _)| *slot == binding) {
                return Err("If source has no visible value slot".into());
            }
        }
        Ok(())
    }
    fn scope_ending_names_v1(&self) -> &[String] {
        &self.scope_ending_names
    }
    fn before_branches(&mut self, _: &MirFunction, pending: Rc<IfConditionMaterializationV1>) -> Result<(), String> {
        if self.pending.replace(pending).is_some() { return Err("If condition observed twice".into()); }
        self.baseline = Some(self.state.borrow().source_values_snapshot());
        Ok(())
    }
    fn emitted_branch(&mut self, _: &MirFunction, pending: &Rc<IfConditionMaterializationV1>,
        branch: (BasicBlockId, MirInstruction),
    ) -> Result<(), String> {
        if self.pending.as_ref().is_none_or(|original| !Rc::ptr_eq(original, pending))
            || self.branch.replace(branch).is_some() { return Err("If branch observation mismatch".into()); }
        Ok(())
    }
    fn enter_branch(&mut self, _: crate::mir::builder::if_form::IfBranchKindV1) -> Result<(), String> {
        let baseline = self.baseline.as_ref().ok_or("If source value baseline missing")?.clone();
        self.state.borrow_mut().restore_source_values(baseline);
        Ok(())
    }
    fn finished_branch(&mut self, builder: &mut MirBuilder, branch: crate::mir::builder::if_form::IfBranchKindV1) -> Result<(), String> {
        let index = match branch {
            crate::mir::builder::if_form::IfBranchKindV1::Then => 0,
            crate::mir::builder::if_form::IfBranchKindV1::Else => 1,
        };
        if !builder.is_current_block_terminated() {
            if let (Some(claims), Some(sites)) = (&self.claims, &self.scope_ends) {
                super::transport_port::emit_lexical_cleanup_v1(builder, claims, &self.state, &sites[index])?;
            }
            self.acquire_dynamic_arm(builder, index)?;
            for join in &mut self.dynamic_joins {
                let input = &join.source.incoming()[index].2;
                let flag = match input.transferred_branch_v2() {
                    Some(branch) => self.claims.as_ref().ok_or("Dynamic If source claims missing")?
                        .branch_dynamic_observation_v1(branch)?.ownership_binding_v2()?.clone(),
                    None => crate::mir::builder::emission::constant::emit_bool_recorded(builder, input.owns())?
                        .original().clone(),
                };
                join.flags[index] = Some(flag);
            }
        }
        if self.arms[index].is_some() { return Err("If source value arm observed twice".into()); }
        use crate::mir::function::integer_comparison_record::ComparisonBinding;

        for (binding, comparison) in self.sources.iter()
            .filter_map(|source| source.checked_integer_incoming_v1(index))
        {
            let name = &self.slots.iter().find(|(slot, _)| *slot == binding)
                .ok_or("If checked integer slot missing")?.1;
            let function = builder.function_state.current_function.as_ref().ok_or("If checked integer function missing")?;
            let compared = ComparisonBinding::for_source(function, comparison)
                .ok_or("If checked integer comparison missing")?;
            let mut state = self.state.borrow_mut();
            // The source plan already selected this unchanged incoming generation.
            let original = state.observe_snapshot_binding_v1(
                self.baseline.as_ref().ok_or("If source value baseline missing")?, binding,
            ).map_err(|error| error.to_string())?.binding_value().1;
            state.project_if_normal_value_v1(binding, original, compared.extracted)?;
            builder.function_state.variable_ctx.variable_map.insert(name.clone(), compared.extracted);
        }
        self.arms[index] = Some(self.state.borrow_mut().take_source_values());
        Ok(())
    }
    fn prepare_merge(
        &mut self, builder: &mut MirBuilder, exits: [Option<BasicBlockId>; 2],
    ) -> Result<(), String> {
        for join in &mut self.dynamic_joins {
            let (then_exit, else_exit) = exits[0].zip(exits[1])
                .ok_or("Dynamic If requires both original Normal edges")?;
            let predecessors = [then_exit, else_exit];
            let merge = builder.function_state.current_block.ok_or("Dynamic If merge missing")?;
            let value = builder.alloc_typed(crate::mir::MirType::Bool);
            let shared = builder.function_control_for_owner_v1(join.source.binding().owner())?;
            let mut control = shared.borrow_mut();
            control.reserve_planned_phi(builder, merge, value)?;
            for (input, predecessor) in join.flags.iter().zip(predecessors) {
                let input = input.as_ref().ok_or("Dynamic If ownership input missing")?;
                let flag = input.1.dst_value().ok_or("Dynamic If ownership input missing")?;
                control.define_planned_phi_edge(merge, value, predecessor, flag)?;
            }
            join.prepared_phi = Some((value, predecessors));
        }
        Ok(())
    }
    fn completed_merge(
        &mut self,
        builder: &mut MirBuilder,
        exits: [Option<BasicBlockId>; 2],
        joined: &crate::mir::builder::ssa::binding::branch::BranchBindingProjectionV1,
    ) -> Result<(), String> {
        if let (Some(claims), Some(site), Some(condition)) = (&self.claims, self.site.take(), &self.pending) {
            let continuation = exits.iter().any(Option::is_some).then(|| condition.merge());
            claims.branch_emissions.record_split(site, (condition.block(), condition.arms(), continuation, None))?;
        }
        let source_values = &joined.source_values;
        let baseline = self.baseline.take().ok_or("If source value baseline missing")?;
        let [then_values, else_values] = &mut self.arms;
        let arms = [then_values.take().ok_or("If Then source values missing")?,
            else_values.take().ok_or("If Else source values missing")?];
        let observe_arms = |binding| {
            let state = self.state.borrow();
            Ok::<_, String>([
                state.observe_snapshot_binding_v1(&arms[0], binding).map_err(|error| error.to_string())?,
                state.observe_snapshot_binding_v1(&arms[1], binding).map_err(|error| error.to_string())?,
            ])
        };
        let function = builder.function_state.current_function.as_ref();
        let index = &mut builder.function_state.local_ssa_correspondence;
        let mut observe_phi = |binding, kind: &str| {
            let inputs = observe_arms(binding)?;
            let value = *source_values.get(&binding).ok_or_else(|| format!("If {kind} merged value missing"))?;
            let function = function.ok_or_else(|| format!("If {kind} function missing"))?;
            let relation = index.loan(function, value, value).ok_or_else(|| format!("If {kind} Phi relation missing"))?;
            index.require_member(&relation)?;
            let pending = self.pending.clone().ok_or_else(|| format!("If {kind} condition missing"))?;
            let branch = self.branch.clone().ok_or_else(|| format!("If {kind} branch missing"))?;
            Ok::<_, String>((inputs, relation, pending, branch, function))
        };
        let mut observed = Vec::new();
        for source in &self.sources {
            if !self.slots.iter().any(|(binding, _)| *binding == source.binding()) {
                return Err("If scalar source has no original value slot".into());
            }
            let claims = self.claims.as_ref().ok_or("If scalar source claims missing")?;
            let (inputs, relation, pending, branch, function) = observe_phi(source.binding(), "scalar")?;
            observed.push(crate::mir::normal_callable_semantic_package::ExpressionReferenceReadV1::prepare_branch_scalar_phi_v1(
                Rc::clone(source), pending, branch, exits, inputs, relation,
                crate::mir::normal_callable_semantic_package::CallValidationContextV1::Lowering(claims), function)?);
        }
        let mut observed_text = Vec::new();
        for source in &self.text_sources {
            if !self.slots.iter().any(|(binding, _)| *binding == source.binding()) {
                return Err("If text source has no original value slot".into());
            }
            let claims = self.claims.as_ref().ok_or("If text source claims missing")?;
            claims.require_branch_text_source_v1(source)?;
            let (inputs, relation, pending, branch, function) = observe_phi(source.binding(), "text")?;
            let observation = crate::mir::normal_callable_semantic_package::ExpressionReferenceReadV1::prepare_branch_text_phi_v1(
                Rc::clone(source), pending, branch, exits, inputs, relation,
                crate::mir::normal_callable_semantic_package::CallValidationContextV1::Lowering(claims), function)?;
            claims.record_lexical_text_phi_v1(&observation)?;
            observed_text.push(observation);
        }
        let mut observed_reads = Vec::new();
        for source in &self.read_sources {
            let claims = self.claims.as_ref().ok_or("If readonly source claims missing")?;
            let (inputs, relation, pending, branch, function) = observe_phi(source.binding(), "readonly")?;
            let context = crate::mir::normal_callable_semantic_package::CallValidationContextV1::Lowering(claims);
            let point = match source {
                ReadBranchSourceV1::Single(source, loan) => crate::mir::normal_callable_semantic_package::BranchReadPhiObservationV1::prepare_v1(
                    source.clone(), loan.clone(), pending, branch, exits, inputs, relation, context, function)?,
                ReadBranchSourceV1::Flow(source) => crate::mir::normal_callable_semantic_package::BranchReadPhiObservationV1::prepare_flow_v1(
                    Rc::clone(source), pending, branch, exits, inputs, relation, context, function)?,
            };
            observed_reads.push(point);
        }
        let mut observed_dynamic = Vec::new();
        for join in &mut self.dynamic_joins {
            let binding = join.source.binding();
            let claims = self.claims.as_ref().ok_or("Dynamic If source claims missing")?;
            let (flag, predecessors) = join.prepared_phi.ok_or("Dynamic If ownership Phi missing")?;
            if predecessors.map(Some) != exits {
                return Err("Dynamic If requires both original Normal edges".into());
            }
            let inputs = observe_arms(binding)?;
            let value = *source_values.get(&binding).ok_or("Dynamic If value missing")?;
            let (then_flag, else_flag) = join.flags[0].as_ref().zip(join.flags[1].as_ref())
                .ok_or("Dynamic If ownership input missing")?;
            let function = function.ok_or("Dynamic If function missing")?;
            let relation = index.loan(function, value, value).ok_or("Dynamic If value relation missing")?;
            let ownership = index.loan(function, flag, flag).ok_or("Dynamic If ownership relation missing")?;
            index.require_member(&relation)?;
            index.require_member(&ownership)?;
            let observation = crate::mir::normal_callable_semantic_package::ExpressionReferenceReadV1::prepare_branch_dynamic_phi_v1(
                Rc::clone(&join.source), Rc::clone(self.pending.as_ref().ok_or("Dynamic If condition missing")?),
                self.branch.clone().ok_or("Dynamic If branch missing")?, predecessors, inputs,
                relation, ownership, [then_flag.clone(), else_flag.clone()],
                std::mem::take(&mut join.acquisitions),
                crate::mir::normal_callable_semantic_package::CallValidationContextV1::Lowering(claims), function,
            )?;
            claims.record_branch_dynamic_phi_v1(&observation)?;
            observed_dynamic.push(observation);
        }
        let mut state = self.state.borrow_mut();
        state.restore_branch_normal_values_v1(baseline, arms, joined)?;
        for point in observed { state.attach_branch_scalar_phi_v1(point)?; }
        state.end_if_scope_bindings_v1(&self.scope_ending);
        for point in observed_text { state.attach_branch_text_phi_v1(point)?; }
        for point in observed_reads { state.attach_branch_read_phi_v1(point)?; }
        for point in observed_dynamic { state.attach_branch_dynamic_phi_v1(point)?; }
        Ok(())
    }
}
impl RawInvocationChildPortV1<'_, '_> {
    pub(super) fn lexical_branch_declarations_v1(
        &self,
    ) -> Result<Option<Vec<(crate::mir::resolved_semantics::BindingRefV1, String)>>, String> {
        self.source_input.zip(self.current_source_site_v1()).map(|(input, node)| {
            let function = input.core();
            let mut scope = function.exact_scope_containing(&node);
            let mut bindings = Vec::new();
            while let Some(id) = scope {
                let record = function.scope(id).ok_or("If lexical scope missing")?;
                for &binding in record.declarations().iter().rev() {
                    let original = function.binding(binding).ok_or("If source declaration missing")?;
                    bindings.push((binding, original.diagnostic_name().to_owned()));
                }
                scope = record.parent();
            }
            Ok::<_, String>(bindings)
        }).transpose()
    }

    pub(in crate::mir::builder) fn if_state_observer_v1(
        &self, _builder: &MirBuilder,
        loop_product: Option<Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>>,
    ) -> Result<Option<Box<dyn IfFormPhysicalObserverV1>>, String> {
        let Some(state) = self.source_ledger.callable() else { return Ok(None) };
        let visibility = self.lexical_branch_declarations_v1()?;
        let mut sources: Vec<Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalScalarSourceV1>> = Vec::new();
        let mut text_sources: Vec<Rc<crate::mir::resolved_semantics::home_new_prefix::BranchNormalTextSourceV1>> = Vec::new();
        let mut dynamic_joins = Vec::new();
        if let (Some(claims), Some(owner), Some(node)) = (&self.ordinary_new_claim_ledger, self.callable_owner_v1(), self.current_source_site_v1()) {
            for source in claims.branch_scalar_sources_v1(owner, &crate::mir::resolved_semantics::SourceStmtSiteV1::from_node(node.clone()))? {
                claims.require_branch_scalar_source_v1(&source)?;
                if !sources.iter().any(|old| old.as_ref() == source.as_ref()) { sources.push(source); }
            }
            let site = crate::mir::resolved_semantics::SourceStmtSiteV1::from_node(node);
            for source in claims.branch_text_sources_v1(owner, &site) {
                claims.require_branch_text_source_v1(&source)?;
                if !text_sources.iter().any(|old| old.as_ref() == source.as_ref()) { text_sources.push(source); }
            }
            dynamic_joins.extend(claims.branch_dynamic_sources_v1(owner, &site).into_iter().map(|source|
                DynamicBranchJoinV1 { source, flags: [None, None], acquisitions: [None, None], prepared_phi: None }));
        }
        let mut read_sources = Vec::new();
        if let (Some(input), Some(claims), Some(node)) = (self.source_input, &self.ordinary_new_claim_ledger, self.current_source_site_v1()) {
            let statement = crate::mir::resolved_semantics::SourceStmtSiteV1::from_node(node);
            for (binding, _) in visibility.iter().flatten() {
                let Some(source) = crate::mir::resolved_semantics::home_new_prefix::BranchCallResultSourceV1::issue_v1(input, &statement, *binding) else { continue; };
                let Some(original) = claims.borrowed_nullable_call_source_v1(source.producer()) else { continue; };
                let Some(loan) = original.borrowed_nullable().filter(|loan| loan.is_declared_read_v1()) else { continue; };
                read_sources.push(ReadBranchSourceV1::Single(source, loan.clone()));
            }
        }
        if let (Some(owner), Some(claims), Some(node)) = (self.callable_owner_v1(), &self.ordinary_new_claim_ledger, self.current_source_site_v1()) {
            let statement = crate::mir::resolved_semantics::SourceStmtSiteV1::from_node(node);
            read_sources.extend(claims.branch_read_flow_sources_v1(owner, &statement)?.into_iter().map(ReadBranchSourceV1::Flow));
        }
        let (scope_ends, scope_ending) = match (
            self.source_input, &self.ordinary_new_claim_ledger, self.current_source_site_v1(),
        ) {
            (Some(input), Some(claims), Some(node)) => {
                let statement = crate::mir::resolved_semantics::SourceStmtSiteV1::from_node(node);
                let root = SourcePathV1::from_node(statement.node());
                let sites = [SourcePathSegmentV1::IfThenBody, SourcePathSegmentV1::IfElseBody]
                    .map(|arm| root.child(arm).node());
                // An implicit arm may close a surrounding binding. Explicit
                // arms close their own declarations before reaching the join.
                let scope_ending = input.core().if_region_bundle(&statement).ok()
                    .filter(|bundle| bundle.else_pair().is_none())
                    .map_or_else(Vec::new, |_| claims.lexical_scope_ending_bindings_v1(input.owner(), &sites[1]));
                (Some(sites), scope_ending)
            }
            _ => (None, Vec::new()),
        };
        Ok(Some(Box::new(IfStateObserverV1 {
            state: Rc::clone(state), slots: Vec::new(), sources, text_sources, dynamic_joins, loop_product, read_sources, scope_ends,
            scope_ending, scope_ending_names: Vec::new(), visibility,
            site: self.current_source_site_v1().zip(self.callable_owner_v1()),
            claims: self.ordinary_new_claim_ledger.clone(), pending: None, branch: None, baseline: None, arms: [None, None] })))
    }
}
