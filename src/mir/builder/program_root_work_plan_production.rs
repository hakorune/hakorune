//! Production work-plan preparation for the program root: each file-level
//! declaration becomes immediate or deferred work, once.

use super::super::callable_declaration_catalog::VerifiedSelectedNormalCallableSourceInventoryV1;
use super::super::normal_instance_constructor_admission::{
    InstanceConstructorDemandManifestBuilderV1, VerifiedInstanceConstructorPhysicalSourceCohortV1,
};
use super::{
    classify_statement, collect_constructor_demand_expectations, issue_manifest_for_work,
    refuse_component_boxes, PreparedProgramRootWorkPlanSealV1, PreparedProgramRootWorkPlanV1,
    ProgramRootStatementDispositionV1, ProgramRootWorkPlanAdmissionV1,
};
use crate::ast::ASTNode;

impl PreparedProgramRootWorkPlanV1 {
    pub(in crate::mir::builder) fn prepare_with_constructor_sources(
        statements: Vec<ASTNode>,
        is_app_mode: bool,
        work_plan_admission: ProgramRootWorkPlanAdmissionV1,
        selected_callable_sources: Option<&VerifiedSelectedNormalCallableSourceInventoryV1>,
        constructor_source_cohort: Option<&VerifiedInstanceConstructorPhysicalSourceCohortV1>,
    ) -> Result<Self, String> {
        assert_eq!(
            selected_callable_sources.is_some(),
            work_plan_admission == ProgramRootWorkPlanAdmissionV1::SelectedNormal,
            "selected callable inventory must match work-plan admission",
        );
        if work_plan_admission == ProgramRootWorkPlanAdmissionV1::SelectedNormal {
            let cohort = constructor_source_cohort.ok_or_else(|| {
                "[freeze:contract][mir/instance-constructor-source/cohort-missing]".to_owned()
            })?;
            cohort.validate_program(&statements)?;
        }
        let mut immediate = Vec::new();
        let mut deferred_static = Vec::new();
        let mut demand_manifest = InstanceConstructorDemandManifestBuilderV1::default();
        for (statement_index, statement) in statements.iter().enumerate() {
            match classify_statement(
                statement,
                statement_index,
                work_plan_admission,
                constructor_source_cohort,
            ) {
                Some(ProgramRootStatementDispositionV1::Immediate(work)) => {
                    if work_plan_admission == ProgramRootWorkPlanAdmissionV1::SelectedNormal {
                        issue_manifest_for_work(&mut demand_manifest, &work)?;
                    }
                    immediate.push(work);
                }
                Some(ProgramRootStatementDispositionV1::Deferred(work)) => {
                    deferred_static.push(work);
                }
                None => {}
            }
        }
        if !is_app_mode {
            refuse_component_boxes(&statements, work_plan_admission)?;
        }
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
            constructor_demand_manifest,
            _seal: PreparedProgramRootWorkPlanSealV1,
        })
    }
}
