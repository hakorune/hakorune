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
use super::normal_script_program_item_admission::classify_normal_script_program_item_v1;
use super::normal_script_root_demand_window::PreparedScriptRootAdmissionV1;
use super::normal_script_runtime_work::PreparedNormalScriptRuntimeInputV1;
use super::raw_expression_dispatch::reject_sync_box_lowering_v1;
use super::MirBuilder;
use crate::ast::{ASTNode, DeclarationAttrs, FieldDecl, ParamDecl};

mod raw_compatibility;
#[derive(Debug)]
pub(super) struct PreparedProgramRootWorkPlanV1 {
    immediate: Box<[PreparedProgramRootImmediateWorkV1]>,
    deferred_static: Box<[PreparedProgramDeferredStaticBoxWorkV1]>,
    runtime: PreparedProgramRootRuntimeWorkV1,
    terminal: ProgramRootTerminalScheduleV1,
    script_root_admission: Option<PreparedScriptRootAdmissionV1>,
    constructor_demand_manifest: Option<VerifiedInstanceConstructorPhysicalDemandManifestV1>,
    _seal: PreparedProgramRootWorkPlanSealV1,
}
#[derive(Debug)]
struct PreparedProgramRootWorkPlanSealV1;
/// What the root is, decided once by the root catalog from the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ProgramRootKindV1 {
    AppMain,
    /// Declarations only and no `Main`: the entry runs nothing and returns Unit.
    DeclarationOnly,
    /// Top-level statements, which only `set_repl_mode` admits.
    Statements,
}

impl ProgramRootKindV1 {
    pub(super) fn of(source: &ASTNode, is_app_mode: bool) -> Self {
        if is_app_mode {
            return Self::AppMain;
        }
        match source {
            ASTNode::Program { statements, .. }
                if statements.iter().all(ASTNode::is_file_declaration) =>
            {
                Self::DeclarationOnly
            }
            _ => Self::Statements,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum ProgramRootTerminalScheduleV1 {
    ScriptRuntime(ScriptTailV1),
    VerifiedAppMain,
    DeclarationOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ScriptTailV1 {
    /// The source `ProgramBody` ordinal before the work plan places it, and the
    /// runtime body ordinal after.
    Expression(usize),
    Statement,
    Empty,
}

impl ScriptTailV1 {
    /// A Script's result is its last statement which is not a declaration.
    pub(super) fn of_source(statements: &[ASTNode]) -> Self {
        let tail = statements
            .iter()
            .enumerate()
            .rfind(|(_, statement)| !statement.is_file_declaration());
        match tail {
            Some((index, statement))
                if statement.is_expression()
                    || matches!(statement, ASTNode::ExplicitExternCall { .. }) =>
            {
                Self::Expression(index)
            }
            Some(_) => Self::Statement,
            None => Self::Empty,
        }
    }

    pub(super) fn result_index(self) -> Option<usize> {
        match self {
            Self::Expression(index) => Some(index),
            Self::Statement | Self::Empty => None,
        }
    }
}

impl ProgramRootTerminalScheduleV1 {
    /// Places the source tail on the runtime body; it does not choose it again.
    fn script_runtime(
        tail: ScriptTailV1,
        statements: &[PreparedNormalScriptRuntimeInputV1],
    ) -> Result<Self, String> {
        let ScriptTailV1::Expression(source) = tail else {
            return Ok(Self::ScriptRuntime(tail));
        };
        let index = statements
            .iter()
            .position(|item| item.source_statement_index == source)
            .ok_or_else(|| "[freeze:contract][mir/program-root-work-plan/tail-site]".to_owned())?;
        Ok(Self::ScriptRuntime(ScriptTailV1::Expression(index)))
    }
}
#[derive(Debug)]
pub(super) struct PreparedProgramRootWorkPlanPartsV1 {
    pub(super) immediate: Box<[PreparedProgramRootImmediateWorkV1]>,
    pub(super) deferred_static: Box<[PreparedProgramDeferredStaticBoxWorkV1]>,
    pub(super) runtime: PreparedProgramRootRuntimeWorkV1,
    pub(super) terminal: ProgramRootTerminalScheduleV1,
    pub(super) script_root_admission: Option<PreparedScriptRootAdmissionV1>,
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
#[derive(Debug)]
pub(super) enum PreparedProgramRootRuntimeWorkV1 {
    RawCompatibility(Box<[ASTNode]>),
    SelectedNormal(Box<[PreparedNormalScriptRuntimeInputV1]>),
}
impl PreparedProgramRootRuntimeWorkV1 {
    fn prepare(
        statements: Vec<PreparedNormalScriptRuntimeInputV1>,
        admission: ProgramRootWorkPlanAdmissionV1,
    ) -> Self {
        match admission {
            ProgramRootWorkPlanAdmissionV1::RawCompatibility => {
                Self::RawCompatibility(statements.into_iter().map(|row| row.statement).collect())
            }
            ProgramRootWorkPlanAdmissionV1::SelectedNormal => {
                Self::SelectedNormal(statements.into_boxed_slice())
            }
        }
    }
    #[cfg(test)]
    fn len(&self) -> usize {
        match self {
            Self::RawCompatibility(statements) => statements.len(),
            Self::SelectedNormal(rows) => rows.len(),
        }
    }
}
impl PreparedProgramDeferredStaticBoxWorkV1 {
    pub(super) fn into_parts(self) -> (String, crate::ast::BoxMethodInventoryV1) {
        (self.name, self.methods)
    }
}
enum ProgramRootStatementDispositionV1 {
    ImmediateAndRuntime {
        work: PreparedProgramRootImmediateWorkV1,
        runtime: PreparedNormalScriptRuntimeInputV1,
    },
    ImmediateOnly(PreparedProgramRootImmediateWorkV1),
    DeferredAndRuntime {
        work: PreparedProgramDeferredStaticBoxWorkV1,
        runtime: PreparedNormalScriptRuntimeInputV1,
    },
    RuntimeOnly(PreparedNormalScriptRuntimeInputV1),
}
impl PreparedProgramRootWorkPlanV1 {
    pub(super) fn into_parts(self) -> PreparedProgramRootWorkPlanPartsV1 {
        PreparedProgramRootWorkPlanPartsV1 {
            immediate: self.immediate,
            deferred_static: self.deferred_static,
            runtime: self.runtime,
            terminal: self.terminal,
            script_root_admission: self.script_root_admission,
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

fn issue_manifest_for_disposition(
    manifest: &mut InstanceConstructorDemandManifestBuilderV1,
    disposition: &ProgramRootStatementDispositionV1,
) -> Result<(), String> {
    let mut issue_work = |work: &PreparedProgramRootImmediateWorkV1| {
        if let PreparedProgramRootImmediateWorkV1::InstanceBox(work) = work {
            if let Some(sources) = work.normal_constructor_sources.as_ref() {
                manifest
                    .issue_batch(sources)
                    .map_err(|error| error.to_string())?;
            }
        }
        Ok::<_, String>(())
    };
    match disposition {
        ProgramRootStatementDispositionV1::ImmediateAndRuntime { work, .. }
        | ProgramRootStatementDispositionV1::ImmediateOnly(work) => issue_work(work)?,
        ProgramRootStatementDispositionV1::DeferredAndRuntime { .. }
        | ProgramRootStatementDispositionV1::RuntimeOnly(_) => {}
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
    #[cfg(test)]
    pub(super) fn normal_constructor_sources(
        &self,
    ) -> Option<&NormalInstanceConstructorSourceBatchV1> {
        self.normal_constructor_sources.as_ref()
    }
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
/// A declaration-only root runs no declaration, so what running one refused is
/// refused here: a `sync box` on either road, and any Box on the compatibility
/// road.
fn refuse_declaration_only_boxes(
    statements: &[PreparedNormalScriptRuntimeInputV1],
    admission: ProgramRootWorkPlanAdmissionV1,
) -> Result<(), String> {
    for row in statements {
        let ASTNode::BoxDeclaration {
            name,
            is_static,
            is_sync,
            ..
        } = &row.statement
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
    statement: ASTNode,
    root_kind: ProgramRootKindV1,
    statement_index: usize,
    work_plan_admission: ProgramRootWorkPlanAdmissionV1,
    constructor_source_cohort: Option<&VerifiedInstanceConstructorPhysicalSourceCohortV1>,
) -> ProgramRootStatementDispositionV1 {
    let runtime = |statement| PreparedNormalScriptRuntimeInputV1 {
        source_statement_index: statement_index,
        kind: classify_normal_script_program_item_v1(&statement),
        statement,
    };
    match &statement {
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
            ProgramRootStatementDispositionV1::ImmediateAndRuntime {
                work: PreparedProgramRootImmediateWorkV1::InstanceBox(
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
                runtime: runtime(statement),
            }
        }
        ASTNode::BoxDeclaration {
            name,
            methods,
            is_static: true,
            ..
        } if root_kind != ProgramRootKindV1::Statements && name != "Main" => {
            ProgramRootStatementDispositionV1::DeferredAndRuntime {
                work: PreparedProgramDeferredStaticBoxWorkV1 {
                    admission: work_plan_admission,
                    name: name.clone(),
                    methods: methods.clone(),
                },
                runtime: runtime(statement),
            }
        }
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
            ProgramRootStatementDispositionV1::ImmediateOnly(
                PreparedProgramRootImmediateWorkV1::TopLevelFunction(parts),
            )
        }
        _ => ProgramRootStatementDispositionV1::RuntimeOnly(runtime(statement)),
    }
}
#[cfg(test)]
#[path = "program_root_work_plan_tests.rs"]
mod tests;
