/*!
 * MIR Verification - SSA form and semantic verification
 *
 * Implements dominance checking, SSA verification, and semantic analysis
 */

use super::{MirFunction, MirModule};
use hakorune_runtime::debug::log as dlog;
use crate::mir::verification_types::VerificationError;

/// Collect errors from a `Result<(), Vec<VerificationError>>` into a target vec.
/// Replaces the recurring `if let Err(mut $name) = $expr { $target.append(&mut $name); }` pattern.
macro_rules! collect_errors {
    ($target:expr, $check:expr) => {
        if let Err(mut _errs) = $check {
            $target.append(&mut _errs);
        }
    };
}

mod awaits;
mod barrier;
pub(in crate::mir) mod borrowed_integer_comparison;
mod cfg;
pub(in crate::mir) use cfg::check_complete_control_flow;
mod contract_carriers;
pub(crate) mod local_slot_writes;
pub(crate) mod ownership_coverage;
mod ownership_exit;
pub(crate) mod final_verification;
pub(in crate::mir) use ownership_exit::proven_object_exit_violations;
mod fastmem;
pub(crate) mod geometry;
mod hako_alloc_page_lifecycle;
mod inline_required;
mod invoke;
pub(in crate::mir) use invoke::{
    check_object_end, check_string_call_source_uses, requires_borrowed_call_argument_source_uses,
    requires_dynamic_field_source_uses, object_end_steps_v1,
};
mod legacy;
mod module_metadata;
mod numeric_substrate;
pub(crate) mod return_outcome;
mod rune_contracts;
pub(crate) mod scalar_origin;
pub(in crate::mir) use scalar_origin::check_borrowed_call_integer_v1;
mod string_kernel;
mod uses;
pub(crate) mod utils; // Phase 257 P1-2: Made public for loop_header_phi_builder

/// MIR verifier for SSA form and semantic correctness
pub struct MirVerifier {
    /// Current verification errors
    errors: Vec<VerificationError>,
    /// Selected Dynamic uses an environment-independent verification policy.
    strict_policy: bool,
}

/// Which verify a module gets: the pre-transform report, which has no source,
/// or a source-bound final verify, which may or may not hold a retained root.
/// Only the final one proves counted functions.
#[derive(Clone, Copy)]
pub(in crate::mir::verification) enum ModuleVerifyLaneV1<'a> {
    Report,
    Final(Option<&'a crate::mir::finalized_root_handoff::FinalizedRootHandoffV1>),
}

impl<'a> ModuleVerifyLaneV1<'a> {
    pub(in crate::mir::verification) fn root(self) -> Option<&'a crate::mir::finalized_root_handoff::FinalizedRootHandoffV1> {
        match self {
            Self::Report => None,
            Self::Final(root) => root,
        }
    }
}

impl MirVerifier {
    /// Create a new MIR verifier
    pub fn new() -> Self {
        Self {
            errors: Vec::new(),
            strict_policy: false,
        }
    }

    /// Construct the verification policy used after selected Dynamic sealing.
    /// Compatibility environment variables must not weaken this barrier.
    pub fn new_strict() -> Self {
        Self {
            errors: Vec::new(),
            strict_policy: true,
        }
    }

    /// Verify an entire MIR module under the sealed-corridor call-edge
    /// policy — the cataloged Integer-domain argument rule applies.
    pub fn verify_module(&mut self, module: &MirModule) -> Result<(), Vec<VerificationError>> {
        self.verify_module_with_call_edge_policy(
            module,
            invoke::CatalogedCallEdgePolicyV1::Sealed,
            ModuleVerifyLaneV1::Report,
        )
    }

    /// Document policy still replays the original loans when publication has
    /// retained them.
    pub(crate) fn verify_document_module_with_finalized_root(
        &mut self,
        module: &MirModule,
        root: Option<&crate::mir::finalized_root_handoff::FinalizedRootHandoffV1>,
    ) -> Result<(), Vec<VerificationError>> {
        self.verify_module_with_call_edge_policy(
            module,
            invoke::CatalogedCallEdgePolicyV1::Document,
            ModuleVerifyLaneV1::Final(root),
        )
    }

    /// Final source-bound gate; the pretransform report remains unchanged.
    pub(crate) fn verify_module_with_finalized_root(
        &mut self,
        module: &MirModule,
        root: Option<&crate::mir::finalized_root_handoff::FinalizedRootHandoffV1>,
    ) -> Result<(), Vec<VerificationError>> {
        self.verify_module_with_call_edge_policy(
            module,
            invoke::CatalogedCallEdgePolicyV1::Sealed,
            ModuleVerifyLaneV1::Final(root),
        )
    }

    pub(in crate::mir) fn verify_diagnostic_module_with_finalized_root(
        &mut self,
        module: &MirModule,
        root: &crate::mir::finalized_root_handoff::FinalizedRootHandoffV1,
    ) -> Result<(), Vec<VerificationError>> {
        self.verify_module_with_call_edge_policy(
            module,
            invoke::CatalogedCallEdgePolicyV1::Diagnostic,
            ModuleVerifyLaneV1::Final(Some(root)),
        )
    }

    /// The dump's final source-bound gate when no root was retained: the same
    /// counted pass, which refuses a counted function without its real owner.
    pub(in crate::mir) fn verify_unrooted_counted_functions(
        &mut self,
        module: &MirModule,
    ) -> Result<(), Vec<VerificationError>> {
        let mut errors = Vec::new();
        for function in module.functions.values() {
            let geometry = geometry::FunctionVerificationGeometry::new(function);
            collect_errors!(errors, invoke::check_counted_function(module, &geometry, ModuleVerifyLaneV1::Final(None)));
        }
        if errors.is_empty() { Ok(()) } else { Err(errors) }
    }

    /// Verify an entire MIR module under an explicit cataloged
    /// call-edge policy.
    fn verify_module_with_call_edge_policy(
        &mut self,
        module: &MirModule,
        edge_policy: invoke::CatalogedCallEdgePolicyV1,
        lane: ModuleVerifyLaneV1<'_>,
    ) -> Result<(), Vec<VerificationError>> {
        let root = lane.root();
        self.errors.clear();
        let geometries: geometry::ModuleGeometry<'_> = module
            .functions
            .values()
            .map(|f| {
                (
                    f as *const MirFunction,
                    geometry::FunctionVerificationGeometry::new(f),
                )
            })
            .collect();

        // Canonical Fault control is not a compatibility/dev verification lane.
        collect_errors!(
            self.errors,
            invoke::check_module_with_source(module, edge_policy, root, &geometries)
        );
        for function in module.functions.values() {
            collect_errors!(self.errors, borrowed_integer_comparison::check(function));
            collect_errors!(
                self.errors,
                invoke::check_function_structure_in_module(
                    module,
                    &geometries[&(function as *const MirFunction)],
                )
            );
        }
        if !self.errors.is_empty() {
            return Err(self.errors.clone());
        }
        // Ownership after structure. A source-bound final verify, in every
        // lane, proves each counted function once; the rest keep their walk.
        for function in module.functions.values() {
            collect_errors!(
                self.errors,
                invoke::check_counted_function(
                    module,
                    &geometries[&(function as *const MirFunction)],
                    lane,
                )
            );
        }
        if !self.errors.is_empty() {
            return Err(self.errors.clone());
        }

        // Stage‑B/selfhost 専用: dev verify を一時緩和するためのトグル
        if !self.strict_policy && !crate::config::env::stageb_dev_verify_enabled() {
            return Ok(());
        }

        collect_errors!(
            self.errors,
            numeric_substrate::check_exact_numeric_field_assignments(module)
        );
        collect_errors!(
            self.errors,
            module_metadata::check_module_metadata_invariants(module)
        );
        collect_errors!(
            self.errors,
            contract_carriers::check_contract_carrier_invariants(module)
        );
        collect_errors!(
            self.errors,
            hako_alloc_page_lifecycle::check_hako_alloc_page_lifecycle_invariants(module)
        );

        for (_name, function) in &module.functions {
            if let Err(mut func_errors) =
                self.verify_function_body(function, &geometries[&(function as *const MirFunction)])
            {
                // Dev-only trace: BreakFinderBox / LoopSSA 周辺のSSAバグを詳細に観測する。
                //
                // NYASH_BREAKFINDER_SSA_TRACE=1 のときだけ有効になり、
                // compiler_stageb.hako など大規模モジュール内での
                // BreakFinderBox.* に対する UndefinedValue を詳細に出力する。
                //
                // 併せて、同じトグルで「任意の関数」に対する UndefinedValue も
                // 簡易ログとして出力し、どの関数で支配関係が崩れているかを
                // 追いやすくしている（箱理論の観測レイヤー強化）。
                if std::env::var("NYASH_BREAKFINDER_SSA_TRACE").ok().as_deref() == Some("1") {
                    let log = hakorune_runtime::runtime::get_global_ring0().log.clone();
                    // 1) BreakFinderBox / LoopSSA 向けの詳細ログ
                    if function.signature.name.starts_with("BreakFinderBox.")
                        || function.signature.name.starts_with("LoopSSA.")
                    {
                        for e in &func_errors {
                            if let VerificationError::UndefinedValue {
                                value,
                                block,
                                instruction_index,
                            } = e
                            {
                                if let Some(bb) = function.blocks.get(block) {
                                    let inst = bb.instructions.get(*instruction_index);
                                    log.debug(&format!(
                                        "[breakfinder/ssa] UndefinedValue {:?} in fn {} at bb={:?}, inst={} => {:?}",
                                        value,
                                        function.signature.name,
                                        block,
                                        instruction_index,
                                        inst,
                                    ));
                                } else {
                                    log.debug(&format!(
                                        "[breakfinder/ssa] UndefinedValue {:?} in fn {} at bb={:?}, inst={}",
                                        value,
                                        function.signature.name,
                                        block,
                                        instruction_index
                                    ));
                                }
                            }
                        }
                    }

                    // 2) 任意の関数向けの簡易 UndefinedValue ログ
                    for e in &func_errors {
                        match e {
                            VerificationError::UndefinedValue {
                                value,
                                block,
                                instruction_index,
                            } => {
                                log.debug(&format!(
                                    "[mir-ssa-debug] UndefinedValue {:?} in fn {} at bb={:?}, inst={}",
                                    value,
                                    function.signature.name,
                                    block,
                                    instruction_index
                                ));
                                if let Some(bb) = function.blocks.get(block) {
                                    let inst_opt = bb
                                        .all_spanned_instructions_enumerated()
                                        .nth(*instruction_index);
                                    if let Some((_idx, sp)) = inst_opt {
                                        log.debug(&format!(
                                            "[mir-ssa-debug-inst]   inst={:?}",
                                            sp.inst
                                        ));
                                    }
                                }
                            }
                            VerificationError::DominatorViolation {
                                value,
                                use_block,
                                def_block,
                            } => {
                                log.debug(&format!(
                                    "[mir-ssa-debug] DominatorViolation {:?} in fn {}: use_block={:?}, def_block={:?}",
                                    value,
                                    function.signature.name,
                                    use_block,
                                    def_block
                                ));
                            }
                            _ => {}
                        }
                    }
                }

                // Add function context to errors
                for _error in &mut func_errors {
                    // Could add function name to error context here
                }
                self.errors.extend(func_errors);
            }
        }

        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(self.errors.clone())
        }
    }

    /// Standalone verification has no module/source authority. Keep its
    /// complete Invoke and affine checks before the shared function checks.
    pub fn verify_function(
        &mut self,
        function: &MirFunction,
    ) -> Result<(), Vec<VerificationError>> {
        let mut errors = Vec::new();
        let geometry = geometry::FunctionVerificationGeometry::new(function);
        collect_errors!(errors, borrowed_integer_comparison::check(function));
        collect_errors!(errors, invoke::check_function_with_geometry(&geometry));
        collect_errors!(errors, self.verify_function_body(function, &geometry));
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// Module entry already checked Invoke structure with the actual module
    /// and String lifetimes with its source handoff. Do not repeat either as
    /// a source-less standalone check; all remaining function checks stay here.
    fn verify_function_body(
        &mut self,
        function: &MirFunction,
        geometry: &geometry::FunctionVerificationGeometry<'_>,
    ) -> Result<(), Vec<VerificationError>> {
        let mut local_errors = Vec::new();

        let skip_phi_checks = !self.strict_policy && crate::config::env::verify_allow_no_phi();
        local_errors.extend_from_slice(geometry.ssa_errors());
        if !skip_phi_checks {
            local_errors.extend_from_slice(geometry.dominance_errors());
        }

        // 3. Check control flow integrity
        collect_errors!(local_errors, cfg::check_control_flow(function));

        // Active non-void return contracts require a final value on every
        // reachable terminating return/fallthrough path.
        if let Err(reason) = return_outcome::check_return_outcomes(function) {
            local_errors.push(VerificationError::ControlFlowError {
                block: function.entry_block,
                reason,
            });
        }

        // Phase 257 P1-1: PHI predecessor validation
        collect_errors!(
            local_errors,
            cfg::check_phi_predecessors_with(
                function,
                geometry.predecessors(),
                geometry.reachable()
            )
        );

        // Merge and PHI checks borrow the same immutable function geometry.
        if !skip_phi_checks {
            local_errors.extend_from_slice(geometry.merge_errors());
        }
        // 5. Minimal checks for WeakRef/Barrier
        collect_errors!(local_errors, barrier::check_weakref_and_barrier(function));
        // 6. Light barrier-context diagnostic (strict mode only)
        collect_errors!(local_errors, barrier::check_barrier_context(function));
        // 7. Forbid legacy instructions (must be rewritten to Core-15)
        collect_errors!(local_errors, self.verify_no_legacy_ops(function));
        // 8. Async semantics: ensure checkpoints around await
        collect_errors!(local_errors, awaits::check_await_checkpoints(function));

        // 9. PHI-off strict edge-copy policy (optional)
        if !self.strict_policy
            && crate::config::env::mir_no_phi()
            && crate::config::env::verify_edge_copy_strict()
        {
            collect_errors!(
                local_errors,
                self.verify_edge_copy_strict(function, geometry)
            );
        }

        // 10. Ret-block purity (optional, dev-only)
        if !self.strict_policy && crate::config::env::verify_ret_purity() {
            collect_errors!(local_errors, self.verify_ret_block_purity(function));
        }

        // 11. String direct-kernel legality / consumer rule verification
        collect_errors!(
            local_errors,
            string_kernel::check_string_kernel_plans(function)
        );

        // 12. Rune contract metadata verification before any backend may trust it.
        collect_errors!(local_errors, rune_contracts::check_rune_contracts(function));

        // 13. Required inline verification before strict lowering may trust it.
        collect_errors!(
            local_errors,
            inline_required::check_required_inline_plans(function)
        );

        // 14. FastMemory MemOp region contract verification before any backend
        // may consume the dialect.
        collect_errors!(local_errors, fastmem::check_fastmem_regions(function));

        if local_errors.is_empty() {
            Ok(())
        } else {
            if dlog::on("NYASH_DEBUG_VERIFIER") {
                let log = hakorune_runtime::runtime::get_global_ring0().log.clone();
                log.debug(&format!(
                    "[VERIFY] {} errors in function {}",
                    local_errors.len(),
                    function.signature.name
                ));
                for e in &local_errors {
                    match e {
                        VerificationError::MergeUsesPredecessorValue {
                            value,
                            merge_block,
                            pred_block,
                        } => {
                            log.debug(&format!(
                                "  • MergeUsesPredecessorValue: value=%{:?} merge_bb={:?} pred_bb={:?} -- hint: insert/use Phi in merge block for values from predecessors",
                                value, merge_block, pred_block
                            ));
                        }
                        VerificationError::DominatorViolation {
                            value,
                            use_block,
                            def_block,
                        } => {
                            log.debug(&format!(
                                "  • DominatorViolation: value=%{:?} use_bb={:?} def_bb={:?} -- hint: ensure definition dominates use, or route via Phi",
                                value, use_block, def_block
                            ));
                        }
                        VerificationError::InvalidPhi {
                            phi_value,
                            block,
                            reason,
                        } => {
                            log.debug(&format!(
                                "  • InvalidPhi: phi_dst=%{:?} in bb={:?} reason={} -- hint: check inputs cover all predecessors and placed at block start",
                                phi_value, block, reason
                            ));
                        }
                        VerificationError::InvalidWeakRefSource {
                            weak_ref,
                            block,
                            instruction_index,
                            reason,
                        } => {
                            log.debug(&format!(
                                "  • InvalidWeakRefSource: weak=%{:?} at {}:{} reason='{}' -- hint: source must be WeakRef(new); ensure creation precedes load and value flows correctly",
                                weak_ref, block, instruction_index, reason
                            ));
                        }
                        VerificationError::InvalidBarrierPointer {
                            ptr,
                            block,
                            instruction_index,
                            reason,
                        } => {
                            log.debug(&format!(
                                "  • InvalidBarrierPointer: ptr=%{:?} at {}:{} reason='{}' -- hint: barrier pointer must be a valid ref (not void/null); ensure it is defined and non-void",
                                ptr, block, instruction_index, reason
                            ));
                        }
                        VerificationError::SuspiciousBarrierContext {
                            block,
                            instruction_index,
                            note,
                        } => {
                            log.debug(&format!(
                                "  • SuspiciousBarrierContext: at {}:{} note='{}' -- hint: place barrier within ±2 of load/store/ref ops in same block or disable strict check",
                                block, instruction_index, note
                            ));
                        }
                        other => {
                            log.debug(&format!("  • {:?}", other));
                        }
                    }
                }
            }
            Err(local_errors)
        }
    }

    /// When PHI-off strict mode is enabled, enforce that merge blocks do not
    /// introduce self-copies and that each predecessor provides a Copy into the
    /// merged destination for values used in the merge block that do not dominate it.
    fn verify_edge_copy_strict(
        &self,
        function: &MirFunction,
        geometry: &geometry::FunctionVerificationGeometry<'_>,
    ) -> Result<(), Vec<VerificationError>> {
        let mut errors = Vec::new();
        let preds = geometry.predecessors();
        let dominators = geometry.dominators();

        for (merge_bid, merge_bb) in &function.blocks {
            let p = preds.get(merge_bid).cloned().unwrap_or_default();
            if p.len() < 2 {
                continue; // Only enforce on real merges (>=2 predecessors)
            }

            // Collect values used in merge block
            let mut used_values = std::collections::HashSet::new();
            for sp in merge_bb.all_spanned_instructions() {
                for v in sp.inst.used_values() {
                    used_values.insert(v);
                }
            }

            // For each used value that doesn't dominate the merge block, enforce edge-copy policy
            for &u in &used_values {
                if let Some(def_bb) = geometry.definition_block(u) {
                    // If the def dominates the merge block, edge copies are not required
                    let dominated = dominators.dominates(def_bb, *merge_bid);
                    if dominated && def_bb != *merge_bid {
                        continue;
                    }
                }

                // Merge block itself must not contain a Copy to the merged value
                let has_self_copy_in_merge = merge_bb.instructions.iter().any(
                    |inst| matches!(inst, super::MirInstruction::Copy { dst, .. } if *dst == u),
                );
                if has_self_copy_in_merge {
                    errors.push(VerificationError::EdgeCopyStrictViolation {
                        block: *merge_bid,
                        value: u,
                        pred_block: None,
                        reason:
                            "merge block contains Copy to merged value; use predecessor copies only"
                                .to_string(),
                    });
                }

                // Each predecessor must provide a Copy into the merged destination
                for pred in &p {
                    let Some(pbb) = function.blocks.get(pred) else {
                        continue;
                    };
                    let has_copy = pbb.instructions.iter().any(|inst| {
                        matches!(
                            inst,
                            super::MirInstruction::Copy { dst, .. } if *dst == u
                        )
                    });
                    if !has_copy {
                        errors.push(VerificationError::MergeUsesPredecessorValue {
                            value: u,
                            merge_block: *merge_bid,
                            pred_block: *pred,
                        });
                    }
                }
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// Verify that any block ending with Return contains no side-effecting instructions before it.
    /// Allowed before Return: Const, Copy, Phi only. Others are considered side-effecting for this policy.
    fn verify_ret_block_purity(
        &self,
        function: &MirFunction,
    ) -> Result<(), Vec<VerificationError>> {
        use super::MirInstruction as I;
        let mut errors = Vec::new();
        for (bid, bb) in &function.blocks {
            if let Some(I::Return { .. }) = bb.terminator {
                for (idx, inst) in bb.instructions.iter().enumerate() {
                    let allowed = matches!(inst, I::Const { .. } | I::Copy { .. } | I::Phi { .. });
                    if !allowed {
                        let name = format!("{:?}", inst);
                        errors.push(VerificationError::RetBlockSideEffect {
                            block: *bid,
                            instruction_index: idx,
                            name,
                        });
                    }
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// Reject legacy instructions that should be rewritten to Core-15 equivalents
    /// Skips check when NYASH_VERIFY_ALLOW_LEGACY=1
    fn verify_no_legacy_ops(&self, function: &MirFunction) -> Result<(), Vec<VerificationError>> {
        if self.strict_policy {
            legacy::check_no_legacy_ops_strict(function)
        } else {
            legacy::check_no_legacy_ops(function)
        }
    }
}

impl Default for MirVerifier {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::MirVerifier;
    use crate::mir::{
        BasicBlockId, MirFunction, MirInstruction, MirModule,
        MirType,
    };

    fn invalid_strict_module() -> MirModule {
        let mut function = crate::mir::test_support::pure_function(
            "strict/0".to_owned(),
            vec![],
            MirType::Integer,
        );
        function
            .get_block_mut(BasicBlockId::new(0))
            .expect("entry block")
            .set_terminator(MirInstruction::Return { value: None });
        function.metadata.declared_return_type_name = Some("i64".to_owned());
        crate::mir::type_contracts::return_exit::refresh_function_return_exit_contract(
            &mut function,
        );
        let mut module = MirModule::new("strict".to_owned());
        module.add_function(function);
        module
    }

    #[test]
    fn strict_policy_rejects_invalid_return_without_ambient_configuration() {
        let module = invalid_strict_module();
        let mut verifier = MirVerifier::new_strict();
        assert!(verifier.verify_module(&module).is_err());
    }

    #[test]
    fn strict_policy_ignores_compatibility_verifier_switches() {
        hakorune_runtime::test_support::with_env_vars(
            &[
                ("NYASH_STAGEB_DEV_VERIFY", Some("0")),
                ("NYASH_VERIFY_ALLOW_NO_PHI", Some("1")),
                ("NYASH_MIR_NO_PHI", Some("1")),
                ("NYASH_VERIFY_ALLOW_LEGACY", Some("1")),
            ],
            || {
                let module = invalid_strict_module();
                let mut verifier = MirVerifier::new_strict();
                assert!(verifier.verify_module(&module).is_err());
            },
        );
    }
}

/// Validate selected canonical rows before serialization, without source-plan waivers.
pub(crate) fn reject_canonical_legacy_null_comparisons(
    function: &MirFunction,
) -> Result<(), &'static str> {
    invoke::reject_canonical_legacy_null_comparisons(function)
}
