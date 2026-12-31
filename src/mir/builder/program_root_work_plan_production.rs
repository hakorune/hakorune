//! Production work-plan transport for the selected normal root.
//!
//! The source window is issued before this module.  This module only carries
//! that existing admission into the work plan and performs the old root
//! statement classification; it does not issue Script semantic rows.

use super::super::callable_declaration_catalog::VerifiedSelectedNormalCallableSourceInventoryV1;
use super::super::normal_instance_constructor_admission::{
    InstanceConstructorDemandManifestBuilderV1, VerifiedInstanceConstructorPhysicalSourceCohortV1,
};
use super::super::normal_script_root_demand_window::PreparedScriptRootAdmissionV1;
use super::{
    classify_statement, collect_constructor_demand_expectations, issue_manifest_for_disposition,
    refuse_declaration_only_boxes, PreparedProgramRootRuntimeWorkV1,
    PreparedProgramRootWorkPlanSealV1, PreparedProgramRootWorkPlanV1, ProgramRootKindV1,
    ProgramRootStatementDispositionV1, ProgramRootTerminalScheduleV1,
    ProgramRootWorkPlanAdmissionV1, ScriptTailV1,
};
use crate::ast::ASTNode;

impl PreparedProgramRootWorkPlanV1 {
    pub(in crate::mir::builder) fn prepare_with_script_root_admission_and_constructor_sources(
        statements: Vec<ASTNode>,
        root_kind: ProgramRootKindV1,
        work_plan_admission: ProgramRootWorkPlanAdmissionV1,
        selected_callable_sources: Option<&VerifiedSelectedNormalCallableSourceInventoryV1>,
        constructor_source_cohort: Option<&VerifiedInstanceConstructorPhysicalSourceCohortV1>,
        script_root_admission: Option<PreparedScriptRootAdmissionV1>,
        sealed_script_tail: Option<ScriptTailV1>,
    ) -> Result<Self, String> {
        assert_eq!(
            selected_callable_sources.is_some(),
            work_plan_admission == ProgramRootWorkPlanAdmissionV1::SelectedNormal,
            "selected callable inventory must match work-plan admission",
        );
        let has_statements = root_kind == ProgramRootKindV1::Statements;
        match (
            work_plan_admission,
            has_statements,
            script_root_admission.is_some(),
        ) {
            (ProgramRootWorkPlanAdmissionV1::RawCompatibility, _, false)
            | (ProgramRootWorkPlanAdmissionV1::SelectedNormal, false, false)
            | (ProgramRootWorkPlanAdmissionV1::SelectedNormal, true, true) => {}
            _ => {
                return Err(
                    "[freeze:contract][mir/script-neutral-window/work-plan-edge]".to_owned(),
                )
            }
        }
        if work_plan_admission == ProgramRootWorkPlanAdmissionV1::SelectedNormal {
            let cohort = constructor_source_cohort.ok_or_else(|| {
                "[freeze:contract][mir/instance-constructor-source/cohort-missing]".to_owned()
            })?;
            cohort.validate_program(&statements)?;
        }
        // A selected Script's tail is sealed with its source. Raw compatibility
        // has no source seal, so its tail is read here.
        let script_tail = match (has_statements, work_plan_admission) {
            (false, _) => None,
            (true, ProgramRootWorkPlanAdmissionV1::RawCompatibility) => {
                Some(ScriptTailV1::of_source(&statements))
            }
            (true, ProgramRootWorkPlanAdmissionV1::SelectedNormal) => {
                Some(sealed_script_tail.ok_or_else(|| {
                    "[freeze:contract][mir/program-root-work-plan/tail-missing]".to_owned()
                })?)
            }
        };
        let mut immediate = Vec::new();
        let mut deferred_static = Vec::new();
        let mut runtime_statements = Vec::new();
        let mut demand_manifest = InstanceConstructorDemandManifestBuilderV1::default();
        for (statement_index, statement) in statements.into_iter().enumerate() {
            let disposition = classify_statement(
                statement,
                root_kind,
                statement_index,
                work_plan_admission,
                constructor_source_cohort,
            );
            if work_plan_admission == ProgramRootWorkPlanAdmissionV1::SelectedNormal {
                issue_manifest_for_disposition(&mut demand_manifest, &disposition)?;
            }
            match disposition {
                ProgramRootStatementDispositionV1::ImmediateAndRuntime { work, runtime } => {
                    immediate.push(work);
                    runtime_statements.push(runtime);
                }
                ProgramRootStatementDispositionV1::ImmediateOnly(work) => {
                    immediate.push(work);
                }
                ProgramRootStatementDispositionV1::DeferredAndRuntime { work, runtime } => {
                    runtime_statements.push(runtime);
                    deferred_static.push(work);
                }
                ProgramRootStatementDispositionV1::RuntimeOnly(statement) => {
                    runtime_statements.push(statement)
                }
            }
        }
        let terminal = match script_tail {
            Some(tail) => ProgramRootTerminalScheduleV1::script_runtime(tail, &runtime_statements)?,
            None if root_kind == ProgramRootKindV1::DeclarationOnly => {
                refuse_declaration_only_boxes(&runtime_statements, work_plan_admission)?;
                ProgramRootTerminalScheduleV1::DeclarationOnly
            }
            None => ProgramRootTerminalScheduleV1::VerifiedAppMain,
        };
        let runtime =
            PreparedProgramRootRuntimeWorkV1::prepare(runtime_statements, work_plan_admission);
        let constructor_demand_manifest = match work_plan_admission {
            ProgramRootWorkPlanAdmissionV1::RawCompatibility => None,
            ProgramRootWorkPlanAdmissionV1::SelectedNormal => Some(demand_manifest.finish()),
        };
        let actual_tickets = collect_constructor_demand_expectations(&immediate);
        if let Some(manifest) = constructor_demand_manifest.as_ref() {
            manifest
                .validate_exact(&actual_tickets)
                .map_err(|error| error.to_string())?;
        }
        Ok(PreparedProgramRootWorkPlanV1 {
            immediate: immediate.into_boxed_slice(),
            deferred_static: deferred_static.into_boxed_slice(),
            runtime,
            terminal,
            script_root_admission,
            constructor_demand_manifest,
            _seal: PreparedProgramRootWorkPlanSealV1,
        })
    }
}
