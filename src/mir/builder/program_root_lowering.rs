//! Shared Program-only root lowering after catalog installation.
//!
//! Selected normal/default reaches this owner through its sealed Program
//! product. No arbitrary-AST root facade participates in this lifecycle.

use crate::ast::ASTNode;
use hakorune_mir_builder::BoxCompilationContext;

use super::main_expansion::VerifiedRawRootExpansionV1;
use super::module_draft_collector::ModuleDraftCollectorV1;
use super::module_invocation_identity::ModuleInvocationBrandV1;
use super::module_lifecycle::RootCallableCapturePortV1;
use super::module_lowering_invocation::ModuleLoweringPortV1;
use super::nonmain_static_box_method_batch::PreparedNonMainStaticBoxMethodBatchV1;
use super::normal_callable_semantic_loan_port::NormalCallableSemanticPackagePortAdapterV1;
use super::normal_script_pre_effect_source_observation::CanonicalScriptCPreparedLoweringSourceV1;
use super::normal_script_runtime_block_port::NormalScriptRuntimeBlockPortV1;
use super::pinned_text_invocation_binding::PinnedTextCompileInvocationBindingRefV1;
use super::program_declaration_facts::PreparedNormalProgramDeclarationFactsV1;
use super::program_root_work_plan::{
    PreparedProgramRootRuntimeWorkV1, PreparedProgramRootWorkPlanPartsV1,
    ProgramRootTerminalScheduleV1, ProgramRootWorkPlanAdmissionV1, ScriptTailV1,
};
use super::program_static_table_metadata::PreparedNormalProgramStaticTableMetadataV1;
use super::raw_invocation_source_transport::{
    RawInvocationSourceTransportV1, RawSourceTransportPortV1,
};
use super::recursive_child_lowering::RawInvocationChildPortV1;
use super::stmts::block_driver::{drive_legacy_block_with_result_v1, legacy_block_value_v1};
use crate::mir::normal_callable_semantic_package::NormalCallableSemanticPackagePortV1;

use super::{
    MirBuilder, NormalEntryMaterializationSourceReceiptV1, RawEntryMaterializationSourceReceiptV1,
    UnpublishedCallableLoopRootScopeV1, ValueId,
};
use crate::mir::callable_result_representation::VerifiedStaticCallResultPublicationOwnerV1;

/// Scoped candidate context for one deferred non-Main static Box.
///
/// Unlike the raw compatibility transaction, this owns only the temporary
/// compilation context. The normal candidate keeps all other failed-lowering
/// effects until its outer invocation session discards them.
struct ProgramDeferredStaticCompilationContextScopeV1<'builder> {
    builder: &'builder mut MirBuilder,
    prior: Option<BoxCompilationContext>,
    restored: bool,
}

impl<'builder> ProgramDeferredStaticCompilationContextScopeV1<'builder> {
    fn open(builder: &'builder mut MirBuilder) -> Self {
        let prior = builder.comp_ctx.compilation_context.take();
        builder.comp_ctx.compilation_context = Some(BoxCompilationContext::new());
        Self {
            builder,
            prior,
            restored: false,
        }
    }

    fn run<Result>(mut self, lower: impl FnOnce(&mut MirBuilder) -> Result) -> Result {
        let result = lower(self.builder);
        self.restore();
        result
    }

    fn restore(&mut self) {
        if !self.restored {
            self.builder.comp_ctx.compilation_context = self.prior.take();
            self.restored = true;
        }
    }
}

impl Drop for ProgramDeferredStaticCompilationContextScopeV1<'_> {
    fn drop(&mut self) {
        self.restore();
    }
}

pub(super) struct ProgramDeferredStaticBoxLifecycleV1 {
    methods: PreparedNonMainStaticBoxMethodBatchV1,
}

pub(super) enum NormalScriptRootLoweringMode<'source> {
    Complete(CanonicalScriptCPreparedLoweringSourceV1<'source>),
    Unavailable,
}

pub(super) enum NormalCallableSemanticPackageMode<'package> {
    Installed(NormalCallableSemanticPackagePortV1<'package>),
    Compatibility(Option<RawEntryMaterializationSourceReceiptV1>),
}

/// A finished wrapper body returns a value for the existing root finalizer.
#[derive(Debug)]
pub(in crate::mir::builder) enum ProgramRootCompletionV1 {
    /// A component: its declarations are lowered and there is no wrapper.
    Component,
    WrapperBody(Option<ValueId>),
    ScriptBody {
        wrapper_value: Option<ValueId>,
        normal_tail: Option<ScriptNormalTailV1>,
    },
}

#[derive(Debug)]
pub(super) struct ScriptNormalTailV1 {
    pub(super) selection: ScriptTailV1,
    pub(super) value: ValueId,
}

impl ProgramDeferredStaticBoxLifecycleV1 {
    pub(super) fn new(name: String, methods: crate::ast::BoxMethodInventoryV1) -> Self {
        Self {
            methods: PreparedNonMainStaticBoxMethodBatchV1::prepare(name, methods),
        }
    }

    pub(super) fn lower_with_port_v1<Port>(
        self,
        builder: &mut MirBuilder,
        callables: &mut Port,
    ) -> Result<(), String>
    where
        Port: super::recursive_child_lowering::RawBoxMethodChildPortV1,
    {
        builder.trace_compile(format!("lower static box {}", self.methods.owner()));
        ProgramDeferredStaticCompilationContextScopeV1::open(builder)
            .run(|builder| self.methods.lower_with_port_v1(builder, callables))
    }

    pub(super) fn lower_normal_with_port_v1<Port>(
        self,
        builder: &mut MirBuilder,
        callables: &mut Port,
    ) -> Result<(), String>
    where
        Port: RootCallableCapturePortV1,
    {
        builder.trace_compile(format!("lower static box {}", self.methods.owner()));
        ProgramDeferredStaticCompilationContextScopeV1::open(builder)
            .run(|builder| self.methods.lower_root_with_port_v1(builder, callables))
    }

    pub(in crate::mir::builder) fn lower_raw_compat_with_port_v1(
        self,
        builder: &mut MirBuilder,
        callables: &mut RawInvocationChildPortV1<'_, '_>,
    ) -> Result<(), String> {
        builder.trace_compile(format!("lower static box {}", self.methods.owner()));
        ProgramDeferredStaticCompilationContextScopeV1::open(builder).run(|builder| {
            self.methods
                .lower_raw_compat_with_port_v1(builder, callables)
        })
    }
}

impl MirBuilder {
    pub(in crate::mir::builder) fn lower_normal_default_program_root_after_catalog_install_v1(
        &mut self,
        work: PreparedProgramRootWorkPlanPartsV1,
        source_ast: &ASTNode,
        expansion: &VerifiedRawRootExpansionV1<'_>,
        materialization: &NormalEntryMaterializationSourceReceiptV1,
        runtime_inputs: &super::NormalRuntimeInputSnapshotV1,
        brand: ModuleInvocationBrandV1,
        declaration_facts: PreparedNormalProgramDeclarationFactsV1,
        callable_mode: NormalCallableSemanticPackageMode<'_>,
        script_mode: NormalScriptRootLoweringMode<'_>,
        static_result_publication_owner: Option<VerifiedStaticCallResultPublicationOwnerV1>,
        target_binding: Option<PinnedTextCompileInvocationBindingRefV1<'_>>,
        callable_loop_root_scope: &mut UnpublishedCallableLoopRootScopeV1,
    ) -> Result<
        (
            ProgramRootCompletionV1,
            super::normal_callable_semantic_lowering_state::construction::RetainedConstructionDrafts,
            Option<super::normal_script_semantic_lowering_state::ScriptSemanticLoweringState>,
        ),
        String,
    >{
        self.lower_program_root_after_catalog_install_v1(
            work,
            source_ast,
            expansion,
            materialization,
            runtime_inputs,
            brand,
            declaration_facts,
            callable_mode,
            script_mode,
            static_result_publication_owner,
            target_binding,
            callable_loop_root_scope,
        )
    }

    fn lower_program_root_after_catalog_install_v1(
        &mut self,
        work: PreparedProgramRootWorkPlanPartsV1,
        snapshot: &ASTNode,
        expansion: &VerifiedRawRootExpansionV1<'_>,
        materialization: &NormalEntryMaterializationSourceReceiptV1,
        runtime_inputs: &super::NormalRuntimeInputSnapshotV1,
        brand: ModuleInvocationBrandV1,
        declaration_facts: PreparedNormalProgramDeclarationFactsV1,
        callable_mode: NormalCallableSemanticPackageMode<'_>,
        script_mode: NormalScriptRootLoweringMode<'_>,
        static_result_publication_owner: Option<VerifiedStaticCallResultPublicationOwnerV1>,
        target_binding: Option<PinnedTextCompileInvocationBindingRefV1<'_>>,
        callable_loop_root_scope: &mut UnpublishedCallableLoopRootScopeV1,
    ) -> Result<
        (
            ProgramRootCompletionV1,
            super::normal_callable_semantic_lowering_state::construction::RetainedConstructionDrafts,
            Option<super::normal_script_semantic_lowering_state::ScriptSemanticLoweringState>,
        ),
        String,
    >{
        let mut collector = match &callable_mode {
            NormalCallableSemanticPackageMode::Installed(_) => {
                ModuleDraftCollectorV1::with_required_object_definitions(brand)
            }
            NormalCallableSemanticPackageMode::Compatibility(_) => {
                ModuleDraftCollectorV1::with_brand(brand)
            }
        };
        callable_loop_root_scope.validate_collector(&collector)?;
        if let Some(owner) = static_result_publication_owner {
            collector.install_static_result_publication_owner(owner)?;
        }
        let installed_without_statements = matches!(
            &callable_mode,
            NormalCallableSemanticPackageMode::Installed(_)
        ) && !matches!(
            work.terminal,
            ProgramRootTerminalScheduleV1::ScriptRuntime(_)
        );
        let mut callable_mode = callable_mode;
        if let NormalCallableSemanticPackageMode::Installed(package_port) = &mut callable_mode {
            collector.install_object_definitions_from_package(
                package_port,
                &self.comp_ctx,
                brand,
            )?;
        }
        let mut direct_call_loans = match &mut callable_mode {
            NormalCallableSemanticPackageMode::Installed(package_port) => {
                package_port.take_direct_call_loans()
            }
            NormalCallableSemanticPackageMode::Compatibility(_) => None,
        };
        let result = {
            let mut module_port = ModuleLoweringPortV1::from_collector(&mut collector);
            let mut port = if matches!(
                &callable_mode,
                NormalCallableSemanticPackageMode::Installed(_)
            ) {
                RawInvocationChildPortV1::new_with_callable_loop_scope_and_direct_call_loan(
                    &mut module_port,
                    callable_loop_root_scope,
                    direct_call_loans.as_mut(),
                )
            } else {
                RawInvocationChildPortV1::new(&mut module_port)
            };
            match script_mode {
                NormalScriptRootLoweringMode::Complete(source) => {
                    let ledger = match &callable_mode {
                        NormalCallableSemanticPackageMode::Installed(package_port) => {
                            Some(package_port.ordinary_new_claim_ledger())
                        }
                        NormalCallableSemanticPackageMode::Compatibility(_) => None,
                    };
                    let tail = match work.terminal {
                        ProgramRootTerminalScheduleV1::ScriptRuntime(tail) => Some(tail),
                        _ => None,
                    };
                    let array_holders = match &callable_mode {
                        NormalCallableSemanticPackageMode::Installed(package_port) => {
                            declaration_facts.with_brand_catalog(|brands| {
                                source.source().array_holders_v1(package_port.ordinary_box_coverage(), brands)
                            })?
                        }
                        NormalCallableSemanticPackageMode::Compatibility(_) => Vec::new(),
                    };
                    let array_loans = match &callable_mode {
                        NormalCallableSemanticPackageMode::Installed(package_port) => Some((
                            package_port.owned_array_lifecycle_source_v1(),
                            package_port.named_array_emission_collector(),
                        )),
                        NormalCallableSemanticPackageMode::Compatibility(_) => None,
                    };
                    port.with_script_semantic_source_v1(
                        self,
                        source,
                        &array_holders,
                        array_loans,
                        ledger,
                        tail,
                        |builder, port| {
                            builder.lower_prepared_program_root_with_callable_mode_v1(
                                work,
                                snapshot,
                                expansion,
                                materialization,
                                runtime_inputs,
                                declaration_facts,
                                callable_mode,
                                port,
                                target_binding,
                            )
                        },
                    )
                }
                NormalScriptRootLoweringMode::Unavailable if installed_without_statements => {
                    // Installed App Main owns its exact Cataloged root scope
                    // in the body hook, and a declaration-only root has no
                    // body.  Do not wrap the whole lowering in a ScriptRoot
                    // lineage and let that compatibility context become the
                    // root witness.
                    self.lower_prepared_program_root_with_callable_mode_v1(
                        work,
                        snapshot,
                        expansion,
                        materialization,
                        runtime_inputs,
                        declaration_facts,
                        callable_mode,
                        &mut port,
                        target_binding,
                    )
                    .map(|value| (value, None))
                }
                NormalScriptRootLoweringMode::Unavailable => port
                    .with_source_transport_v1(
                        RawInvocationSourceTransportV1::script_root(()),
                        |port, ()| {
                            self.lower_prepared_program_root_with_callable_mode_v1(
                                work,
                                snapshot,
                                expansion,
                                materialization,
                                runtime_inputs,
                                declaration_facts,
                                callable_mode,
                                port,
                                target_binding,
                            )
                        },
                    )
                    .map(|value| (value, None)),
            }
        };
        let direct_call_loans_result = direct_call_loans.take().map(|loans| {
            loans
                .finish_empty()
                .map_err(|error| format!("[freeze:contract][direct-call/{error:?}]"))
        });
        let result = match (result, direct_call_loans_result) {
            (Err(error), _) => Err(error),
            (Ok(_), Some(Err(error))) => Err(error),
            (Ok(value), None | Some(Ok(()))) => Ok(value),
        }?;
        let target = self
            .current_module
            .as_mut()
            .ok_or_else(|| "[freeze:contract][mir/callable-collector/module-missing]".to_owned())?;
        let prepared = collector
            .prepare_normal_collector_drain(target, brand)
            .map_err(|rejected| {
                let error = rejected.error().to_string();
                rejected.discard();
                format!("[freeze:contract][mir/callable-collector/atomic-commit] {error}")
            })?;
        let construction = prepared.commit();
        Ok((result.0, construction, result.1))
    }

    /// A file with `main` gets the wrapper its root is lowered into. A
    /// component gets none, and leaves the wrapper's block number unused: a
    /// function is numbered the same whether or not its file has a `main`.
    fn open_program_root_v1(
        &mut self,
        terminal: &ProgramRootTerminalScheduleV1,
        entry_safepoint: bool,
    ) -> Result<(), String> {
        self.root_is_component = *terminal == ProgramRootTerminalScheduleV1::DeclarationOnly;
        if self.root_is_component {
            let _unused_entry_block = self.next_block_id();
            return Ok(());
        }
        self.open_module_main_wrapper(entry_safepoint)
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_prepared_program_root_with_callable_mode_v1(
        &mut self,
        work: PreparedProgramRootWorkPlanPartsV1,
        snapshot: &ASTNode,
        expansion: &VerifiedRawRootExpansionV1<'_>,
        materialization: &NormalEntryMaterializationSourceReceiptV1,
        runtime_inputs: &super::NormalRuntimeInputSnapshotV1,
        declaration_facts: PreparedNormalProgramDeclarationFactsV1,
        callable_mode: NormalCallableSemanticPackageMode<'_>,
        port: &mut RawInvocationChildPortV1<'_, '_>,
        target_binding: Option<PinnedTextCompileInvocationBindingRefV1<'_>>,
    ) -> Result<ProgramRootCompletionV1, String> {
        match callable_mode {
            NormalCallableSemanticPackageMode::Installed(package_port) => {
                let mut work = work;
                let constructor_manifest = work.constructor_demand_manifest.take();
                self.open_program_root_v1(&work.terminal, runtime_inputs.entry_safepoint_enabled())?;
                let mut loan = NormalCallableSemanticPackagePortAdapterV1::new(
                    port,
                    package_port,
                    target_binding,
                    constructor_manifest,
                )?;
                loan.open_covered_script_body_v1(self)?;
                let result = self.lower_prepared_program_root_with_callable_port_v1(
                    work,
                    snapshot,
                    expansion,
                    materialization,
                    runtime_inputs,
                    declaration_facts,
                    &mut loan,
                )?;
                loan.close_covered_script_body_v1(self, None)?;
                loan.complete()?;
                Ok(result)
            }
            NormalCallableSemanticPackageMode::Compatibility(raw_materialization) => {
                self.open_program_root_v1(&work.terminal, runtime_inputs.entry_safepoint_enabled())?;
                declaration_facts.install_into(&mut self.comp_ctx);
                self.prepare_program_root_static_lowering_state_v1(
                    snapshot,
                    expansion.is_app_mode(),
                )?;
                self.lower_prepared_program_root_with_raw_compatibility_port_v1(
                    work,
                    expansion,
                    raw_materialization,
                    runtime_inputs,
                    port,
                )
            }
        }
    }

    fn lower_prepared_program_root_with_raw_compatibility_port_v1(
        &mut self,
        work: PreparedProgramRootWorkPlanPartsV1,
        expansion: &VerifiedRawRootExpansionV1<'_>,
        materialization: Option<RawEntryMaterializationSourceReceiptV1>,
        _runtime_inputs: &super::NormalRuntimeInputSnapshotV1,
        port: &mut RawInvocationChildPortV1<'_, '_>,
    ) -> Result<ProgramRootCompletionV1, String> {
        let PreparedProgramRootWorkPlanPartsV1 {
            immediate,
            deferred_static,
            runtime,
            terminal,
            ..
        } = work;
        for immediate in immediate {
            immediate.lower_raw_compat_with_port_v1(self, port)?;
        }
        for deferred in deferred_static {
            deferred.lower_raw_compat_with_port_v1(self, port)?;
        }

        match (terminal, expansion, runtime) {
            (ProgramRootTerminalScheduleV1::DeclarationOnly, VerifiedRawRootExpansionV1::Script, _) => {
                Ok(ProgramRootCompletionV1::Component)
            }
            (
                ProgramRootTerminalScheduleV1::ScriptRuntime(tail),
                VerifiedRawRootExpansionV1::Script,
                PreparedProgramRootRuntimeWorkV1::RawCompatibility(statements),
            ) => port.with_phase2160_raw_compat_runtime_box_fate_v1(|scoped| {
                let value = scoped.lower_script_body_v1(
                    self,
                    statements.into_vec(),
                    tail.result_index(),
                )?;
                self.finish_script_result(tail, value)
            }),
            (
                ProgramRootTerminalScheduleV1::VerifiedAppMain,
                VerifiedRawRootExpansionV1::App(main),
                PreparedProgramRootRuntimeWorkV1::RawCompatibility(_),
            ) => {
                let receipt = materialization.ok_or_else(|| {
                    "[freeze:contract][mir/program-root-work-plan/raw-compat-materialization-missing]"
                        .to_owned()
                })?;
                let value = self
                    .build_verified_static_main_box_raw_compat_with_port_v1(port, main, receipt)
                    .map_err(|error| error.to_string())?;
                self.finish_app_main_result(value)
            }
            _ => Err(
                "[freeze:contract][mir/program-root-work-plan/raw-compat-terminal-drift]"
                    .to_owned(),
            ),
        }
    }

    pub(super) fn lower_prepared_program_root_with_callable_port_v1<Port>(
        &mut self,
        work: PreparedProgramRootWorkPlanPartsV1,
        snapshot: &ASTNode,
        expansion: &VerifiedRawRootExpansionV1<'_>,
        materialization: &NormalEntryMaterializationSourceReceiptV1,
        runtime_inputs: &super::NormalRuntimeInputSnapshotV1,
        declaration_facts: PreparedNormalProgramDeclarationFactsV1,
        callables: &mut Port,
    ) -> Result<ProgramRootCompletionV1, String>
    where
        Port: RootCallableCapturePortV1,
    {
        let work_plan_admission = match &work.runtime {
            PreparedProgramRootRuntimeWorkV1::RawCompatibility(_) => {
                ProgramRootWorkPlanAdmissionV1::RawCompatibility
            }
            PreparedProgramRootRuntimeWorkV1::SelectedNormal(_) => {
                ProgramRootWorkPlanAdmissionV1::SelectedNormal
            }
        };
        declaration_facts.install_into(&mut self.comp_ctx);
        self.prepare_program_root_static_lowering_state_v1(snapshot, expansion.is_app_mode())?;
        self.lower_program_root_work_plan_with_callable_port_v1(
            work,
            expansion,
            materialization,
            runtime_inputs,
            work_plan_admission,
            callables,
        )
    }

    fn prepare_program_root_static_lowering_state_v1(
        &mut self,
        snapshot: &ASTNode,
        is_app_mode: bool,
    ) -> Result<(), String> {
        if let Some(module) = self.current_module.as_mut() {
            PreparedNormalProgramStaticTableMetadataV1::prepare(snapshot, module)?.commit();
        }

        self.root_is_app_mode = Some(is_app_mode);
        Ok(())
    }

    fn lower_program_root_work_plan_with_callable_port_v1<Port>(
        &mut self,
        work: PreparedProgramRootWorkPlanPartsV1,
        expansion: &VerifiedRawRootExpansionV1<'_>,
        materialization: &NormalEntryMaterializationSourceReceiptV1,
        runtime_inputs: &super::NormalRuntimeInputSnapshotV1,
        work_plan_admission: ProgramRootWorkPlanAdmissionV1,
        callables: &mut Port,
    ) -> Result<ProgramRootCompletionV1, String>
    where
        Port: RootCallableCapturePortV1,
    {
        for immediate in work.immediate {
            immediate.lower_with_port_v1(self, callables)?;
        }
        for deferred in work.deferred_static {
            let (name, methods) = deferred.into_parts();
            ProgramDeferredStaticBoxLifecycleV1::new(name, methods)
                .lower_normal_with_port_v1(self, callables)?;
        }

        match (work.terminal, expansion) {
            (ProgramRootTerminalScheduleV1::DeclarationOnly, VerifiedRawRootExpansionV1::Script) => {
                Ok(ProgramRootCompletionV1::Component)
            }
            (
                ProgramRootTerminalScheduleV1::ScriptRuntime(tail),
                VerifiedRawRootExpansionV1::Script,
            ) => {
                let value = match (work_plan_admission, work.runtime) {
                    (
                        ProgramRootWorkPlanAdmissionV1::RawCompatibility,
                        PreparedProgramRootRuntimeWorkV1::RawCompatibility(statements),
                    ) => callables.lower_script_body_v1(
                        self,
                        statements.into_vec(),
                        tail.result_index(),
                    ),
                    (
                        ProgramRootWorkPlanAdmissionV1::SelectedNormal,
                        PreparedProgramRootRuntimeWorkV1::SelectedNormal(rows),
                    ) => drive_legacy_block_with_result_v1(
                        self,
                        &mut NormalScriptRuntimeBlockPortV1::new(rows, tail.result_index().is_some(), callables),
                        tail.result_index(),
                        legacy_block_value_v1,
                    ),
                    _ => Err(
                        "[freeze:contract][mir/program-root-work-plan/runtime-admission-drift]"
                            .to_owned(),
                    ),
                }?;
                self.finish_script_result(tail, value)
            }
            (
                ProgramRootTerminalScheduleV1::VerifiedAppMain,
                VerifiedRawRootExpansionV1::App(main),
            ) => {
                let value = self
                    .build_verified_static_main_box_with_port_v1(
                        callables,
                        main,
                        materialization,
                        runtime_inputs,
                    )
                    .map_err(|error| error.to_string())?;
                self.finish_app_main_result(value)
            }
            _ => Err("[freeze:contract][mir/program-root-work-plan/terminal-drift]".to_owned()),
        }
    }

    /// App Main is an ordinary method: a body which falls through returns
    /// Unit, never the value its last statement evaluated.  A declaration-only
    /// root ends the same way, with no body.
    fn finish_app_main_result(
        &mut self,
        lowered_value: Option<ValueId>,
    ) -> Result<ProgramRootCompletionV1, String> {
        // A join which every branch left by `return` is never reached.
        let falls_through = !self.is_current_block_terminated()
            && self
                .function_state
                .current_block
                .zip(self.function_state.current_function.as_ref())
                .is_some_and(|(block, function)| {
                    crate::mir::function::cfg::compute_reachable_blocks(function).contains(&block)
                });
        let value = if falls_through {
            Some(super::emission::constant::emit_void(self)?)
        } else {
            lowered_value
        };
        Ok(ProgramRootCompletionV1::WrapperBody(value))
    }

    fn finish_script_result(
        &mut self,
        tail: ScriptTailV1,
        lowered_value: Option<ValueId>,
    ) -> Result<ProgramRootCompletionV1, String> {
        let fallthrough = !self.is_current_block_terminated();
        let wrapper_value = if tail == ScriptTailV1::Statement && fallthrough {
            Some(super::emission::constant::emit_void(self)?)
        } else {
            lowered_value
        };
        Ok(ProgramRootCompletionV1::ScriptBody {
            wrapper_value,
            normal_tail: wrapper_value.filter(|_| fallthrough).map(|value| ScriptNormalTailV1 {
                selection: tail,
                value,
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mir::region::function_slot_registry::FunctionSlotRegistry;
    use crate::mir::{MirModule, MirType};

    fn seeded_builder() -> MirBuilder {
        let mut builder = MirBuilder::new();
        builder.current_module = Some(MirModule::new("deferred-static/0".to_owned()));
        builder
            .function_state
            .type_ctx
            .set_type(ValueId(41), MirType::Integer);
        builder.comp_ctx.current_slot_registry = Some(FunctionSlotRegistry::new());
        let mut prior = BoxCompilationContext::new();
        prior.variable_map.insert("outer".to_owned(), ValueId(42));
        builder.comp_ctx.compilation_context = Some(prior);
        builder
    }

    fn assert_outer_state(builder: &MirBuilder) {
        assert_eq!(
            builder
                .current_module
                .as_ref()
                .map(|module| module.name.as_str()),
            Some("deferred-static/0")
        );
        assert_eq!(
            builder.function_state.type_ctx.get_type(ValueId(41)),
            Some(&MirType::Integer)
        );
        assert!(builder.comp_ctx.current_slot_registry.is_some());
        assert_eq!(
            builder
                .comp_ctx
                .compilation_context
                .as_ref()
                .and_then(|context| context.variable_map.get("outer")),
            Some(&ValueId(42))
        );
    }

    #[test]
    fn deferred_static_context_scope_restores_prior_context_after_success() {
        let mut builder = seeded_builder();
        ProgramDeferredStaticCompilationContextScopeV1::open(&mut builder).run(|builder| {
            assert!(builder
                .comp_ctx
                .compilation_context
                .as_ref()
                .is_some_and(BoxCompilationContext::is_empty));
        });
        assert_outer_state(&builder);
    }

    #[test]
    fn deferred_static_context_scope_restores_prior_context_after_error() {
        let mut builder = seeded_builder();
        let error = ProgramDeferredStaticCompilationContextScopeV1::open(&mut builder)
            .run(|_| Err::<(), _>("selected static method failure".to_owned()));
        assert_eq!(error, Err("selected static method failure".to_owned()));
        assert_outer_state(&builder);
    }

    #[test]
    fn deferred_static_context_scope_restores_prior_context_after_unwind() {
        let mut builder = seeded_builder();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            ProgramDeferredStaticCompilationContextScopeV1::open(&mut builder)
                .run(|_| panic!("injected deferred-static panic"));
        }));
        assert!(result.is_err());
        assert_outer_state(&builder);
    }
}
