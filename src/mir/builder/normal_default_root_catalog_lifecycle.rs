//! Selected normal/default root and callable-catalog lifecycle.
//!
//! This owner consumes one isolated Builder session and preserves the legacy
//! root ordering without exposing mutable Builder access to the compiler.

use super::callable_declaration_catalog::VerifiedSameModuleCallableDeclarationCatalogV1;
use super::main_expansion::VerifiedRawRootExpansionV1;
use super::normal_callable_semantic_lowering_state::construction::RetainedConstructionDrafts;
use super::normal_default_program_root::{
    NormalDefaultProgramRootConsumptionV1, PreparedNormalDefaultProgramRootV1,
    RejectedNormalDefaultRootOwnerV1,
};
use super::normal_default_root_catalog_post_install::finish_normal_default_root_after_pre_effect_bind;
use super::normal_script_direct_static_lookup::ScriptDirectStaticCallLookupIssuerV1;
use super::normal_script_neutral_window::PreparedCanonicalScriptNeutralProgramWindowV1;
use super::normal_script_pre_effect_source_observation::{
    issue_into_c_transport, CanonicalScriptCBoundSourceV1,
    NormalScriptPreEffectSourceObservationIssuerV1,
};
use super::program_declaration_facts::PreparedNormalProgramDeclarationFactsV1;
use super::program_root_lowering::NormalCallableSemanticPackageMode;
use super::program_root_work_plan::{
    PreparedProgramRootWorkPlanV1, ProgramRootKindV1, ProgramRootWorkPlanAdmissionV1,
};
use super::raw_source_projection::OwnedRawRootProjectionV1;
use super::{
    AdmittedNormalRootExecutionModeV1, CallableMainMaterializationPolicyV1, MirModule,
    ModuleBuilderInvocationSessionV1, NormalEntryMaterializationSourceReceiptV1,
    NormalRuntimeInputSnapshotV1, RawEntryMaterializationSourceReceiptV1,
};
use super::{BuilderInstallConsumerV1, BuilderPrivateCallableLoweringScopeV1};
use crate::ast::ASTNode;
use crate::mir::normal_callable_semantic_package::{
    issue_normal_callable_semantic_package_for_artifact_v1, OrdinaryNewClaimLedgerV1,
    PackagePhysicalSelectionV1,
};
use crate::mir::resolved_semantics::FunctionSemanticResolverSessionV1;
use crate::mir::source_call_target::VerifiedStaticImportAliasViewV1;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::mir) enum NormalDefaultRootCatalogLifecycleStageV1 {
    RootExpansion,
    PrepareModule,
    CatalogSeal,
    CallableSemanticSeal,
    ScriptSemanticSeal,
    CatalogInstall,
    RootLower,
    FinalizeModule,
}

#[derive(Debug, PartialEq, Eq)]
pub(in crate::mir) enum NormalDefaultRootCatalogLifecycleErrorV1 {
    RootExpansion(Box<str>),
    PrepareModule(Box<str>),
    CatalogSeal(Box<str>),
    CallableSemanticSeal(Box<str>),
    ScriptSemanticSeal(Box<str>),
    CatalogInstall(Box<str>),
    RootLower(Box<str>),
    FinalizeModule(Box<str>),
}

impl NormalDefaultRootCatalogLifecycleErrorV1 {
    pub(in crate::mir) const fn stage(&self) -> NormalDefaultRootCatalogLifecycleStageV1 {
        match self {
            Self::RootExpansion(_) => NormalDefaultRootCatalogLifecycleStageV1::RootExpansion,
            Self::PrepareModule(_) => NormalDefaultRootCatalogLifecycleStageV1::PrepareModule,
            Self::CatalogSeal(_) => NormalDefaultRootCatalogLifecycleStageV1::CatalogSeal,
            Self::CallableSemanticSeal(_) => {
                NormalDefaultRootCatalogLifecycleStageV1::CallableSemanticSeal
            }
            Self::ScriptSemanticSeal(_) => {
                NormalDefaultRootCatalogLifecycleStageV1::ScriptSemanticSeal
            }
            Self::CatalogInstall(_) => NormalDefaultRootCatalogLifecycleStageV1::CatalogInstall,
            Self::RootLower(_) => NormalDefaultRootCatalogLifecycleStageV1::RootLower,
            Self::FinalizeModule(_) => NormalDefaultRootCatalogLifecycleStageV1::FinalizeModule,
        }
    }

    fn message(&self) -> &str {
        match self {
            Self::RootExpansion(message)
            | Self::PrepareModule(message)
            | Self::CatalogSeal(message)
            | Self::CallableSemanticSeal(message)
            | Self::ScriptSemanticSeal(message)
            | Self::CatalogInstall(message)
            | Self::RootLower(message)
            | Self::FinalizeModule(message) => message,
        }
    }
}

impl std::fmt::Display for NormalDefaultRootCatalogLifecycleErrorV1 {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.message())
    }
}

impl std::error::Error for NormalDefaultRootCatalogLifecycleErrorV1 {}

#[derive(Debug)]
pub(in crate::mir) struct CompletedNormalDefaultRootCatalogLifecycleV1 {
    session: ModuleBuilderInvocationSessionV1,
    module: MirModule,
    root_validation: final_validation::RootValidation,
    /// The file declares only: it has no `main` and the module no entry.
    component: bool,
    construction: RetainedConstructionDrafts,
    callables: Option<
        crate::mir::normal_callable_semantic_package::VerifiedCallableResultContractCohortV1,
    >,
}

#[path = "normal_default_root_final_validation.rs"]
pub(super) mod final_validation;

#[derive(Debug)]
pub(in crate::mir) struct RejectedNormalDefaultRootCatalogLifecycleV1 {
    session: ModuleBuilderInvocationSessionV1,
    _source: Option<RejectedNormalDefaultRootOwnerV1>,
    error: NormalDefaultRootCatalogLifecycleErrorV1,
}

impl RejectedNormalDefaultRootCatalogLifecycleV1 {
    pub(in crate::mir) fn stage(&self) -> NormalDefaultRootCatalogLifecycleStageV1 {
        self.error.stage()
    }

    pub(in crate::mir) fn error(&self) -> &NormalDefaultRootCatalogLifecycleErrorV1 {
        &self.error
    }

    pub(in crate::mir) fn discard(self) {
        let Self {
            session,
            _source,
            error,
        } = self;
        if let Some(source) = _source {
            source.discard_at_named_lifecycle_terminal();
        }
        drop((session, error));
    }
}

impl ModuleBuilderInvocationSessionV1 {
    #[cfg(test)]
    pub(in crate::mir) fn complete_normal_default_program_root_catalog_lifecycle(
        self,
        source: PreparedNormalDefaultProgramRootV1,
        materialization_policy: CallableMainMaterializationPolicyV1,
        runtime_inputs: NormalRuntimeInputSnapshotV1,
    ) -> Result<
        CompletedNormalDefaultRootCatalogLifecycleV1,
        RejectedNormalDefaultRootCatalogLifecycleV1,
    > {
        self.complete_normal_default_program_root_catalog_lifecycle_with_target(
            source,
            materialization_policy,
            runtime_inputs,
            None,
            PackagePhysicalSelectionV1::AllSource,
        )
    }

    pub(in crate::mir) fn complete_normal_default_program_root_catalog_lifecycle_with_target(
        mut self,
        source: PreparedNormalDefaultProgramRootV1,
        materialization_policy: CallableMainMaterializationPolicyV1,
        runtime_inputs: NormalRuntimeInputSnapshotV1,
        target_capability: Option<
            crate::mir::compiler::target_capability::PinnedTextCompileTargetCapabilityV1,
        >,
        physical_selection: PackagePhysicalSelectionV1,
    ) -> Result<
        CompletedNormalDefaultRootCatalogLifecycleV1,
        RejectedNormalDefaultRootCatalogLifecycleV1,
    > {
        let (mut callable_source, compatibility_source, preflight_is_app_mode) = match source
            .consume_source_backed_root_once()
        {
            NormalDefaultProgramRootConsumptionV1::SourceBacked(consumption) => match consumption {
                Ok(source) => {
                    let is_app = source.mode() == AdmittedNormalRootExecutionModeV1::App;
                    (Some(source.into_consumed_source()), None, is_app)
                }
                Err(rejected) => {
                    let error = rejected
                        .static_box_construction_error(self.config().using_import_boxes())
                        .map(|error| {
                            NormalDefaultRootCatalogLifecycleErrorV1::CallableSemanticSeal(
                                error.into(),
                            )
                        })
                        .unwrap_or_else(|| {
                            NormalDefaultRootCatalogLifecycleErrorV1::RootExpansion(
                                format!("[mir/normal-root/consume] {:?}", rejected.error()).into(),
                            )
                        });
                    return Err(RejectedNormalDefaultRootCatalogLifecycleV1 {
                        session: self,
                        _source: Some(RejectedNormalDefaultRootOwnerV1::RootExecution(rejected)),
                        error,
                    });
                }
            },
            NormalDefaultProgramRootConsumptionV1::Compatibility(compatibility) => {
                let compatibility = RejectedNormalDefaultRootOwnerV1::Compatibility(compatibility);
                let expansion =
                    match VerifiedRawRootExpansionV1::from_program(compatibility.source_ast()) {
                        Ok(expansion) => expansion,
                        Err(error) => {
                            return Err(RejectedNormalDefaultRootCatalogLifecycleV1 {
                                session: self,
                                _source: Some(compatibility),
                                error: NormalDefaultRootCatalogLifecycleErrorV1::RootExpansion(
                                    format!(
                                        "[mir/main-expansion/compatibility-preflight] {error:?}"
                                    )
                                    .into(),
                                ),
                            })
                        }
                    };
                let is_app = expansion.is_app_mode();
                drop(expansion);
                (None, Some(compatibility), is_app)
            }
        };

        let source_ast = callable_source
            .as_ref()
            .map(|source| source.source().ast())
            .or_else(|| {
                compatibility_source
                    .as_ref()
                    .map(|source| source.source_ast())
            })
            .expect("one normal/default source route remains owned");
        let declaration_facts = match PreparedNormalProgramDeclarationFactsV1::collect(source_ast) {
            Ok(facts) => facts,
            Err(error) => {
                return Err(RejectedNormalDefaultRootCatalogLifecycleV1 {
                    session: self,
                    _source: compatibility_source,
                    error: NormalDefaultRootCatalogLifecycleErrorV1::CatalogSeal(
                        error.to_string().into(),
                    ),
                })
            }
        };

        let top_level = if self.config().repl_mode() {
            Ok(())
        } else {
            crate::mir::builder::program_declaration_facts::reject_top_level_statement(source_ast)
        };
        if let Err(error) = top_level.and_then(|()| {
            declaration_facts
                .reject_static_box_construction(source_ast, self.config().using_import_boxes())
        }) {
            return Err(RejectedNormalDefaultRootCatalogLifecycleV1 {
                session: self,
                _source: compatibility_source,
                error: NormalDefaultRootCatalogLifecycleErrorV1::CallableSemanticSeal(error.into()),
            });
        }

        let root_kind = ProgramRootKindV1::of(source_ast, preflight_is_app_mode);

        let mut resolver = match FunctionSemanticResolverSessionV1::new(0) {
            Ok(resolver) => resolver,
            Err(error) => {
                return Err(RejectedNormalDefaultRootCatalogLifecycleV1 {
                    session: self,
                    _source: compatibility_source,
                    error: NormalDefaultRootCatalogLifecycleErrorV1::CallableSemanticSeal(
                        format!("[mir/callable-semantic/owner] {error:?}").into(),
                    ),
                })
            }
        };
        if !self.config().repl_mode() {
            resolver.require_explicit_file_calls();
        }
        let import_rows = self
            .config()
            .using_import_boxes()
            .iter()
            .map(|(alias, owner)| (alias.clone(), owner.clone()))
            .collect::<Vec<_>>();
        let mut semantic_package = match callable_source.take() {
            Some(callable) => {
                let package = match declaration_facts.with_brand_catalog(|catalog| {
                    issue_normal_callable_semantic_package_for_artifact_v1(
                        &mut resolver,
                        callable,
                        Some(catalog),
                        self.config().generic_loop_facts_policy_v1(),
                        &import_rows,
                        physical_selection,
                        runtime_inputs.direct_object_selectors(),
                    )
                }) {
                    Ok(package) => package,
                    Err(error) => {
                        return Err(RejectedNormalDefaultRootCatalogLifecycleV1 {
                            session: self,
                            _source: None,
                            error: NormalDefaultRootCatalogLifecycleErrorV1::CallableSemanticSeal(
                                error.table_diagnostic().unwrap_or_else(||
                                    format!("[mir/callable-semantic-package/issue] {error:?}")
                                ).into(),
                            ),
                        })
                    }
                };
                Some(package)
            }
            None => None,
        };
        let source_backed_root_execution = match semantic_package.as_mut() {
            Some(package) => {
                let root = match package.take_root_execution() {
                    Ok(root) => root,
                    Err(()) => {
                        return Err(RejectedNormalDefaultRootCatalogLifecycleV1 {
                            session: self,
                            _source: None,
                            error: NormalDefaultRootCatalogLifecycleErrorV1::RootExpansion(
                                "[mir/normal-root/pre-effect-projection] already consumed".into(),
                            ),
                        })
                    }
                };
                if root.is_app_mode() != preflight_is_app_mode {
                    return Err(RejectedNormalDefaultRootCatalogLifecycleV1 {
                        session: self,
                        _source: None,
                        error: NormalDefaultRootCatalogLifecycleErrorV1::RootExpansion(
                            "[mir/normal-root/pre-effect-projection] admitted mode drift".into(),
                        ),
                    });
                }
                Some(root)
            }
            None => None,
        };
        let mut neutral_window = match semantic_package.as_ref() {
            None => None,
            Some(package) => match PreparedCanonicalScriptNeutralProgramWindowV1::issue(package) {
                Ok(window) => Some(window),
                Err(error) => {
                    return Err(RejectedNormalDefaultRootCatalogLifecycleV1 {
                        session: self,
                        _source: None,
                        error: NormalDefaultRootCatalogLifecycleErrorV1::ScriptSemanticSeal(
                            format!("[mir/script-neutral-window/issue] {error:?}").into(),
                        ),
                    })
                }
            },
        };
        let has_statements = root_kind == ProgramRootKindV1::Statements;
        let lookup_window = if has_statements {
            neutral_window.as_ref()
        } else {
            None
        };
        let (mut script_lookup, mut preflight_static_result_publication_owner, main_relation) =
            match semantic_package.as_ref() {
                None => (None, None, None),
                Some(package) => {
                    let imports = match VerifiedStaticImportAliasViewV1::seal(
                        package.declaration_catalog(),
                        import_rows.iter().cloned(),
                    ) {
                        Ok(imports) => imports,
                        Err(error) => {
                            return Err(RejectedNormalDefaultRootCatalogLifecycleV1 {
                                session: self,
                                _source: None,
                                error: NormalDefaultRootCatalogLifecycleErrorV1::ScriptSemanticSeal(
                                    format!("[mir/import-view/issue] {error:?}").into(),
                                ),
                            })
                        }
                    };
                    let main_relation = if preflight_is_app_mode {
                        match package.issue_app_main_qualified_receiver_catalog_relation(&imports) {
                            Ok(relation) => relation,
                            Err(error) => {
                                return Err(RejectedNormalDefaultRootCatalogLifecycleV1 {
                                    session: self,
                                    _source: None,
                                    error:
                                        NormalDefaultRootCatalogLifecycleErrorV1::ScriptSemanticSeal(
                                            format!("[mir/main-import-view/issue] {error}").into(),
                                        ),
                                })
                            }
                        }
                    } else {
                        None
                    };
                    let lookup = declaration_facts.with_brand_catalog(|brands| {
                        ScriptDirectStaticCallLookupIssuerV1::issue(
                            package,
                            lookup_window,
                            &imports,
                            resolver.requires_explicit_file_calls().then_some(brands),
                        )
                    });
                    match lookup {
                        Ok((lookup, publication_owner)) => {
                            (lookup, Some(publication_owner), main_relation)
                        }
                        Err(error) => {
                            return Err(RejectedNormalDefaultRootCatalogLifecycleV1 {
                                session: self,
                                _source: None,
                                error: NormalDefaultRootCatalogLifecycleErrorV1::ScriptSemanticSeal(
                                    error.table_diagnostic().unwrap_or_else(|| {
                                        format!("[mir/script-static-lookup/preflight] {error:?}")
                                    }).into(),
                                ),
                            })
                        }
                    }
                }
            };
        if let (Some(package), Some(relation)) = (semantic_package.as_mut(), main_relation) {
            if let Err(error) = package.retain_app_main_qualified_receiver_catalog(relation) {
                return Err(RejectedNormalDefaultRootCatalogLifecycleV1 {
                    session: self,
                    _source: None,
                    error: NormalDefaultRootCatalogLifecycleErrorV1::ScriptSemanticSeal(
                        format!("[mir/main-import-view/retain] {error}").into(),
                    ),
                });
            }
        }
        let (mut pre_effect_script_source, constructor_source_cohort) = match (
            semantic_package.as_ref(),
            neutral_window.take(),
        ) {
            (Some(package), Some(window)) => {
                let (source_window, post_install) = window.split_for_pre_effect();
                let (_instance_transfers, constructor_source_cohort) = post_install.into_parts();
                let observation = if !has_statements {
                    None
                } else {
                    let Some(lookup) = script_lookup.take() else {
                        return Err(RejectedNormalDefaultRootCatalogLifecycleV1 {
                            session: self,
                            _source: None,
                            error: NormalDefaultRootCatalogLifecycleErrorV1::ScriptSemanticSeal(
                                "[mir/script-pre-effect/source] missing selected-normal lookup"
                                    .into(),
                            ),
                        });
                    };
                    match NormalScriptPreEffectSourceObservationIssuerV1::issue(
                        package,
                        source_window,
                        lookup,
                        &declaration_facts,
                        &mut resolver,
                    ) {
                        Ok(observation) => match issue_into_c_transport(observation) {
                            Ok(transport) => Some(transport),
                            Err(error) => {
                                return Err(RejectedNormalDefaultRootCatalogLifecycleV1 {
                                    session: self,
                                    _source: None,
                                    error:
                                        NormalDefaultRootCatalogLifecycleErrorV1::ScriptSemanticSeal(
                                            format!("[mir/script-a/capability] {error:?}").into(),
                                        ),
                                })
                            }
                        },
                        Err(error) => {
                            return Err(RejectedNormalDefaultRootCatalogLifecycleV1 {
                                session: self,
                                _source: None,
                                error: NormalDefaultRootCatalogLifecycleErrorV1::ScriptSemanticSeal(
                                    format!("[mir/script-pre-effect/source] {error:?}").into(),
                                ),
                            })
                        }
                    }
                };
                (observation, Some(constructor_source_cohort))
            }
            (None, None) => (None, None),
            _ => {
                return Err(RejectedNormalDefaultRootCatalogLifecycleV1 {
                    session: self,
                    _source: None,
                    error: NormalDefaultRootCatalogLifecycleErrorV1::ScriptSemanticSeal(
                        "[mir/script-pre-effect/source] incomplete selected-normal source inputs"
                            .into(),
                    ),
                })
            }
        };
        if let Err(error) = self.install_pinned_text_target_capability(target_capability) {
            return Err(RejectedNormalDefaultRootCatalogLifecycleV1 {
                session: self,
                _source: None,
                error: NormalDefaultRootCatalogLifecycleErrorV1::RootLower(
                    format!("[freeze:contract][pinned-text/invocation-binding] {error:?}").into(),
                ),
            });
        }
        let brand = self.brand();
        let result = self
            .with_builder_and_pinned_text_invocation_binding_and_callable_loop_scope(
                |builder, binding, callable_loop_root_scope| {
            (|| {
                builder
                    .prepare_normal_default_module()
                    .map_err(|error| {
                        NormalDefaultRootCatalogLifecycleErrorV1::PrepareModule(error.into())
                    })?;

                let mut installed_package: Option<BuilderPrivateCallableLoweringScopeV1> =
                    match semantic_package.take() {
                        Some(package) => Some(
                            package.with_normal_callable_install_once(
                                &mut builder.comp_ctx,
                                BuilderInstallConsumerV1::new(),
                            )
                                .map_err(|error| {
                                    NormalDefaultRootCatalogLifecycleErrorV1::CatalogInstall(
                                        format!(
                                            "[mir/callable-semantic-package/install] {error:?}"
                                        )
                                        .into(),
                                    )
                                })
                                ?.into_lowering_scope(),
                        ),
                        None => {
                            let source = compatibility_source.as_ref().ok_or_else(|| {
                                NormalDefaultRootCatalogLifecycleErrorV1::CatalogSeal(
                                    "[mir/callable-catalog/source] compatibility source missing"
                                        .into(),
                                )
                            })?;
                            let catalog = VerifiedSameModuleCallableDeclarationCatalogV1::seal_root(
                                source.source_ast(),
                            )
                        .map_err(|error| {
                            NormalDefaultRootCatalogLifecycleErrorV1::CatalogSeal(
                                format!("[mir/callable-catalog/seal] {error:?}").into(),
                            )
                        })?;
                            builder
                                .comp_ctx
                                .install_callable_declaration_catalog(catalog)
                                .map_err(|error| {
                                    NormalDefaultRootCatalogLifecycleErrorV1::CatalogInstall(
                                        error.to_string().into(),
                                    )
                                })?;
                            None
                        }
                    };
                let (script_root_for_work, mut pre_effect_script_observation) =
                    match pre_effect_script_source.take() {
                        Some(observation) => {
                            let (root, observation) = observation.split_for_work_plan();
                            (Some(root), Some(observation))
                        }
                        None => (None, None),
                    };
                let lower_with_expansion =
                    |source_ast: &ASTNode,
                     expansion: VerifiedRawRootExpansionV1<'_>,
                     callable_mode: Option<NormalCallableSemanticPackageMode<'_>>,
                     script_source: Option<CanonicalScriptCBoundSourceV1<'_>>| {
                        let has_installed_package = callable_mode.is_some();
                        let receipt = NormalEntryMaterializationSourceReceiptV1::seal(
                            &expansion,
                            materialization_policy,
                        );
                        let raw_materialization = if !has_installed_package {
                            let projection = OwnedRawRootProjectionV1::from_verified(
                                source_ast,
                                &expansion,
                            )
                            .map_err(|error| {
                                NormalDefaultRootCatalogLifecycleErrorV1::RootExpansion(
                                    format!("[mir/raw-root/projection] {error:?}").into(),
                                )
                            })?;
                            RawEntryMaterializationSourceReceiptV1::seal(
                                &projection,
                                materialization_policy,
                            )
                        } else {
                            None
                        };
                        let lowering_statements = match source_ast.clone() {
                            ASTNode::Program { statements, .. } => statements,
                            _ => unreachable!("root expansion retained a Program"),
                        };
                        let declarations = builder
                            .comp_ctx
                            .callable_declaration_catalog()
                            .map_err(|error| {
                                NormalDefaultRootCatalogLifecycleErrorV1::CallableSemanticSeal(
                                    format!("[mir/static-result-owner/catalog] {error}").into(),
                                )
                            })?;
                        let (work_plan_admission, selected_callable_sources, constructor_sources,
                            script_root) = match has_installed_package {
                            true => (
                                ProgramRootWorkPlanAdmissionV1::SelectedNormal,
                                Some(declarations.selected_source_inventory()),
                                constructor_source_cohort.as_ref(),
                                script_root_for_work,
                            ),
                            false => (
                                ProgramRootWorkPlanAdmissionV1::RawCompatibility,
                                None,
                                None,
                                None,
                            ),
                        };
                        let (script_root_admission, script_tail) = script_root.unzip();
                        let work = PreparedProgramRootWorkPlanV1::prepare_with_script_root_admission_and_constructor_sources(
                            lowering_statements,
                            root_kind,
                            work_plan_admission,
                            selected_callable_sources,
                            constructor_sources,
                            script_root_admission,
                            script_tail,
                        )
                        .map_err(|error| {
                            NormalDefaultRootCatalogLifecycleErrorV1::RootLower(error.into())
                        })?
                        .into_parts();
                        if has_installed_package != script_source.is_some() && has_statements {
                            return Err(NormalDefaultRootCatalogLifecycleErrorV1::ScriptSemanticSeal(
                                "[mir/script-pre-effect/rebind] source package/observation mismatch"
                                    .into(),
                            ));
                        }
                        finish_normal_default_root_after_pre_effect_bind(
                                builder,
                                work,
                                source_ast,
                                &expansion,
                                &receipt,
                                &runtime_inputs,
                                brand,
                                declaration_facts,
                                callable_mode.unwrap_or_else(|| {
                                    NormalCallableSemanticPackageMode::Compatibility(
                                        raw_materialization,
                                    )
                                }),
                                script_source,
                                &mut preflight_static_result_publication_owner,
                                &import_rows,
                                binding,
                                callable_loop_root_scope,
                            )
                };
                let (module, root_validation, construction) = match installed_package.as_mut() {
                    Some(package) => package.with_lowering_once_and_program_source_loan(|package_port, loan| {
                        source_backed_root_execution
                            .expect("source-backed package retained its pre-effect root projection")
                            .consume_lowering_view_once(|expansion| {
                                match pre_effect_script_observation.take() {
                                    Some(observation) => observation
                                        .bind_source_loan(loan, |source| {
                                            let source_ast = source.source_ast();
                                            lower_with_expansion(
                                                source_ast,
                                                expansion,
                                                Some(NormalCallableSemanticPackageMode::Installed(
                                                    package_port,
                                                )),
                                                Some(source),
                                            )
                                        })
                                        .map_err(|error| {
                                            NormalDefaultRootCatalogLifecycleErrorV1::ScriptSemanticSeal(
                                                format!("[mir/script-pre-effect/rebind] {error:?}")
                                                    .into(),
                                            )
                                        })
                                        .and_then(|result| result),
                                    None => lower_with_expansion(
                                        loan.program(),
                                        expansion,
                                        Some(NormalCallableSemanticPackageMode::Installed(
                                            package_port,
                                        )),
                                        None,
                                    ),
                                }
                            })
                    })
                    .map_err(|error| {
                        NormalDefaultRootCatalogLifecycleErrorV1::RootExpansion(
                            format!("[mir/main-expansion/source-loan] {error:?}").into(),
                        )
                    })
                    .and_then(|result| result),
                    None => {
                        let source_ast = compatibility_source
                            .as_ref()
                            .expect("compatibility branch retained its source")
                            .source_ast();
                        let expansion = VerifiedRawRootExpansionV1::from_program(source_ast)
                            .map_err(|error| {
                                NormalDefaultRootCatalogLifecycleErrorV1::RootExpansion(
                                    format!("[mir/main-expansion/compatibility-retained] {error:?}")
                                        .into(),
                                )
                            })?;
                        if expansion.is_app_mode() != preflight_is_app_mode {
                            return Err(
                                NormalDefaultRootCatalogLifecycleErrorV1::RootExpansion(
                                    "[mir/main-expansion/compatibility-retained] disposition drift"
                                        .into(),
                                ),
                            );
                        }
                        lower_with_expansion(source_ast, expansion, None, None)
                    }
                }?;
                let callables = installed_package.map(|package| package.finish())
                    .transpose().map_err(|error| {
                        NormalDefaultRootCatalogLifecycleErrorV1::RootLower(
                            format!("[mir/callable-semantic-package/finish] {error:?}").into())
                    })?;
                Ok((module, root_validation, construction, callables))
            })()
                },
            );

        match result {
            Ok((module, root_validation, construction, callables)) => {
                if let Some(source) = compatibility_source {
                    source.discard_at_named_lifecycle_terminal();
                }
                Ok(CompletedNormalDefaultRootCatalogLifecycleV1 {
                    session: self,
                    module,
                    root_validation,
                    component: root_kind == ProgramRootKindV1::DeclarationOnly,
                    construction,
                    callables,
                })
            }
            Err(error) => Err(RejectedNormalDefaultRootCatalogLifecycleV1 {
                session: self,
                _source: compatibility_source,
                error,
            }),
        }
    }
}

#[cfg(test)]
#[path = "normal_default_root_catalog_loop_scope_tests.rs"]
mod loop_scope_tests;
#[cfg(test)]
#[path = "normal_default_root_catalog_map_consumer_tests.rs"]
mod map_consumer_tests;
#[cfg(test)]
#[path = "normal_default_root_catalog_lifecycle_tests.rs"]
mod normal_default_root_catalog_lifecycle_tests;
#[cfg(test)]
#[path = "normal_default_root_catalog_result_new_tests.rs"]
mod normal_default_root_catalog_result_new_tests;
#[cfg(test)]
#[path = "normal_default_root_catalog_scalar_expression_tests.rs"]
mod scalar_expression_tests;

#[cfg(test)]
#[path = "normal_default_root_catalog_main_selection_tests.rs"]
mod normal_default_root_catalog_main_selection_tests;
#[cfg(test)]
#[path = "normal_default_root_catalog_merged_route_tests.rs"]
mod normal_default_root_catalog_merged_route_tests;
#[cfg(test)]
#[path = "normal_default_root_catalog_root_source_handoff_tests.rs"]
mod root_source_handoff_tests;
