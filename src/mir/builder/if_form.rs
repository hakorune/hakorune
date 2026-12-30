use std::collections::BTreeMap;
use super::{BasicBlockId, MirBuilder, ValueId};
use crate::ast::{ASTNode, LiteralValue};
use crate::mir::loop_api::LoopBuilderApi; // for current_block()

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::mir::builder) enum IfBranchKindV1 {
    Then,
    Else,
}

/// Exact physical condition materialization from this IfForm invocation.
/// Source ownership and the later affine seal remain with its consumer.
#[derive(Debug)]
pub(in crate::mir) struct IfConditionMaterializationV1 {
    materialization: std::rc::Rc<super::condition_materialization::ConditionMaterializationV1>,
    arms: (crate::mir::BasicBlockId, crate::mir::BasicBlockId),
    merge: crate::mir::BasicBlockId,
}
impl IfConditionMaterializationV1 {
    /// Reuse a condition already emitted by its sole writer. This attaches
    /// topology only; it neither evaluates the condition nor emits a branch.
    pub(in crate::mir::builder) fn from_materialization_v1(
        materialization: std::rc::Rc<super::condition_materialization::ConditionMaterializationV1>,
        arms: (crate::mir::BasicBlockId, crate::mir::BasicBlockId),
        merge: crate::mir::BasicBlockId,
    ) -> Result<std::rc::Rc<Self>, String> {
        if arms.0 == arms.1 || arms.0 == merge || arms.1 == merge
            || [arms.0, arms.1, merge].contains(&materialization.block()) {
            return Err("If condition topology mismatch".into());
        }
        Ok(std::rc::Rc::new(Self { materialization, arms, merge }))
    }
    pub(in crate::mir) fn materialization(&self) -> &std::rc::Rc<super::condition_materialization::ConditionMaterializationV1> { &self.materialization }
    pub(in crate::mir) fn values(&self) -> (ValueId, ValueId) { self.materialization.values() }
    pub(in crate::mir) fn block(&self) -> crate::mir::BasicBlockId { self.materialization.block() }
    pub(in crate::mir) fn arms(&self) -> (crate::mir::BasicBlockId, crate::mir::BasicBlockId) { self.arms }
    pub(in crate::mir) fn merge(&self) -> crate::mir::BasicBlockId { self.merge }
    pub(in crate::mir) fn bindings(&self) -> &[(crate::mir::BasicBlockId, crate::mir::MirInstruction)] { self.materialization.bindings() }
    pub(in crate::mir) fn relation(&self) -> &std::rc::Rc<super::ssa::local::LocalSsaPhysicalRelationV1> { self.materialization.relation() }
}

pub(in crate::mir::builder) trait IfFormPhysicalObserverV1 {
    fn source_slots_v1(&self) -> &[(crate::mir::resolved_semantics::BindingRefV1, String)] {
        &[]
    }
    fn scope_ending_names_v1(&self) -> &[String] {
        &[]
    }
    fn prepare_source_slots(&mut self, _builder: &mut MirBuilder) -> Result<(), String> {
        Ok(())
    }
    fn enter_branch(&mut self, _branch: IfBranchKindV1) -> Result<(), String> {
        Ok(())
    }
    fn finished_branch(
        &mut self,
        _builder: &mut MirBuilder,
        _branch: IfBranchKindV1,
    ) -> Result<(), String> {
        Ok(())
    }
    fn prepare_merge(
        &mut self,
        _builder: &mut MirBuilder,
        _normal_exits: [Option<crate::mir::BasicBlockId>; 2],
    ) -> Result<(), String> { Ok(()) }
    fn completed_merge(
        &mut self,
        _builder: &mut MirBuilder,
        _normal_exits: [Option<crate::mir::BasicBlockId>; 2],
        _joined: &super::ssa::binding::branch::BranchBindingProjectionV1,
    ) -> Result<(), String> { Ok(()) }
    fn before_branches(&mut self, function: &crate::mir::MirFunction,
        pending: std::rc::Rc<IfConditionMaterializationV1>) -> Result<(), String>;
    fn emitted_branch(&mut self, function: &crate::mir::MirFunction,
        pending: &std::rc::Rc<IfConditionMaterializationV1>,
        branch: (crate::mir::BasicBlockId, crate::mir::MirInstruction)) -> Result<(), String>;
}

impl MirBuilder {
    pub(in crate::mir::builder) fn lower_if_form_with_physical_observer_v1<LowerBranch>(
        &mut self, condition_val: ValueId, condition_debug: Option<ASTNode>,
        has_explicit_else: bool, lower_branch: LowerBranch,
        observer: Option<&mut dyn IfFormPhysicalObserverV1>,
    ) -> Result<Option<ValueId>, String>
    where LowerBranch: FnMut(&mut MirBuilder, IfBranchKindV1) -> Result<Option<ValueId>, String>,
    {
        self.lower_if_form_v1(
            condition_val, condition_debug, has_explicit_else, lower_branch,
            |builder| crate::mir::builder::emission::constant::emit_void(builder).map(Some),
            Self::merge_if_result_v1, observer,
        ).map(Option::flatten)
    }

    pub(in crate::mir::builder) fn lower_if_form_for_effects_v1(
        &mut self,
        condition_val: ValueId,
        condition_debug: Option<ASTNode>,
        has_explicit_else: bool,
        lower_branch: impl FnMut(&mut MirBuilder, IfBranchKindV1) -> Result<(), String>,
        observer: Option<&mut dyn IfFormPhysicalObserverV1>,
    ) -> Result<Option<()>, String> {
        self.lower_if_form_v1(
            condition_val, condition_debug, has_explicit_else, lower_branch,
            |_| Ok(()), |_, _| Ok(()), observer,
        )
    }

    fn lower_if_form_v1<T>(
        &mut self,
        condition_val: ValueId,
        condition_debug: Option<ASTNode>,
        has_explicit_else: bool,
        mut lower_branch: impl FnMut(&mut MirBuilder, IfBranchKindV1) -> Result<T, String>,
        implicit_else: fn(&mut MirBuilder) -> Result<T, String>,
        merge_result: fn(&mut MirBuilder, [(Option<BasicBlockId>, T); 2]) -> Result<T, String>,
        mut observer: Option<&mut dyn IfFormPhysicalObserverV1>,
    ) -> Result<Option<T>, String> {
        // Unarmed callers keep the exact existing path and acquire no packet.
        let cursor = if observer.is_some() {
            Some(super::condition_materialization::ConditionMaterializationCaptureV1::begin(self, condition_val)?)
        } else { None };
        // Reserve a deterministic join id for debug region labeling
        let join_id = self.debug_next_join_id();
        // Pre-pin heuristic was deprecated; keep operands as-is for predictability.

        let cond_ast_for_debug = condition_debug;
        let condition_val = crate::mir::builder::ssa::local::try_cond(self, condition_val)?;

        // Create blocks
        let then_block = self.next_block_id();
        let else_block = self.next_block_id();
        let merge_block = self.next_block_id();

        // Branch
        let pre_branch_bb = self.current_block()?;
        if crate::config::env::stageb_dev_verify_enabled()
            && hakorune_runtime::config::env::joinir_dev::strict_enabled()
            && crate::config::env::joinir_dev::planner_required_enabled()
        {
            if let Some(func) = self.function_state.current_function.as_ref() {
                let def_blocks = crate::mir::function::cfg::compute_def_blocks(func);
                if let Some(def_block) = def_blocks.get(&condition_val) {
                    if *def_block != pre_branch_bb {
                        let rhs_const = match &cond_ast_for_debug {
                            Some(ASTNode::BinaryOp { right, .. }) => match right.as_ref() {
                                ASTNode::Literal {
                                    value: LiteralValue::String(s),
                                    ..
                                } => Some(s.as_str()),
                                _ => None,
                            },
                            _ => None,
                        };
                        let mut msg = format!(
                            "[freeze:contract][if_form:cond_def_block_mismatch] fn={} pre_branch={:?} def_block={:?} cond={:?}",
                            func.signature.name,
                            pre_branch_bb,
                            def_block,
                            condition_val
                        );
                        if let Some(rhs_const) = rhs_const {
                            msg.push_str(&format!(" rhs_const=\"{}\"", rhs_const));
                        }
                        return Err(msg);
                    }
                }
            }
        }
        let mut condition_val = condition_val;
        crate::mir::builder::ssa::local::finalize_branch_cond(self, &mut condition_val)?;

        let pending = if let Some(cursor) = cursor {
            let materialization = cursor.finish(self, pre_branch_bb, condition_val)?;
            let pending = IfConditionMaterializationV1::from_materialization_v1(
                materialization, (then_block, else_block), merge_block)?;
            let function = self.function_state.current_function.as_ref()
                .ok_or_else(|| "[freeze:contract][if-form/function-missing]".to_owned())?;
            observer.as_deref_mut().expect("armed condition observer").before_branches(function, std::rc::Rc::clone(&pending))?;
            Some(pending)
        } else { None };

        if let Some(observer) = observer.as_deref_mut() {
            observer.prepare_source_slots(self)?;
        }

        // Snapshot variables before entering branches
        let mut pre_if_var_map = self.function_state.variable_ctx.variable_map.clone();

        let trace_if = crate::config::env::builder_if_trace();

        // Condition, Branch, both arms, join: the parent Branch and its two
        // edges exist before either arm is lowered, so a read inside an arm
        // already reaches its use block. The join stays a reserved ID.
        let empty = crate::mir::EdgeArgs {
            layout: crate::mir::edge_args::JumpArgsLayout::CarriersOnly,
            values: Vec::new(),
        };
        crate::mir::builder::emission::branch::emit_conditional(
            self, pre_branch_bb, condition_val, (then_block, else_block),
            (Some(empty.clone()), Some(empty.clone())),
        )?;
        if let Some(function) = self.function_state.current_function.as_ref() {
            crate::mir::builder::control_flow::joinir::trace::trace().debug("lowerer/term_set", &format!(
                "func={} bb={pre_branch_bb:?} term=Branch then={then_block:?} else={else_block:?}",
                function.signature.name,
            ));
        }

        // then
        self.start_new_block(then_block)?;
        // Debug region: join then-branch
        self.debug_push_region(format!("join#{}", join_id) + "/then");
        // Scope enter for then-branch
        self.hint_scope_enter(0);
        // Materialize all variables at block entry via single-pred Phi (correctness-first)
        crate::mir::builder::emission::phi::materialize_vars_single_pred_at_entry(
            self,
            pre_branch_bb,
            &pre_if_var_map,
            "if_form/then",
        )?;
        if trace_if {
            for (name, &pre_v) in pre_if_var_map.iter() {
                if let Some(&phi_val) = self.function_state.variable_ctx.variable_map.get(name) {
                    let ring0 = hakorune_runtime::runtime::get_global_ring0();
                    ring0.log.debug(&format!(
                        "[if-trace] then-entry phi var={} pre={:?} -> dst={:?}",
                        name, pre_v, phi_val
                    ));
                }
            }
        }
        if let Some(observer) = observer.as_deref_mut() { observer.enter_branch(IfBranchKindV1::Then)?; }
        let then_value_raw = lower_branch(self, IfBranchKindV1::Then)?;
        if let Some(observer) = observer.as_deref_mut() {
            observer.finished_branch(self, IfBranchKindV1::Then)?;
        }
        let then_exit = self.reachable_branch_exit(then_block)?;
        let mut then_var_map_end = self.function_state.variable_ctx.variable_map.clone();
        if then_exit.is_some() {
            // Scope leave for then-branch
            self.hint_scope_leave(0);
        }
        // Pop then-branch debug region
        self.debug_pop_region();

        // else
        self.start_new_block(else_block)?;
        // Debug region: join else-branch
        self.debug_push_region(format!("join#{}", join_id) + "/else");
        // Scope enter for else-branch
        self.hint_scope_enter(0);
        if let Some(observer) = observer.as_deref_mut() { observer.enter_branch(IfBranchKindV1::Else)?; }
        crate::mir::builder::emission::phi::materialize_vars_single_pred_at_entry(
            self, pre_branch_bb, &pre_if_var_map, "if_form/else",
        )?;
        if trace_if {
            for (name, &pre_v) in pre_if_var_map.iter() {
                if let Some(&phi_val) = self.function_state.variable_ctx.variable_map.get(name) {
                    let ring0 = hakorune_runtime::runtime::get_global_ring0();
                    ring0.log.debug(&format!(
                        "[if-trace] else-entry phi var={} pre={:?} -> dst={:?}",
                        name, pre_v, phi_val
                    ));
                }
            }
        }
        let else_value_raw = if has_explicit_else {
            lower_branch(self, IfBranchKindV1::Else)?
        } else {
            implicit_else(self)?
        };
        if let Some(observer) = observer.as_deref_mut() {
            observer.finished_branch(self, IfBranchKindV1::Else)?;
        }
        let mut else_var_map_end = self.function_state.variable_ctx.variable_map.clone();
        let else_exit = self.reachable_branch_exit(else_block)?;
        if else_exit.is_some() {
            // Scope leave for else-branch
            self.hint_scope_leave(0);
        }
        // Pop else-branch debug region
        self.debug_pop_region();

        let normal_exits = [then_exit, else_exit];
        {
            let function = self.function_state.current_function.as_mut()
                .ok_or("[freeze:contract][if-form/function-missing]")?;
            let control = self.function_state.canonical_control.borrow();
            let cfg = &control.cfg;
            let mut jump_sources = normal_exits;
            jump_sources.sort_unstable();
            // The join is still a reserved ID. The CFG records its predecessors
            // until start_new_block creates it after the branch observer.
            cfg.check_prepared_sources(function, jump_sources.into_iter().flatten())
                .map_err(|error| error.to_string())?;
            let trace = crate::mir::builder::control_flow::joinir::trace::trace();
            let function_name = function.signature.name.clone();
            for source in jump_sources.into_iter().flatten() {
                cfg.commit_prepared_jump(function, source, merge_block, Some(empty.clone()));
                trace.debug("lowerer/term_set", &format!(
                    "func={function_name} bb={source:?} term=Jump target={merge_block:?}",
                ));
            }
        }

        if let Some(pending) = &pending {
            let function = self.function_state.current_function.as_ref()
                .ok_or_else(|| "[freeze:contract][if-form/function-missing]".to_owned())?;
            let actual = function.blocks.get(&pre_branch_bb).and_then(|block| block.terminator.as_ref())
                .ok_or_else(|| "[freeze:contract][if-form/outer-branch-missing]".to_owned())?;
            if !matches!(actual, crate::mir::MirInstruction::Branch {
                condition, then_bb, else_bb,
                then_edge_args: Some(then_args), else_edge_args: Some(else_args),
            } if *condition == condition_val && (*then_bb, *else_bb) == (then_block, else_block)
                && then_args.is_empty_carriers() && else_args.is_empty_carriers()) {
                return Err("[freeze:contract][if-form/outer-branch-drift]".into());
            }
            observer.as_deref_mut().expect("same armed condition observer")
                .emitted_branch(function, pending, (pre_branch_bb, actual.clone()))?;
        }

        if normal_exits == [None, None] {
            self.function_state.current_block = None;
            self.function_state.variable_ctx.variable_map = pre_if_var_map;
            if let Some(observer) = observer {
                let joined = super::ssa::binding::branch::BranchBindingProjectionV1 {
                    exits: normal_exits.to_vec(),
                    slots: observer.source_slots_v1().to_vec(),
                    ..Default::default()
                };
                observer.completed_merge(self, normal_exits, &joined)?;
            }
            return Ok(None);
        }

        // merge: primary result via helper, then delta-based variable merges
        // Ensure PHIs are first in the block by suppressing entry pin copies here
        self.suppress_next_entry_pin_copy();
        self.start_new_block(merge_block)?;
        // Debug region: join merge
        self.debug_push_region(format!("join#{}", join_id) + "/join");
        self.push_if_merge(merge_block);

        let result = merge_result(self, [
            (normal_exits[0], then_value_raw),
            (normal_exits[1], else_value_raw),
        ])?;

        if let Some(observer) = observer.as_deref() {
            for name in observer.scope_ending_names_v1() {
                pre_if_var_map.remove(name);
                then_var_map_end.remove(name);
                else_var_map_end.remove(name);
            }
        }
        let reaching_names = match (then_exit, else_exit) {
            (Some(_), None) => &then_var_map_end,
            (None, Some(_)) => &else_var_map_end,
            _ => &pre_if_var_map,
        };
        self.function_state.variable_ctx.variable_map.clone_from(reaching_names);
        for name in then_var_map_end.keys() {
            if else_var_map_end.contains_key(name.as_str()) {
                self.hint_join_result(name.as_str());
            }
        }
        // Derived SSA inputs must join before the shared block is sealed.
        if let Some(observer) = observer.as_deref_mut() {
            observer.prepare_merge(self, normal_exits)?;
        }
        let slots = observer.as_deref().map_or(&[][..], |observer| observer.source_slots_v1());
        let joined = self.join_branch_bindings_v1(pre_branch_bb, &pre_if_var_map, &[
            (normal_exits[0], &then_var_map_end),
            (normal_exits[1], &else_var_map_end),
        ], slots)?;
        if let Some(observer) = observer.as_deref_mut() {
            observer.completed_merge(self, normal_exits, &joined)?;
        }
        self.pop_if_merge();
        // Pop merge debug region
        self.debug_pop_region();
        Ok(Some(result))
    }
}
