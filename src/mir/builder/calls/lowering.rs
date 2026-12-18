//! 🎯 箱理論: 関数lowering処理 - オーケストレーター
//!
//! ## 責務
//! このモジュールは **オーケストレーター** として、関数lowering処理全体を統括する：
//! - static/instance method を MIR function に lowering する統合エントリーポイント提供
//! - 以下の専門モジュールへの処理委譲と調整を行う：
//!   - `context_lifecycle`: Context準備・復元ライフサイクル管理
//!   - `skeleton_builder`: 関数スケルトン（signature + entry block）生成
//!   - `parameter_setup`: パラメータ変数マッピング設定
//!
//! ## アーキテクチャ
//! ```text
//! lowering.rs (オーケストレーター)
//!   ├─ function_session::{capture_legacy_function_pending_session_v1, ...}
//!   ├─ Step 2: skeleton_builder::create_function_skeleton()
//!   ├─ Step 3: parameter_setup::setup_function_params()
//!   ├─ Step 4: port-aware recursive body descent
//!   ├─ Step 5: finalize_function_draft() (未公開 draft を返す)
//!   └─ session close: caller restore → module commit
//! ```
//!
//! ## 設計原則
//! - **単一責任**: 各ステップは専門モジュールまたはこのファイル内の専門関数が担当
//! - **明確な境界**: Context管理・スケルトン生成・パラメータ設定は外部モジュール、本体lowering・finalize処理はこのファイル
//! - **Box理論**: BoxCompilationContext による完全独立化、型情報・変数マッピングの適切な管理

use crate::ast::{ASTNode, ParamDecl};
use crate::mir::builder::{MirBuilder, MirFunction, MirInstruction, MirType};
use crate::mir::function::MirParamDecl;
use std::collections::BTreeSet;

fn parse_declared_method_arity(func_name: &str) -> Option<usize> {
    let (_, tail) = func_name.rsplit_once('/')?;
    tail.parse::<usize>().ok()
}

fn is_constructor_name(func_name: &str) -> bool {
    func_name.contains(".birth/") || func_name.contains(".init/") || func_name.contains(".pack/")
}

pub(in crate::mir::builder) fn normalize_instance_method_params(
    func_name: &str,
    mut params: Vec<String>,
) -> Vec<String> {
    let Some(declared_arity) = parse_declared_method_arity(func_name) else {
        return params;
    };

    if params.len() == declared_arity {
        return params;
    }

    // Defensive normalization is constructor-only.
    // Instance methods need receiver + declared args, so normalizing them here
    // can create arity regressions (e.g. run/1 declared=1 call=2).
    if is_constructor_name(func_name) && params.len() == declared_arity + 1 {
        params.remove(0);
        return params;
    }

    params
}

pub(in crate::mir::builder) fn normalize_instance_method_param_decls(
    func_name: &str,
    mut param_decls: Vec<ParamDecl>,
) -> Vec<ParamDecl> {
    let Some(declared_arity) = parse_declared_method_arity(func_name) else {
        return param_decls;
    };

    if param_decls.len() == declared_arity {
        return param_decls;
    }

    if is_constructor_name(func_name) && param_decls.len() == declared_arity + 1 {
        param_decls.remove(0);
        return param_decls;
    }

    param_decls
}

pub(in crate::mir::builder) fn mir_param_decls_from_source(
    params: &[String],
    param_decls: &[ParamDecl],
) -> Vec<MirParamDecl> {
    ParamDecl::with_name_fallback(param_decls, params)
        .iter()
        .map(|decl| MirParamDecl {
            name: decl.name.clone(),
            declared_type_name: decl.declared_type_name.clone(),
            implicit_receiver: false,
        })
        .collect()
}

pub(in crate::mir::builder) fn mir_method_param_decls_from_source(
    _box_name: &str,
    params: &[String],
    param_decls: &[ParamDecl],
) -> Vec<MirParamDecl> {
    let mut decls = Vec::with_capacity(params.len() + 1);
    decls.push(MirParamDecl {
        name: "me".to_string(),
        declared_type_name: None,
        implicit_receiver: true,
    });
    decls.extend(mir_param_decls_from_source(params, param_decls));
    decls
}

impl MirBuilder {
    pub(in crate::mir::builder) fn observe_legacy_method_lowering_v1(
        &self,
        function_name: &str,
        body: &[ASTNode],
        box_name: Option<&str>,
    ) {
        if crate::config::env::joinir_dev::debug_enabled() {
            let ring0 = hakorune_runtime::runtime::get_global_ring0();
            let detail = box_name.map_or_else(
                || format!("function='{function_name}'"),
                |box_name| format!("function='{function_name}' box={box_name}"),
            );
            ring0.log.debug(&format!(
                "[legacy_method_lowering] body_nodes={} {detail}",
                body.len()
            ));
        }
        let strict_or_dev = hakorune_runtime::config::env::joinir_dev::strict_enabled()
            || crate::config::env::joinir_dev_enabled();
        let planner_required =
            strict_or_dev && crate::config::env::joinir_dev::planner_required_enabled();
        if planner_required && !has_any_loop(body) {
            let message = format!("[joinir/no_plan reason=no_loop] func={function_name}");
            if crate::config::env::joinir_dev::strict_planner_required_enabled() {
                let ring0 = hakorune_runtime::runtime::get_global_ring0();
                let _ = ring0.io.stderr_write(format!("{message}\n").as_bytes());
            } else if crate::config::env::joinir_dev::debug_enabled() {
                let ring0 = hakorune_runtime::runtime::get_global_ring0();
                ring0.log.debug(&message);
            }
        }
    }

    // ============================================================================
    // Step 5: 関数finalize (Function Finalization)
    // ============================================================================

    #[cfg(test)]
    pub(in crate::mir::builder) fn finalize_function_draft_with_sources_v1(
        &mut self,
        returns_value: bool,
        result_source: Option<&crate::mir::normal_callable_semantic_package::CallableResultSourceV1>,
        implicit_end: Option<&super::super::port_aware_function_draft_impl::ImplicitCallableEndV1>,
    ) -> Result<MirFunction, String> {
        let module = self.current_module.take();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let lookup = module.as_ref().map(|module| {
                module as &dyn super::super::function_signature_lookup::FunctionSignatureLookupV1
            });
            self.finalize_function_draft_with_body_sources_v1(returns_value, lookup, result_source, implicit_end)
        }));
        self.current_module = module;
        match result {
            Ok(result) => result,
            Err(payload) => std::panic::resume_unwind(payload),
        }
    }

    pub(in crate::mir::builder) fn finalize_function_draft_with_body_sources_v1(
        &mut self,
        returns_value: bool,
        lookup: Option<&dyn super::super::function_signature_lookup::FunctionSignatureLookupV1>,
        result_source: Option<&crate::mir::normal_callable_semantic_package::CallableResultSourceV1>,
        implicit_end: Option<&super::super::port_aware_function_draft_impl::ImplicitCallableEndV1>,
    ) -> Result<MirFunction, String> {
        if let Some(end) = implicit_end { end.validate_finalized_body_v1(self)?; }
        // Void return追加（必要な場合）
        if !returns_value {
            if let Some(ref mut f) = self.function_state.current_function {
                if let Some(block) = f.get_block(self.function_state.current_block.unwrap()) {
                    if !block.is_terminated() {
                        if implicit_end.is_some() {
                            return Err("[freeze:contract][implicit-exit/unconsumed]".into());
                        }
                        let void_val = crate::mir::builder::emission::constant::emit_void(self)?;
                        self.emit_instruction(MirInstruction::Return { value: Some(void_val) })?;
                    }
                }
            }
        }

        if let Some(ref mut f) = self.function_state.current_function {
            use crate::mir::type_propagation::TypePropagationPipeline;
            TypePropagationPipeline::run(f, &mut self.function_state.type_ctx.value_types)?;
        }

        if let (Some(function), Some(lookup)) =
            (self.function_state.current_function.as_ref(), lookup)
        {
            crate::mir::builder::type_hint_providers::annotate_missing_result_types_from_calls_and_await_with_lookup(
                &mut self.function_state.type_ctx,
                function,
                lookup,
            );
        }

        // FINALIZE0-VERIFY-SPLIT0-I0: normalize only explicit transient stale
        // rows before the existing metadata snapshot.  This is unconditional
        // correctness work for the final function draft; module finalization
        // and loop diagnostics retain their legacy helper until their own
        // post-mutation boundaries are selected.
        if let Some(function) = self.function_state.current_function.as_ref() {
            let pending_phi_destinations = self
                .function_state
                .pending_phis
                .iter()
                .map(|(_block, value, _name)| *value)
                .collect::<BTreeSet<_>>();
            let pinned_values = self
                .function_state
                .pin_slot_names
                .keys()
                .copied()
                .collect::<BTreeSet<_>>();
            let prepared = crate::mir::builder::emission::value_lifecycle_definition::prepare_transient_stale_value_facts_v1(
                function,
                &self.function_state.type_ctx.value_types,
                &pending_phi_destinations,
                &pinned_values,
            )
            .map_err(|error| {
                format!(
                    "{error} fn={} tag=finalize_function_draft",
                    function.signature.name
                )
            })?;
            prepared.commit(&mut self.function_state.type_ctx);
        }

        let origin_caller_rows = self.value_origin_caller_rows();

        // 型推論
        if let Some(ref mut f) = self.function_state.current_function {
            if let Some(source) = result_source.and_then(|source| source.borrowed_nullable()) {
                source.validate_function(f)?;
                // Preserve the original non-owning result's tagged carrier;
                // its source support, not Null inference, owns the result law.
                f.signature.return_type = MirType::Unknown;
            } else if let Some(source) = result_source.and_then(|source| source.scalar()) {
                let expected = match source.kind() {
                    crate::mir::resolved_semantics::home_new_prefix::SourceScalarKind::Integer => MirType::Integer,
                    crate::mir::resolved_semantics::home_new_prefix::SourceScalarKind::Bool => MirType::Bool,
                };
                let values = f.blocks.values().flat_map(|block| block.instructions.iter().chain(block.terminator.iter()))
                    .filter_map(|instruction| match instruction {
                        MirInstruction::Return { value } => Some(*value), _ => None,
                    }).collect::<Vec<_>>();
                if values.is_empty() || source.returns().is_empty()
                    || source.completion().owner() != source.owner()
                    || values.iter().any(|value| value.is_none_or(|value|
                        self.function_state.type_ctx.value_types.get(&value) != Some(&expected)))
                {
                    if crate::config::env::builder_debug_enabled() {
                        eprintln!("[scalar-return] function:\n{}", crate::mir::MirPrinter::new().print_function(f));
                    }
                    return Err(format!("[freeze:contract][callable-scalar/return-type-mismatch] owner={:?} fn={} expected={expected:?} returns={:?}",
                        source.owner(), f.signature.name, values.iter().map(|value|
                            (*value, value.and_then(|value| self.function_state.type_ctx.value_types.get(&value))))
                            .collect::<Vec<_>>()));
                }
                f.signature.return_type = expected;
            } else if returns_value && matches!(f.signature.return_type, MirType::Void | MirType::Unknown)
            {
                // Collect Return operands in block order and prefer a concrete
                // result over Void or Unknown, as on the module root path.
                let mut candidates: Vec<crate::mir::ValueId> = Vec::new();
                for bb in f.blocks.values() {
                    for inst in bb.instructions.iter() {
                        if let MirInstruction::Return { value: Some(v) } = inst {
                            candidates.push(*v);
                        }
                    }
                    if let Some(MirInstruction::Return { value: Some(v) }) = &bb.terminator {
                        candidates.push(*v);
                    }
                }
                let mut inferred: Option<MirType> = None;
                for v in candidates {
                    let Some(mt) = self.function_state.type_ctx.value_types.get(&v).cloned()
                    else {
                        continue;
                    };
                    if matches!(mt, MirType::Void | MirType::Unknown) {
                        inferred.get_or_insert(mt);
                    } else {
                        inferred = Some(mt);
                        break;
                    }
                }
                if let Some(mt) = inferred {
                    f.signature.return_type = mt;
                }
            }

            // Keep per-function metadata complete before the function enters the
            // module so later canonicalization sees the same receiver facts on
            // direct-lowered instance methods as it does on main: the one
            // shared finalization merge, as on the module root path.
            super::super::module_finalization_function_metadata::
                PreparedModuleFinalizationFunctionMetadataV1::prepare(
                    f,
                    &self.function_state.type_ctx.value_types,
                    origin_caller_rows,
                )
                .commit_into(f);
        }

        if let Some(function) = self.function_state.current_function.as_ref() {
            crate::mir::builder::emission::value_lifecycle_definition::verify_completed_draft_typed_value_definitions_v1(
                function,
                &self.function_state.type_ctx.value_types,
            )
            .map_err(|error| {
                format!(
                    "{error} fn={} tag=finalize_function_draft",
                    function.signature.name
                )
            })?;
        }

        self.finish_function_control_v1()?;

        // The completed-draft verifier above runs after metadata publication
        // and before the draft leaves this function-owned session.
        self.function_state.current_function.take().ok_or_else(|| {
            "[freeze:contract][canonical_function_session/finalize_without_draft]".to_string()
        })
    }

}

// ============================================================================
// Helper Functions (ヘルパー関数)
// ============================================================================

/// ループ検出ヘルパー: 関数本体にループが含まれるか判定
///
/// planner_required モード時に「ループがない → JoinIR plan 不要」の判断に使用
fn has_any_loop(body: &[ASTNode]) -> bool {
    for stmt in body {
        if node_has_loop(stmt) {
            return true;
        }
    }
    false
}

/// ノード単位のループ検出: 再帰的にASTノードをトラバースしてループを検索
fn node_has_loop(node: &ASTNode) -> bool {
    match node {
        ASTNode::Loop { .. } | ASTNode::LoopRange { .. } => true,
        ASTNode::ScopeBox { body, .. } => has_any_loop(body),
        ASTNode::If {
            then_body,
            else_body,
            ..
        } => {
            if has_any_loop(then_body) {
                return true;
            }
            if let Some(else_body) = else_body {
                return has_any_loop(else_body);
            }
            false
        }
        _ => false,
    }
}
