//! Selected normal/default compilation through one published candidate.
//!
//! This is the live in-place migration seam.  The request fixes source
//! identity and admission before the compiler opens a candidate.  The one
//! root/catalog lifecycle below owns selected-normal orchestration while later
//! AST-node cells retire the remaining raw lowering responsibilities.

use std::{collections::HashMap, time::Instant};

use crate::ast::ASTNode;
use crate::mir::builder::{
    BuilderInvocationConfigV1, CallableMainMaterializationPolicyV1,
    ModuleBuilderInvocationSessionV1, NormalRuntimeInputSnapshotV1,
    PreparedNormalDefaultProgramRootV1,
};
use crate::mir::MirModule;
use crate::parser::VerifiedFinalCallableProgramSourceV1;

use super::{finish_schedule_for_normal_module, MirCompileResult, MirCompiler};

mod lifecycle_admission;
mod whole_program_fit;
pub(in crate::mir) mod published_backend_view;
pub(crate) use published_backend_view::{
    emit_lifecycle_physical_abi_json, issue_portable_string_input, PortableStringPhysicalInput,
    PublishedLifecyclePhysicalAbiInputV1,
    PublishedLifecycleRuntimeRequirementsV1,
};

/// Only the unselected compatibility branch may return an owned module.
/// A selected artifact callback returns its output, never admitted mutable MIR.
pub(crate) enum NormalPublishedCompileOutcome<R> {
    Consumed(R),
    ExplicitCompatibility(MirCompileResult),
}

/// The caller's preparation of the compatibility executable's input for a
/// program the Fit made Ready: built once, a capability the old route lacks,
/// or a broken contract.
pub(crate) enum CompatPreparationV1 {
    Prepared,
    Outside,
    Broken(String),
}

/// A diagnostic caller's one look at a module whose final verification
/// failed: it may print the module, but no success path receives it.
pub(crate) type FailedVerificationPresenterV1<'caller> =
    &'caller mut dyn FnMut(&MirModule, &[crate::mir::VerificationError]);

/// A diagnostic caller's look at a finished module that passed its
/// ownership judgment, read inside the compile borrow from the same
/// verification and coverage the result carries.
pub(crate) type FinishedMirPresenterV1<'caller> =
    &'caller mut dyn FnMut(&FinalVerificationV1<'_>, &OwnershipCoverageV1);

/// The ownership judgment every output applies to the final module it uses.
/// A proven violation stops the lane before any success callback,
/// publication, compatibility preparation or execution.
fn reject_proven_ownership_violation(
    module: &MirModule,
    violations: Result<(), Vec<crate::mir::VerificationError>>,
    failed: &mut Option<FailedVerificationPresenterV1<'_>>,
) -> Result<(), String> {
    let Err(errors) = violations else {
        return Ok(());
    };
    if let Some(present) = failed.as_mut() {
        present(module, &errors);
    }
    Err(errors.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))
}

/// A published lane stops on its failed verdict first, then on a proven violation.
fn require_published_pass(
    verified: &FinalVerificationV1<'_>,
    failed: &mut Option<FailedVerificationPresenterV1<'_>>,
) -> Result<(), String> {
    verified.result().as_ref().map_err(|errors| {
        errors.iter().map(ToString::to_string).collect::<Vec<_>>().join("; ")
    })?;
    reject_proven_ownership_violation(verified.module(), verified.proven_violations(), failed)
}

/// The caller's compatibility preparation, asked only when the runtime is
/// not named; the lane imports no writer.
pub(crate) type CompatPreparerV1<'caller> = &'caller mut dyn FnMut(
    &MirModule,
    &crate::mir::finalized_root_handoff::ProvenNullComparisonsV1,
) -> CompatPreparationV1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NormalPreparedSourceCallerV1 {
    MirMode,
    LlvmSourceCompiler,
    WasmSourceCompiler,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NormalCompileAdmissionV1 {
    PreparedSourceWithImports(NormalPreparedSourceCallerV1),
    PreparedCompatibilitySourceWithImports(NormalPreparedSourceCallerV1),
    MinimalMirJsonNoImports,
    ReplProgramNoBuilderImports,
    Stage1DirectPostMacroProgramNoImports,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CurrentNormalCompileResultContractV1 {
    ReportPreTransformVerification,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum NormalSourceIdentityV1 {
    Named(Box<str>),
    Anonymous(NormalCompileAdmissionV1),
}

impl NormalSourceIdentityV1 {
    fn from_hint(source_file: Option<&str>, admission: NormalCompileAdmissionV1) -> Self {
        match source_file.filter(|source| !source.is_empty()) {
            Some(source) => Self::Named(source.into()),
            None => Self::Anonymous(admission),
        }
    }

    fn source_file(&self) -> Option<&str> {
        match self {
            Self::Named(source) => Some(source),
            Self::Anonymous(_) => None,
        }
    }
}

#[derive(Debug)]
pub struct NormalCompileRequestV1 {
    program: PreparedNormalDefaultProgramRootV1,
    source: NormalSourceIdentityV1,
    imports: HashMap<String, String>,
    admission: NormalCompileAdmissionV1,
    result_contract: CurrentNormalCompileResultContractV1,
    compile_target_capability:
        Option<super::target_capability::PinnedTextCompileTargetCapabilityV1>,
    physical_selection: crate::mir::normal_callable_semantic_package::PackagePhysicalSelectionV1,
    /// The runtime typed object store this compile was asked for. Resolve
    /// reads its direct placement selectors; the artifact lane later places
    /// only what Resolve already selected.
    object_storage: Option<RuntimeObjectStorageV1>,
    /// Whether a program the Fit makes Ready goes to V4. A closed executable
    /// and its physical program always do (the runner resolved one runtime
    /// directory for them); an object only when the caller named the runtime.
    /// Selection reads it once; the Fit reads no path and no environment.
    ready_to_lifecycle: bool,
}

/// The typed object store named by the runtime, captured once per compile
/// request. An unusable profile is kept as its error until a consumer needs it.
#[derive(Debug, Clone)]
pub(crate) struct RuntimeObjectStorageV1 {
    profile: Result<published_backend_view::PublishedObjectStorageProfileV1, String>,
    direct_requested: bool,
}

impl RuntimeObjectStorageV1 {
    fn from_environment() -> Self {
        use published_backend_view::PublishedObjectStorageProfileV1;
        use hakorune_runtime::config::storage_modes::{typed_object_store_env, TypedObjectStore};
        let profile_name = typed_object_store_env();
        let raw_name = profile_name.as_deref().ok();
        let direct_requested = TypedObjectStore::requests_direct_placement(raw_name);
        let profile = match profile_name {
            Err(std::env::VarError::NotUnicode(_)) => Err(
                "[freeze:contract][published-lifecycle/storage-profile] unsupported profile: <non-UTF-8>"
                    .into(),
            ),
            _ => PublishedObjectStorageProfileV1::from_runtime_name(raw_name),
        };
        Self { profile, direct_requested }
    }

    fn direct_object_selectors(&self) -> &[Box<str>] {
        match &self.profile {
            Ok(published_backend_view::PublishedObjectStorageProfileV1::DirectV0(names)) => names.as_ref(),
            _ => &[],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalProgramCompileRequestErrorV1 {
    ExpectedProgramRoot,
}

#[derive(Debug)]
pub(crate) struct VerifiedPostMacroWholeFileProgramV1 {
    program: PreparedNormalDefaultProgramRootV1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PostMacroWholeFileProgramErrorV1 {
    ExpectedProgram,
}

#[derive(Debug)]
pub(crate) struct RejectedPostMacroWholeFileProgramV1 {
    _output: ASTNode,
    error: PostMacroWholeFileProgramErrorV1,
}

impl VerifiedPostMacroWholeFileProgramV1 {
    pub(crate) fn seal(output: ASTNode) -> Result<Self, RejectedPostMacroWholeFileProgramV1> {
        match prepare_normal_program_root(output) {
            Ok(program) => Ok(Self { program }),
            Err(output) => Err(RejectedPostMacroWholeFileProgramV1 {
                _output: output,
                error: PostMacroWholeFileProgramErrorV1::ExpectedProgram,
            }),
        }
    }
}

impl std::fmt::Display for PostMacroWholeFileProgramErrorV1 {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ExpectedProgram => formatter.write_str(
                "[macro/whole-file-root] expected Program output from whole-file macro expansion",
            ),
        }
    }
}

fn prepare_normal_program_root(
    ast: ASTNode,
) -> Result<PreparedNormalDefaultProgramRootV1, ASTNode> {
    PreparedNormalDefaultProgramRootV1::seal(ast)
}

impl RejectedPostMacroWholeFileProgramV1 {
    pub(crate) fn error(&self) -> PostMacroWholeFileProgramErrorV1 {
        self.error
    }

    pub(crate) fn discard(self) {
        drop(self);
    }
}

impl std::fmt::Display for NormalProgramCompileRequestErrorV1 {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ExpectedProgramRoot => formatter.write_str(
                "[mir/normal-program-admission] selected normal/default source must produce Program",
            ),
        }
    }
}

impl std::error::Error for NormalProgramCompileRequestErrorV1 {}

#[derive(Debug)]
pub struct RejectedNormalProgramCompileRequestV1 {
    _ast: ASTNode,
    _source: NormalSourceIdentityV1,
    _imports: HashMap<String, String>,
    _admission: NormalCompileAdmissionV1,
    _result_contract: CurrentNormalCompileResultContractV1,
    error: NormalProgramCompileRequestErrorV1,
}

impl RejectedNormalProgramCompileRequestV1 {
    pub fn error(&self) -> NormalProgramCompileRequestErrorV1 {
        self.error
    }

    pub fn discard(self) {}
}

impl std::fmt::Display for RejectedNormalProgramCompileRequestV1 {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.error.fmt(formatter)
    }
}

impl std::error::Error for RejectedNormalProgramCompileRequestV1 {}

impl NormalCompileRequestV1 {
    fn from_prepared(
        program: PreparedNormalDefaultProgramRootV1,
        source_file: Option<&str>,
        imports: HashMap<String, String>,
        admission: NormalCompileAdmissionV1,
    ) -> Self {
        Self {
            program,
            source: NormalSourceIdentityV1::from_hint(source_file, admission),
            imports,
            admission,
            result_contract: CurrentNormalCompileResultContractV1::ReportPreTransformVerification,
            compile_target_capability: None,
            physical_selection:
                crate::mir::normal_callable_semantic_package::PackagePhysicalSelectionV1::AllSource,
            object_storage: None,
            ready_to_lifecycle: false,
        }
    }

    fn new(
        ast: ASTNode,
        source_file: Option<&str>,
        imports: HashMap<String, String>,
        admission: NormalCompileAdmissionV1,
    ) -> Result<Self, RejectedNormalProgramCompileRequestV1> {
        let source = NormalSourceIdentityV1::from_hint(source_file, admission);
        let result_contract = CurrentNormalCompileResultContractV1::ReportPreTransformVerification;
        match prepare_normal_program_root(ast) {
            Ok(program) => Ok(Self {
                program,
                source,
                imports,
                admission,
                result_contract,
                compile_target_capability: None,
                physical_selection: crate::mir::normal_callable_semantic_package::PackagePhysicalSelectionV1::AllSource,
                object_storage: None,
            ready_to_lifecycle: false,
            }),
            Err(ast) => Err(RejectedNormalProgramCompileRequestV1 {
                _ast: ast,
                _source: source,
                _imports: imports,
                _admission: admission,
                _result_contract: result_contract,
                error: NormalProgramCompileRequestErrorV1::ExpectedProgramRoot,
            }),
        }
    }

    pub(crate) fn with_compile_target_capability(
        mut self,
        capability: super::target_capability::PinnedTextCompileTargetCapabilityV1,
    ) -> Self {
        self.compile_target_capability = Some(capability);
        self
    }

    /// Compile only what a closed application executes: unreachable static
    /// callables leave the catalog. A compile condition, not an output.
    pub(crate) fn for_closed_app_executable(mut self) -> Self {
        self.physical_selection =
            crate::mir::normal_callable_semantic_package::PackagePhysicalSelectionV1::ClosedAppExecutable;
        self
    }

    /// Compile under the runtime's typed object store (its direct placement
    /// selectors reach Resolve). A compile condition, not an output.
    pub(crate) fn with_runtime_object_storage(mut self) -> Self {
        self.object_storage = Some(RuntimeObjectStorageV1::from_environment());
        self
    }

    /// The caller's condition for a closed artifact: whether a program the
    /// Fit makes Ready goes to V4.
    pub(crate) fn with_ready_to_lifecycle_v1(mut self, ready_to_lifecycle: bool) -> Self {
        self.ready_to_lifecycle = ready_to_lifecycle;
        self
    }

    pub fn for_mir_mode(
        ast: ASTNode,
        source_file: Option<&str>,
        imports: HashMap<String, String>,
    ) -> Result<Self, RejectedNormalProgramCompileRequestV1> {
        Self::new(
            ast,
            source_file,
            imports,
            NormalCompileAdmissionV1::PreparedSourceWithImports(
                NormalPreparedSourceCallerV1::MirMode,
            ),
        )
    }

    pub(crate) fn for_mir_mode_callable_source(
        source: VerifiedFinalCallableProgramSourceV1,
        source_file: Option<&str>,
        imports: HashMap<String, String>,
    ) -> Self {
        Self::from_prepared(
            PreparedNormalDefaultProgramRootV1::from_callable_source(source),
            source_file,
            imports,
            NormalCompileAdmissionV1::PreparedSourceWithImports(
                NormalPreparedSourceCallerV1::MirMode,
            ),
        )
    }

    pub(crate) fn for_mir_mode_compatibility(
        origin: super::normal_source_plan::NormalCallableCompatibilityOriginV1,
        source_file: Option<&str>,
        imports: HashMap<String, String>,
    ) -> Self {
        Self::from_prepared(
            PreparedNormalDefaultProgramRootV1::from_compatibility_origin(origin),
            source_file,
            imports,
            NormalCompileAdmissionV1::PreparedCompatibilitySourceWithImports(
                NormalPreparedSourceCallerV1::MirMode,
            ),
        )
    }

    pub(crate) fn for_llvm_callable_source(
        source: VerifiedFinalCallableProgramSourceV1,
        source_file: Option<&str>,
        imports: HashMap<String, String>,
    ) -> Self {
        Self::from_prepared(
            PreparedNormalDefaultProgramRootV1::from_callable_source(source),
            source_file,
            imports,
            NormalCompileAdmissionV1::PreparedSourceWithImports(
                NormalPreparedSourceCallerV1::LlvmSourceCompiler,
            ),
        )
    }

    pub(crate) fn for_llvm_compatibility(
        origin: super::normal_source_plan::NormalCallableCompatibilityOriginV1,
        source_file: Option<&str>,
        imports: HashMap<String, String>,
    ) -> Self {
        Self::from_prepared(
            PreparedNormalDefaultProgramRootV1::from_compatibility_origin(origin),
            source_file,
            imports,
            NormalCompileAdmissionV1::PreparedCompatibilitySourceWithImports(
                NormalPreparedSourceCallerV1::LlvmSourceCompiler,
            ),
        )
    }

    pub fn for_minimal_mir_json(
        ast: ASTNode,
        source_file: Option<&str>,
    ) -> Result<Self, RejectedNormalProgramCompileRequestV1> {
        Self::new(
            ast,
            source_file,
            HashMap::new(),
            NormalCompileAdmissionV1::MinimalMirJsonNoImports,
        )
    }

    pub fn for_wasm_source(
        ast: ASTNode,
        source_file: Option<&str>,
        imports: HashMap<String, String>,
    ) -> Result<Self, RejectedNormalProgramCompileRequestV1> {
        Self::new(
            ast,
            source_file,
            imports,
            NormalCompileAdmissionV1::PreparedSourceWithImports(
                NormalPreparedSourceCallerV1::WasmSourceCompiler,
            ),
        )
    }

    pub(crate) fn for_repl_program(
        ast: ASTNode,
    ) -> Result<Self, RejectedNormalProgramCompileRequestV1> {
        Self::new(
            ast,
            Some("<repl>"),
            HashMap::new(),
            NormalCompileAdmissionV1::ReplProgramNoBuilderImports,
        )
    }

    pub(crate) fn for_stage1_direct_post_macro(
        program: VerifiedPostMacroWholeFileProgramV1,
        source_file: Option<&str>,
    ) -> Self {
        Self::from_prepared(
            program.program,
            source_file,
            HashMap::new(),
            NormalCompileAdmissionV1::Stage1DirectPostMacroProgramNoImports,
        )
    }

    fn into_parts(
        self,
    ) -> (
        PreparedNormalDefaultProgramRootV1,
        NormalSourceIdentityV1,
        HashMap<String, String>,
        NormalCompileAdmissionV1,
        CurrentNormalCompileResultContractV1,
        Option<super::target_capability::PinnedTextCompileTargetCapabilityV1>,
    ) {
        (
            self.program,
            self.source,
            self.imports,
            self.admission,
            self.result_contract,
            self.compile_target_capability,
        )
    }
}

struct NormalDefaultPublishedPipelineV1;

impl NormalDefaultPublishedPipelineV1 {
    fn compile<R, S, V: FnOnce(&MirModule) -> Result<S, String>>(
        compiler: &mut MirCompiler,
        request: NormalCompileRequestV1,
        select_validation: impl FnOnce(
            crate::mir::builder::CompletedNormalDefaultRootCatalogLifecycleV1,
        ) -> Result<(ModuleBuilderInvocationSessionV1, MirModule, V), String>,
        consume: impl FnOnce(
            MirCompileResult,
            ModuleBuilderInvocationSessionV1,
            S,
        ) -> Result<
            (crate::mir::builder::PreparedBuilderExternalCommitV1, R),
            String,
        >,
    ) -> Result<R, String> {
        let physical_selection = request.physical_selection;
        let storage = request.object_storage.clone();
        let direct_object_selectors =
            storage.as_ref().map_or(&[][..], RuntimeObjectStorageV1::direct_object_selectors);
        let (program, source, imports, _admission, result_contract, target_capability) =
            request.into_parts();
        let runtime_inputs = NormalRuntimeInputSnapshotV1::capture_from_normal_ingress()
            .with_direct_object_selectors(direct_object_selectors);
        let token = compiler
            .invocation_identity
            .issue_raw()
            .map_err(|error| error.to_string())?;
        let materialization = CallableMainMaterializationPolicyV1::snapshot_from_normal_ingress();
        let config = BuilderInvocationConfigV1::snapshot_for_raw_with_imports(
            &compiler.builder,
            source.source_file(),
            imports,
        );
        let session =
            ModuleBuilderInvocationSessionV1::open_for_token(&token, &compiler.builder, config);

        let stage_start = Instant::now();
        let completed = session
            .complete_normal_default_program_root_catalog_lifecycle_with_target(
                program,
                materialization,
                runtime_inputs,
                target_capability,
                physical_selection,
            )
            .map_err(|rejected| {
                let message = rejected.error().to_string();
                rejected.discard();
                message
            })?;
        let scalar_roots = completed.scalar_finishing_liveness_v1()?;
        let (session, module, validate_source_bindings) = select_validation(completed)?;
        super::super::compile_timing::trace_stage("build_module", stage_start.elapsed());

        match result_contract {
            CurrentNormalCompileResultContractV1::ReportPreTransformVerification => {}
        }
        let finish_schedule = finish_schedule_for_normal_module(&module)?;
        let result = compiler.finish_built_module(module, finish_schedule, &scalar_roots)?;
        let source_output = validate_source_bindings(&result.module)?;
        if finish_schedule == super::MirFinishScheduleV1::SelectedDynamic {
            // The selected module must not be published or handed to a
            // backend until the strict post-seal result has been consumed.
            result.verification_result.as_ref().map_err(|errors| {
                errors
                    .iter()
                    .map(|error| error.to_string())
                    .collect::<Vec<_>>()
                    .join("; ")
            })?;
        }
        let (prepared, output) = consume(result, session, source_output)?;
        let _receipt = prepared.commit(&mut compiler.builder);
        Ok(output)
    }
}

use crate::mir::verification::final_verification::FinalVerificationV1;
use crate::mir::verification::ownership_coverage::OwnershipCoverageV1;

/// The dump's final verification, ownership judgment and presentation of a
/// finished module, read while the compile still borrows it.
fn finish_diagnostic(
    mut result: MirCompileResult,
    session: ModuleBuilderInvocationSessionV1,
    (retained_root, exit_rows): (
        Option<crate::mir::finalized_root_handoff::FinalizedRootHandoffV1>,
        crate::mir::verification::ownership_coverage::ExitOwnershipRowsV1,
    ),
    failed: &mut Option<FailedVerificationPresenterV1<'_>>,
    present: &mut Option<FinishedMirPresenterV1<'_>>,
) -> Result<(crate::mir::builder::PreparedBuilderExternalCommitV1, MirCompileResult), String> {
    // The pre-transform report is kept only as the rootless diagnostic's
    // verdict; it is never a final pass.
    let pre = std::mem::replace(&mut result.verification_result, Ok(()));
    let verified = FinalVerificationV1::diagnostic(&result.module, retained_root.as_ref(), &exit_rows, pre);
    reject_proven_ownership_violation(verified.module(), verified.proven_violations(), failed)?;
    let coverage = verified.coverage();
    let prepared = session.prepare_external_commit().map_err(|error| error.to_string())?;
    if let Some(present) = present.as_mut() {
        present(&verified, &coverage);
    }
    result.verification_result = verified.into_result();
    result.ownership_coverage = coverage;
    Ok((prepared, result))
}

impl MirCompiler {
    pub fn compile_normal(
        &mut self,
        request: NormalCompileRequestV1,
    ) -> Result<MirCompileResult, String> {
        self.compile_normal_presenting(request, None, None)
    }

    /// The same compile; a proven ownership violation is an error, and only
    /// `failed` may read that module.
    pub(crate) fn compile_normal_presenting(
        &mut self,
        request: NormalCompileRequestV1,
        mut failed: Option<FailedVerificationPresenterV1<'_>>,
        mut present: Option<FinishedMirPresenterV1<'_>>,
    ) -> Result<MirCompileResult, String> {
        super::validate_builder_operator_call_ingress_once_v1()
            .map_err(|error| error.to_string())?;
        NormalDefaultPublishedPipelineV1::compile(
            self,
            request,
            |completed| {
                completed.require_bare_call_argument_sources_v1()?;
                Ok(completed.into_parts())
            },
            |result, session, sealed| finish_diagnostic(result, session, sealed, &mut failed, &mut present),
        )
    }

    /// The dump that returns no module: the same compile and final
    /// verification, presented inside the borrow. No bare module leaves, so
    /// the original transfer witnesses stay with the retained root instead
    /// of being required of a bare module.
    pub(crate) fn compile_normal_diagnostic(
        &mut self,
        request: NormalCompileRequestV1,
        mut failed: Option<FailedVerificationPresenterV1<'_>>,
        present: FinishedMirPresenterV1<'_>,
    ) -> Result<(), String> {
        super::validate_builder_operator_call_ingress_once_v1()
            .map_err(|error| error.to_string())?;
        let mut present = Some(present);
        NormalDefaultPublishedPipelineV1::compile(
            self,
            request,
            |completed| Ok(completed.into_diagnostic_parts()),
            |result, session, sealed| finish_diagnostic(result, session, sealed, &mut failed, &mut present)
                .map(|(prepared, _)| (prepared, ())),
        )
    }

    /// Consume the final module synchronously, without publishing mutable MIR
    /// to an artifact caller. The generic view still rejects lifecycle rows;
    /// source eligibility and their physical consumer must land before opening
    /// that admission. The callback receives the source-bound final verification
    /// result for this same module. MirCompileResult's pre-transform report remains
    /// the normal/compatibility result contract. A callback failure aborts.
    pub(crate) fn compile_normal_with_published<R>(
        &mut self,
        request: NormalCompileRequestV1,
        consume: impl for<'module> FnOnce(
            &published_backend_view::PublishedMirBackendView<'module>,
            &Result<(), Vec<crate::mir::VerificationError>>,
        ) -> Result<R, String>,
    ) -> Result<NormalPublishedCompileOutcome<R>, String> {
        self.compile_normal_with_published_and_compat(request, None, None, consume)
    }

    /// The same lane. When the caller does not name the runtime and the Fit
    /// makes a compatibility-observed program Ready, the caller's
    /// preparation of the compatibility input decides once: prepared, it is
    /// the compatibility result; a capability the old route lacks asks for
    /// the runtime; a broken contract stops with its own diagnostic.
    pub(crate) fn compile_normal_with_published_and_compat<R>(
        &mut self,
        request: NormalCompileRequestV1,
        compat: Option<CompatPreparerV1<'_>>,
        mut failed: Option<FailedVerificationPresenterV1<'_>>,
        consume: impl for<'module> FnOnce(
            &published_backend_view::PublishedMirBackendView<'module>,
            &Result<(), Vec<crate::mir::VerificationError>>,
        ) -> Result<R, String>,
    ) -> Result<NormalPublishedCompileOutcome<R>, String> {
        super::validate_builder_operator_call_ingress_once_v1()
            .map_err(|error| error.to_string())?;
        // A caller that chose no storage condition gets the runtime's, as
        // this lane always read it.
        let request = match request.object_storage {
            Some(_) => request,
            None => request.with_runtime_object_storage(),
        };
        let RuntimeObjectStorageV1 { profile, direct_requested } =
            request.object_storage.clone().expect("artifact lane storage condition");
        let ready_to_lifecycle = request.ready_to_lifecycle;
        NormalDefaultPublishedPipelineV1::compile(
            self,
            request,
            |completed| Ok(completed.into_artifact_parts()),
            |mut result, session, (retained_root, exit_rows)| {
                let view = published_backend_view::PublishedMirBackendView::try_new(&result.module)
                    .map_err(|error| error.to_string())?;
                let view = if retained_root.as_ref().and_then(|root| root.root_source())
                    .is_some_and(|source| source.has_plain_scalar_read_root_v1()) {
                    view.bind_finalized_root_handoff(retained_root.as_ref())?
                } else { view };
                use published_backend_view::PublishedConsumerV1;
                match view.selected_consumer_v1() {
                    PublishedConsumerV1::NoConsumer => {
                        return Err(
                            "[freeze:contract][published-mir-backend-object] UnsupportedBeforeObject: canonical call family has no selected-C consumer".to_owned(),
                        );
                    }
                    PublishedConsumerV1::AwaitingLifecycleAdmission
                    | PublishedConsumerV1::LifecycleV4
                    | PublishedConsumerV1::StaticV2 => {}
                    // A compatibility module is prepared on the same flow: the
                    // final module, its strict Verify and the bound handoff.
                    PublishedConsumerV1::Compatibility => {
                        if direct_requested {
                            return Err("[freeze:contract][direct-placement] canonical lifecycle route required".into());
                        }
                    }
                }
                // The artifact callback consumes the same source-bound final
                // verdict that gates publication. The compile result keeps its
                // separate historical pre-transform report for normal callers.
                let view = view.bind_finalized_root_handoff(retained_root.as_ref())?;
                let applicable = view.selected_consumer_v1() == PublishedConsumerV1::AwaitingLifecycleAdmission;
                if !applicable && direct_requested {
                    return Err("[freeze:contract][direct-placement] no canonical object artifact".into());
                }
                let selected_profile = if applicable {
                    Some(profile.clone()?)
                } else { None };
                drop(view);
                if let Some(published_backend_view::PublishedObjectStorageProfileV1::DirectV0(names)) = &selected_profile {
                    result.module.select_direct_object_placements(names)?;
                }
                // The module is fixed here, after placement: placement is an
                // input of the ownership check.
                let verified = FinalVerificationV1::artifact(&result.module, retained_root.as_ref(), &exit_rows);
                require_published_pass(&verified, &mut failed)?;
                // Every artifact route (physical output, object, EXE) is gated
                // here once: no route keeps a Float value until FL-2.
                crate::mir::backend_capability::enforce_float_execution_supported_v1(&result.module)?;
                let prepared = session
                    .prepare_external_commit()
                    .map_err(|error| error.to_string())?;
                // The final view of the placed module is built once: its
                // definition scan, local-slot check and ownership coverage.
                let view = published_backend_view::PublishedMirBackendView::try_new(&result.module)
                    .map_err(|error| error.to_string())?
                    .bind_finalized_root_handoff(retained_root.as_ref())?
                    .bind_final_verification(&verified)?
                    .bind_verified_local_slot_writes()?;
                // The whole-program Fit admits the lifecycle contract once, on
                // a copy that adds only the profile and dispatch, so an older
                // owner keeps the unadmitted view. Selection reads it once, with the caller's
                // condition: a Ready program goes to V4 when the request says
                // so. Any other program stays with the older owner the
                // observed rows name, and that owner checks its own contract.
                let (fit, admitted) = whole_program_fit::evaluate_v1(view.clone(), profile.as_ref());
                let to_v4 = ready_to_lifecycle && matches!(fit, whole_program_fit::FitV1::Ready(_));
                // A closed application whose caller named no runtime, for a
                // program V4 can emit: an old route that also needs the
                // runtime is not asked for its own capability first.
                let asks_runtime = compat.is_some()
                    && !ready_to_lifecycle
                    && matches!(fit, whole_program_fit::FitV1::Ready(_));
                if !to_v4 && view.selected_consumer_v1() == PublishedConsumerV1::Compatibility {
                    crate::mir::named_array_obligation::reject_unretained_module(&result.module)?;
                    let proven_null_comparisons =
                        proven_null_comparisons_v1(&result.module, retained_root.as_ref())?;
                    if let (Some(prepare), false, whole_program_fit::FitV1::Ready(_)) =
                        (compat, ready_to_lifecycle, &fit)
                    {
                        match prepare(&result.module, &proven_null_comparisons) {
                            CompatPreparationV1::Prepared => {}
                            CompatPreparationV1::Outside => {
                                return Err(crate::mir::backend_capability::RUNTIME_DIRECTORY_REQUIRED_V1.to_owned());
                            }
                            CompatPreparationV1::Broken(error) => return Err(error),
                        }
                    }
                    let ownership_coverage = verified.coverage();
                    return Ok((prepared, NormalPublishedCompileOutcome::ExplicitCompatibility(MirCompileResult { ownership_coverage, proven_null_comparisons, ..result })));
                }
                let view = match (selected_profile.as_ref(), to_v4) {
                    // Lifecycle rows keep the candidate check first, so its
                    // refusal still names an unsupported call before the Fit.
                    (Some(_), _) => {
                        lifecycle_admission::admit_lifecycle_gate(&view)?;
                        admitted?.bind_whole_program_fit_v1(fit)
                    }
                    (None, true) => admitted?
                        .bind_whole_program_fit_v1(fit)
                        .bind_selected_consumer_v1(PublishedConsumerV1::LifecycleV4),
                    (None, false) if asks_runtime
                        && view.selected_consumer_v1() == PublishedConsumerV1::StaticV2 =>
                    {
                        return Err(crate::mir::backend_capability::RUNTIME_DIRECTORY_REQUIRED_V1.to_owned());
                    }
                    // An older owner keeps its unadmitted view; a retained
                    // Script Array root reads the same Fit's input.
                    (None, false) => view.bind_whole_program_fit_v1(fit),
                };
                let output = consume(&view, verified.result())?;
                Ok((prepared, NormalPublishedCompileOutcome::Consumed(output)))
            },
        )
    }

    /// Consume the finalized module through the sole document-publication
    /// contract.  The non-artifact finishing validation and the sole
    /// finalized-root-handoff seal run — the retained source handoff
    /// discharges named-array obligations — but no object-compilation
    /// admission (artifact lifecycle ownership, route classification,
    /// lifecycle admission, selected consumer) gates the MIR JSON
    /// document.
    pub(crate) fn compile_normal_for_mir_json<R>(
        &mut self,
        request: NormalCompileRequestV1,
        mut failed: Option<FailedVerificationPresenterV1<'_>>,
        consume: impl for<'module> FnOnce(
            &published_backend_view::PublishedMirBackendView<'module>,
            &Result<(), Vec<crate::mir::VerificationError>>,
        ) -> Result<R, String>,
    ) -> Result<NormalPublishedCompileOutcome<R>, String> {
        super::validate_builder_operator_call_ingress_once_v1()
            .map_err(|error| error.to_string())?;
        NormalDefaultPublishedPipelineV1::compile(
            self,
            request,
            |completed| Ok(completed.into_document_parts()),
            |result, session, (retained_root, exit_rows)| {
                let view = published_backend_view::PublishedMirBackendView::try_new(&result.module)
                    .map_err(|error| error.to_string())?;
                if view.selected_consumer_v1() == published_backend_view::PublishedConsumerV1::Compatibility {
                    crate::mir::named_array_obligation::reject_unretained_module(&result.module)?;
                    // No final verify ran for this module: the walk is not lent it.
                    let violations = crate::mir::verification::proven_object_exit_violations(&result.module, &exit_rows, false);
                    reject_proven_ownership_violation(&result.module, violations, &mut failed)?;
                    let prepared = session
                        .prepare_external_commit()
                        .map_err(|error| error.to_string())?;
                    return Ok((
                        prepared,
                        NormalPublishedCompileOutcome::ExplicitCompatibility(MirCompileResult { ownership_coverage: OwnershipCoverageV1::for_module(&result.module, &exit_rows), ..result }),
                    ));
                }
                // The document lane reports its own verification: the
                // sealed-corridor domain arm inside `verification_result` is
                // corridor admission, which document publication does not
                // enforce (CATALOGED-CALL-EDGE-DOMAIN-D19).  Every other arm —
                // arity drift, structural/lifecycle checks — is covered by the
                // strict document verify here.
                let verified = FinalVerificationV1::document(&result.module, retained_root.as_ref(), &exit_rows);
                require_published_pass(&verified, &mut failed)?;
                let prepared = session
                    .prepare_external_commit()
                    .map_err(|error| error.to_string())?;
                let view = view.bind_finalized_root_handoff(retained_root.as_ref())?
                    .bind_final_verification(&verified)?;
                let output = consume(&view, verified.result())?;
                Ok((prepared, NormalPublishedCompileOutcome::Consumed(output)))
            },
        )
    }
}

#[cfg(test)]
#[path = "normal_default_pipeline_tests.rs"]
mod tests;

#[cfg(test)]
mod test_fixtures {
    use super::*;

    impl NormalCompileRequestV1 {
        pub fn for_llvm_source(
            ast: ASTNode,
            source_file: Option<&str>,
            imports: HashMap<String, String>,
        ) -> Result<Self, RejectedNormalProgramCompileRequestV1> {
            Self::new(
                ast,
                source_file,
                imports,
                NormalCompileAdmissionV1::PreparedSourceWithImports(
                    NormalPreparedSourceCallerV1::LlvmSourceCompiler,
                ),
            )
        }
    }
}

/// Confirm the retained root's recorded null comparisons against the finished
/// compatibility module before its handoff is released. The caller has
/// strict-verified this same module; a mismatch returns its diagnostic.
fn proven_null_comparisons_v1(
    module: &crate::mir::MirModule,
    retained_root: Option<&crate::mir::finalized_root_handoff::FinalizedRootHandoffV1>,
) -> Result<crate::mir::finalized_root_handoff::ProvenNullComparisonsV1, String> {
    let Some(source) = retained_root.and_then(|root| root.root_source()) else {
        return Ok(Default::default());
    };
    source.proven_null_comparisons_v1(module)
}
