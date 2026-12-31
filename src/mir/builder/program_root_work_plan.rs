use super::instance_box_constructor_batch::PreparedInstanceBoxConstructorBatchV1;
use super::instance_box_declaration_lifecycle::PreparedInstanceBoxDeclarationLifecycleV1;
use super::module_lifecycle::RootCallableCapturePortV1;
use super::normal_instance_constructor_admission::{
    InstanceConstructorDemandExpectationV1, InstanceConstructorDemandManifestBuilderV1,
    InstanceConstructorDemandRoleV1, VerifiedInstanceConstructorPhysicalDemandManifestV1,
};
use super::normal_instance_constructor_admission::{
    NormalInstanceConstructorSourceBatchV1, VerifiedInstanceConstructorPhysicalSourceCohortV1,
};
use super::raw_expression_dispatch::reject_sync_box_lowering_v1;
use super::MirBuilder;
use crate::ast::{ASTNode, DeclarationAttrs, FieldDecl, ParamDecl};

mod raw_compatibility;
#[derive(Debug)]
pub(super) struct PreparedProgramRootWorkPlanV1 {
    immediate: Box<[PreparedProgramRootImmediateWorkV1]>,
    deferred_static: Box<[PreparedProgramDeferredStaticBoxWorkV1]>,
    constructor_demand_manifest: Option<VerifiedInstanceConstructorPhysicalDemandManifestV1>,
    _seal: PreparedProgramRootWorkPlanSealV1,
}
#[derive(Debug)]
struct PreparedProgramRootWorkPlanSealV1;
#[derive(Debug)]
pub(super) struct PreparedProgramRootWorkPlanPartsV1 {
    pub(super) immediate: Box<[PreparedProgramRootImmediateWorkV1]>,
    pub(super) deferred_static: Box<[PreparedProgramDeferredStaticBoxWorkV1]>,
    pub(super) constructor_demand_manifest:
        Option<VerifiedInstanceConstructorPhysicalDemandManifestV1>,
}
#[derive(Debug)]
pub(super) enum PreparedProgramRootImmediateWorkV1 {
    InstanceBox(PreparedProgramRootInstanceBoxWorkV1),
    TopLevelFunction(PreparedProgramRootTopLevelFunctionPartsV1),
}
#[derive(Debug)]
pub(super) struct PreparedProgramRootInstanceBoxWorkV1 {
    admission: ProgramRootWorkPlanAdmissionV1,
    name: String,
    methods: crate::ast::BoxMethodInventoryV1,
    fields: Vec<String>,
    field_decls: Vec<FieldDecl>,
    constructors: PreparedInstanceBoxConstructorBatchV1,
    normal_constructor_sources: Option<NormalInstanceConstructorSourceBatchV1>,
    init_fields: Vec<String>,
    weak_fields: Vec<String>,
}
#[derive(Debug)]
pub(super) struct PreparedProgramRootTopLevelFunctionPartsV1 {
    name: String,
    params: Vec<String>,
    param_decls: Vec<ParamDecl>,
    return_type_name: Option<String>,
    body: Vec<ASTNode>,
    uses: Vec<String>,
    attrs: DeclarationAttrs,
    declaration: ASTNode,
}
#[derive(Debug)]
pub(super) struct PreparedProgramDeferredStaticBoxWorkV1 {
    admission: ProgramRootWorkPlanAdmissionV1,
    name: String,
    methods: crate::ast::BoxMethodInventoryV1,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ProgramRootWorkPlanAdmissionV1 {
    RawCompatibility,
    SelectedNormal,
}
impl PreparedProgramDeferredStaticBoxWorkV1 {
    pub(super) fn into_parts(self) -> (String, crate::ast::BoxMethodInventoryV1) {
        (self.name, self.methods)
    }
}
enum ProgramRootStatementDispositionV1 {
    Immediate(PreparedProgramRootImmediateWorkV1),
    Deferred(PreparedProgramDeferredStaticBoxWorkV1),
}
impl PreparedProgramRootWorkPlanV1 {
    pub(super) fn into_parts(self) -> PreparedProgramRootWorkPlanPartsV1 {
        PreparedProgramRootWorkPlanPartsV1 {
            immediate: self.immediate,
            deferred_static: self.deferred_static,
            constructor_demand_manifest: self.constructor_demand_manifest,
        }
    }
}

#[path = "program_root_work_plan_production.rs"]
mod production;

fn collect_constructor_demand_expectations(
    immediate: &[PreparedProgramRootImmediateWorkV1],
) -> Vec<InstanceConstructorDemandExpectationV1> {
    let mut tickets = Vec::new();
    for work in immediate {
        if let PreparedProgramRootImmediateWorkV1::InstanceBox(work) = work {
            if let Some(sources) = work.normal_constructor_sources.as_ref() {
                tickets.extend(sources.demand_expectations());
            }
        }
    }
    tickets
}

fn issue_manifest_for_work(
    manifest: &mut InstanceConstructorDemandManifestBuilderV1,
    work: &PreparedProgramRootImmediateWorkV1,
) -> Result<(), String> {
    if let PreparedProgramRootImmediateWorkV1::InstanceBox(work) = work {
        if let Some(sources) = work.normal_constructor_sources.as_ref() {
            manifest
                .issue_batch(sources)
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

impl PreparedProgramRootImmediateWorkV1 {
    pub(super) fn lower_with_port_v1<Port>(
        self,
        builder: &mut MirBuilder,
        callables: &mut Port,
    ) -> Result<(), String>
    where
        Port: RootCallableCapturePortV1,
    {
        match self {
            Self::InstanceBox(work) => work.lower_with_port_v1(builder, callables),
            Self::TopLevelFunction(work) => work.lower_raw_with_port_v1(builder, callables),
        }
    }
}

impl PreparedProgramRootInstanceBoxWorkV1 {
}

impl PreparedProgramRootInstanceBoxWorkV1 {
    fn lower_with_port_v1<Port>(
        self,
        builder: &mut MirBuilder,
        callables: &mut Port,
    ) -> Result<(), String>
    where
        Port: RootCallableCapturePortV1,
    {
        let lifecycle =
            PreparedInstanceBoxDeclarationLifecycleV1::prepare_with_constructor_batch_v1(
                &self.name,
                &self.methods,
                &self.fields,
                &self.field_decls,
                &self.init_fields,
                &self.weak_fields,
                self.constructors,
            );
        match self.normal_constructor_sources {
            Some(sources) => lifecycle.lower_normal_root_with_port_v1(builder, callables, sources),
            None => lifecycle.lower_root_with_port_v1(builder, callables),
        }
    }
}
impl PreparedProgramRootTopLevelFunctionPartsV1 {
    #[allow(clippy::too_many_arguments)]
    fn from_source(
        name: String,
        params: Vec<String>,
        param_decls: Vec<ParamDecl>,
        return_type_name: Option<String>,
        body: Vec<ASTNode>,
        uses: Vec<String>,
        attrs: DeclarationAttrs,
        declaration: ASTNode,
    ) -> Self {
        Self {
            name,
            params,
            param_decls,
            return_type_name,
            body,
            uses,
            attrs,
            declaration,
        }
    }
    fn lower_raw_with_port_v1<Port>(
        self,
        builder: &mut MirBuilder,
        callables: &mut Port,
    ) -> Result<(), String>
    where
        Port: RootCallableCapturePortV1,
    {
        callables.lower_static_box_method(
            builder,
            format!("{}/{}", self.name, self.params.len()),
            self.params,
            self.param_decls,
            self.return_type_name,
            self.body,
            self.uses,
            self.attrs,
            Some(self.declaration),
        )
    }
}
/// A component runs no declaration, so what running one refused is refused
/// here: a `sync box` on either road, and any Box on the compatibility road.
fn refuse_component_boxes(
    statements: &[ASTNode],
    admission: ProgramRootWorkPlanAdmissionV1,
) -> Result<(), String> {
    for statement in statements {
        let ASTNode::BoxDeclaration {
            name,
            is_static,
            is_sync,
            ..
        } = statement
        else {
            continue;
        };
        if *is_sync {
            return Err(reject_sync_box_lowering_v1(name));
        }
        if admission == ProgramRootWorkPlanAdmissionV1::RawCompatibility {
            let role = if *is_static { "static" } else { "instance" };
            return Err(format!(
                "[freeze:contract][raw-compat/runtime-box-fate-retired/{role}]"
            ));
        }
    }
    Ok(())
}

fn classify_statement(
    statement: &ASTNode,
    statement_index: usize,
    work_plan_admission: ProgramRootWorkPlanAdmissionV1,
    constructor_source_cohort: Option<&VerifiedInstanceConstructorPhysicalSourceCohortV1>,
) -> Option<ProgramRootStatementDispositionV1> {
    match statement {
        ASTNode::BoxDeclaration {
            name,
            methods,
            fields,
            field_decls,
            constructors,
            init_fields,
            weak_fields,
            is_static,
            ..
        } if !is_static => {
            let constructors = PreparedInstanceBoxConstructorBatchV1::prepare(name, constructors);
            let normal_constructor_sources = match work_plan_admission {
                ProgramRootWorkPlanAdmissionV1::RawCompatibility => None,
                ProgramRootWorkPlanAdmissionV1::SelectedNormal => {
                    Some(match constructor_source_cohort {
                        Some(cohort) => constructors
                            .normal_sources(
                                statement_index,
                                cohort,
                                InstanceConstructorDemandRoleV1::ImmediateDeclaration,
                            )
                            .expect("validated constructor source cohort"),
                        #[cfg(test)]
                        None => constructors.normal_sources_for_test(
                            statement_index,
                            InstanceConstructorDemandRoleV1::ImmediateDeclaration,
                        ),
                        #[cfg(not(test))]
                        None => unreachable!("SelectedNormal source cohort validated above"),
                    })
                }
            };
            Some(ProgramRootStatementDispositionV1::Immediate(
                PreparedProgramRootImmediateWorkV1::InstanceBox(
                    PreparedProgramRootInstanceBoxWorkV1 {
                        admission: work_plan_admission,
                        name: name.clone(),
                        methods: methods.clone(),
                        fields: fields.clone(),
                        field_decls: field_decls.clone(),
                        constructors,
                        normal_constructor_sources,
                        init_fields: init_fields.clone(),
                        weak_fields: weak_fields.clone(),
                    },
                ),
            ))
        }
        ASTNode::BoxDeclaration {
            name,
            methods,
            is_static: true,
            ..
        } if name != "Main" => Some(ProgramRootStatementDispositionV1::Deferred(
            PreparedProgramDeferredStaticBoxWorkV1 {
                admission: work_plan_admission,
                name: name.clone(),
                methods: methods.clone(),
            },
        )),
        ASTNode::FunctionDeclaration {
            name,
            params,
            param_decls,
            return_type_name,
            body,
            uses,
            attrs,
            ..
        } if work_plan_admission == ProgramRootWorkPlanAdmissionV1::RawCompatibility => {
            let parts = PreparedProgramRootTopLevelFunctionPartsV1::from_source(
                name.clone(),
                params.clone(),
                param_decls.clone(),
                return_type_name.clone(),
                body.clone(),
                uses.clone(),
                attrs.clone(),
                statement.clone(),
            );
            Some(ProgramRootStatementDispositionV1::Immediate(
                PreparedProgramRootImmediateWorkV1::TopLevelFunction(parts),
            ))
        }
        _ => None,
    }
}
#[cfg(test)]
#[path = "program_root_work_plan_tests.rs"]
mod tests;
