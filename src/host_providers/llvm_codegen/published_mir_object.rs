//! Canonical published-MIR object ingress for the first backend cohort.
//!
//! Static V2 retains one parsed body across query, frame planning and compile.
//! Published targets/sites remain typed rows; failures never retry a legacy route.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[cfg(test)]
use crate::mir::emit_lifecycle_physical_abi_json;
use crate::mir::function::{PublishedConsumerV1, PublishedMirBackendView};
#[cfg(test)]
use crate::mir::function::PublishedStaticMethodRouteV1;

use super::{
    boundary_default_object_opts, capi_transport, host_tools::HostToolsV1,
    lifecycle_invocation::LifecycleInvocationInputV1,
    runtime_abi_descriptor::LifecycleRuntimeSessionV1,
    runtime_directory::{RuntimeDirectoryV1, LEGACY_RUNTIME_ARCHIVE, LIFECYCLE_RUNTIME_ARCHIVE},
    transport_io,
};

/// Compile the published view when it contains a selected typed row.  A
/// compatibility-only module returns `Ok(false)` so its explicit caller can
/// remain in control; no semantic fallback is performed here.
#[cfg(any(test, feature = "llvm-boundary"))]
pub(crate) fn try_compile_published_static_method_object(
    module: &crate::mir::MirModule,
    obj_out: &str,
    runtime: &RuntimeDirectoryV1,
    tools: &HostToolsV1,
) -> Result<bool, String> {
    let view = PublishedMirBackendView::try_new(module)
        .map_err(|error| format!("published MIR backend admission failed: {error}"))?;
    try_compile_published_view_object(&view, obj_out, runtime, tools)
}

pub(crate) fn try_compile_published_view_object(
    view: &PublishedMirBackendView<'_>,
    obj_out: &str,
    runtime: &RuntimeDirectoryV1,
    tools: &HostToolsV1,
) -> Result<bool, String> {
    if !select_published_route(view)? {
        return Ok(false);
    }
    let session = select_lifecycle_session(view, runtime)?;
    compile_published_view_object(view, obj_out, session.as_ref(), tools)?;
    Ok(true)
}

/// Read the compiler's one consumer selection. A retained Script Array root
/// is admitted by its completed physical input below; a callable lifecycle
/// consumer first passes the typed Array capability.
fn select_published_route(view: &PublishedMirBackendView<'_>) -> Result<bool, String> {
    let consumer = view.selected_consumer_v1();
    if matches!(consumer, PublishedConsumerV1::LifecycleV4 | PublishedConsumerV1::AwaitingLifecycleAdmission)
        && view.retained_script_array().is_none()
    {
        crate::mir::typed_array_backend_capability::enforce_typed_array_backend_supported(
            view.module(),
            "ny-llvmc-obj",
        )?;
    }
    match consumer {
        PublishedConsumerV1::LifecycleV4 | PublishedConsumerV1::StaticV2 => Ok(true),
        PublishedConsumerV1::Compatibility => Ok(false),
        PublishedConsumerV1::AwaitingLifecycleAdmission | PublishedConsumerV1::NoConsumer => Err(
            "[freeze:contract][published-mir-backend-object] UnsupportedBeforeObject: canonical call family has no selected-C consumer".to_owned(),
        ),
    }
}

fn select_lifecycle_session(
    view: &PublishedMirBackendView<'_>,
    runtime: &RuntimeDirectoryV1,
) -> Result<Option<LifecycleRuntimeSessionV1>, String> {
    if view.selected_consumer_v1() != PublishedConsumerV1::LifecycleV4 {
        return Ok(None);
    }
    required_lifecycle_session(runtime).map(Some)
}

/// The lifecycle archive of the resolved directory, checked once for target,
/// ABI and entry by the session; the same archive is then physicalized
/// against and linked.
fn required_lifecycle_session(runtime: &RuntimeDirectoryV1) -> Result<LifecycleRuntimeSessionV1, String> {
    LifecycleRuntimeSessionV1::select(runtime.archive(
        LIFECYCLE_RUNTIME_ARCHIVE,
        "published lifecycle ingress requires an explicit runtime directory (--emit-exe-nyrt)",
    )?)
}

fn prepare_portable_string_program<'session>(
    root: &crate::mir::MirFunction,
    session: &'session LifecycleRuntimeSessionV1,
) -> Result<LifecycleInvocationInputV1<'static, 'session>, String> {
    let physical = crate::mir::issue_portable_string_input(root)?;
    LifecycleInvocationInputV1::bind_portable_string(physical, session)
}

fn compile_portable_string_object(
    root: &crate::mir::MirFunction,
    output: &Path,
    session: &LifecycleRuntimeSessionV1,
    tools: &HostToolsV1,
) -> Result<(), String> {
    let input = prepare_portable_string_program(root, session)?;
    let opts = boundary_default_object_opts(None, None, None, None);
    capi_transport::compile_published_lifecycle_physical_v4(&input, output, &opts, tools)
}

pub(crate) fn emit_portable_string_exe(
    verified_root: &crate::runner::VerifiedSeedRootV1,
    exe_out: &str,
    runtime: &RuntimeDirectoryV1,
    tools: &HostToolsV1,
    extra_libs: Option<&str>,
) -> Result<(Duration, Duration), String> {
    let object_path = format!("{exe_out}.published-static-method.o");
    let result = (|| {
        let physical_start = Instant::now();
        let session = required_lifecycle_session(runtime)?;
        compile_portable_string_object(verified_root.function(), Path::new(&object_path), &session, tools)?;
        let physical_time = physical_start.elapsed();
        let link_start = Instant::now();
        super::link_object_capi_v2(
            Path::new(&object_path),
            Path::new(exe_out),
            session.runtime_archive(),
            tools,
            extra_libs,
        )?;
        Ok((physical_time, link_start.elapsed()))
    })();
    let _ = std::fs::remove_file(&object_path);
    result
}

fn compile_published_view_object<'session>(
    view: &PublishedMirBackendView<'_>,
    obj_out: &str,
    lifecycle_session: Option<&'session LifecycleRuntimeSessionV1>,
    tools: &HostToolsV1,
) -> Result<Option<&'session Path>, String> {
    compile_published_view_artifact(view, obj_out, lifecycle_session, false, tools)
}

enum PublishedProgram<'module, 'session> {
    Lifecycle(LifecycleInvocationInputV1<'module, 'session>),
    StaticV2(String),
}

fn prepare_published_view_program<'module, 'session>(
    view: &PublishedMirBackendView<'module>,
    lifecycle_session: Option<&'session LifecycleRuntimeSessionV1>,
    for_process: bool,
) -> Result<PublishedProgram<'module, 'session>, String> {
    if view.selected_consumer_v1() == PublishedConsumerV1::LifecycleV4 {
        if view.retained_script_array().is_none() {
            crate::mir::typed_array_backend_capability::enforce_typed_array_backend_supported(
                view.module(),
                "ny-llvmc-obj",
            )?;
        }
        let session = lifecycle_session
            .ok_or("published lifecycle object ingress requires an explicit runtime session")?;
        // The portable root has no layout obligations. Other source cohorts
        // still use the finalized physical ABI input and its source checks;
        // a source counted Array always keeps its source publication check.
        if view.lifecycle_storage_profile().is_some_and(|profile| profile.wire_id() == 1) {
            if let Some(root) = crate::mir::public_seed_profile::root(view.module())
                .filter(|root| !crate::mir::public_seed_profile::uses_extended_text(root)
                    && !crate::mir::ownership_ssa::contains_counted_box_v1(root))
            {
                if !view
                    .retained_root()
                    .is_some_and(|retained| std::ptr::eq(retained, root))
                {
                    return Err(
                        "[freeze:contract][published-lifecycle/portable-string-root-drift]".into(),
                    );
                }
                return prepare_portable_string_program(root, session).map(PublishedProgram::Lifecycle);
            }
        }
        // The artifact lane's Fit issued and checked this input; the consumer
        // takes it, or shows the refusal the Fit met first. A view no lane
        // admitted has no selected lifecycle consumer and is not projected again.
        let input = view.fit_input_v1().ok_or_else(|| {
            "[freeze:contract][published-mir-backend-object] UnsupportedBeforeObject: canonical call family has no selected-C consumer".to_owned()
        })??;
        return LifecycleInvocationInputV1::bind(input, session).map(PublishedProgram::Lifecycle);
    }
    crate::mir::backend_capability::enforce_published_backend_supported(view, "ny-llvmc-obj")?;
    crate::runner::mir_json_emit::emit_published_body(view, for_process)
        .map(PublishedProgram::StaticV2)
}

fn compile_published_view_artifact<'session>(
    view: &PublishedMirBackendView<'_>,
    obj_out: &str,
    lifecycle_session: Option<&'session LifecycleRuntimeSessionV1>,
    for_process: bool,
    tools: &HostToolsV1,
) -> Result<Option<&'session Path>, String> {
    let output = Path::new(obj_out);
    match prepare_published_view_program(view, lifecycle_session, for_process)? {
        PublishedProgram::Lifecycle(input) => {
            let opts = boundary_default_object_opts(None, None, None, None);
            capi_transport::compile_published_lifecycle_physical_v4(&input, output, &opts, tools)?;
            Ok(Some(input.runtime_archive()))
        }
        PublishedProgram::StaticV2(body) => {
            transport_io::ensure_backend_output_parent(output);
            let opts = boundary_default_object_opts(Some(output.to_path_buf()), None, None, None);
            capi_transport::compile_published_static_v2(view, &body, output, &opts, tools)?;
            Ok(None)
        }
    }
}

pub(crate) fn dump_published_view_exe_program(
    view: &PublishedMirBackendView<'_>,
    out: &Path,
    runtime: &RuntimeDirectoryV1,
) -> Result<Option<&'static str>, String> {
    if !select_published_exe_route(view)? {
        return Ok(None);
    }
    let (_, lifecycle_session) = prepare_published_exe_runtime(view, runtime)?;
    let program = prepare_published_view_program(view, lifecycle_session.as_ref(), true)?;
    let (bytes, kind) = match &program {
        PublishedProgram::Lifecycle(input) => (input.serialize()?, "lifecycle-v4"),
        PublishedProgram::StaticV2(body) => (std::borrow::Cow::Borrowed(body.as_str()), "static-v2"),
    };
    std::fs::write(out, bytes.as_bytes())
        .map_err(|error| format!("physical program write failed: {error}"))?;
    Ok(Some(kind))
}

fn select_published_exe_route(view: &PublishedMirBackendView<'_>) -> Result<bool, String> {
    if !select_published_route(view)? {
        return Ok(false);
    }
    if view.selected_consumer_v1() == PublishedConsumerV1::StaticV2 {
        crate::mir::backend_capability::enforce_published_backend_supported(
            view,
            "ny-llvmc-exe",
        )?;
    }
    Ok(true)
}

/// The runtime an executable route links, chosen by the selected consumer:
/// V4 takes the lifecycle session (target, ABI and entry checked); static-v2
/// takes the legacy archive, which must exist (not an ABI check). The dump
/// and the executable of one program take the same archive.
fn prepare_published_exe_runtime(
    view: &PublishedMirBackendView<'_>,
    runtime: &RuntimeDirectoryV1,
) -> Result<(Option<PathBuf>, Option<LifecycleRuntimeSessionV1>), String> {
    let required = crate::mir::backend_capability::RUNTIME_DIRECTORY_REQUIRED_V1;
    if view.selected_consumer_v1() == PublishedConsumerV1::LifecycleV4 {
        let session = LifecycleRuntimeSessionV1::select(runtime.archive(LIFECYCLE_RUNTIME_ARCHIVE, required)?)?;
        return Ok((None, Some(session)));
    }
    Ok((Some(runtime.existing_archive(LEGACY_RUNTIME_ARCHIVE, required)?), None))
}

/// Emit and link one canonical published-call module. `false` means the
/// module has no selected-family call and must use its explicit compatibility
/// caller; `true` means the typed path owned the emission.
#[cfg(any(test, feature = "llvmlite-compat"))]
pub(crate) fn emit_published_static_method_exe(
    module: &crate::mir::MirModule,
    exe_out: &str,
    runtime: &RuntimeDirectoryV1,
    tools: &HostToolsV1,
    extra_libs: Option<&str>,
) -> Result<bool, String> {
    let view = PublishedMirBackendView::try_new(module)
        .map_err(|error| format!("published MIR backend admission failed: {error}"))?;
    emit_published_view_exe(&view, exe_out, runtime, tools, extra_libs)
}

pub(crate) fn emit_published_view_exe(
    view: &PublishedMirBackendView<'_>,
    exe_out: &str,
    runtime: &RuntimeDirectoryV1,
    tools: &HostToolsV1,
    extra_libs: Option<&str>,
) -> Result<bool, String> {
    if !select_published_exe_route(view)? {
        return Ok(false);
    }
    let object_path = format!("{}.published-static-method.o", exe_out);
    let result = (|| {
        let (legacy_archive, lifecycle_session) = prepare_published_exe_runtime(view, runtime)?;
        let compiled =
            compile_published_view_artifact(view, &object_path, lifecycle_session.as_ref(), true, tools)?;
        let archive = compiled
            .or(legacy_archive.as_deref())
            .ok_or("[freeze:contract][published-mir-backend-object] executable route has no runtime archive")?;
        super::link_object_capi_v2(
            Path::new(&object_path),
            Path::new(exe_out),
            archive,
            tools,
            extra_libs,
        )?;
        Ok(true)
    })();
    let _ = std::fs::remove_file(&object_path);
    result
}

#[cfg(all(test, feature = "plugins"))]
#[path = "published_mir_object_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "published_array_source_tests.rs"]
mod array_source_tests;

#[cfg(all(test, feature = "plugins"))]
#[path = "published_native_array_c_tests.rs"]
mod native_array_c_tests;

#[cfg(all(test, feature = "plugins"))]
#[path = "published_map_source_tests.rs"]
mod map_source_tests;

#[cfg(all(test, feature = "plugins"))]
#[path = "published_map_four_owner_tests.rs"]
mod map_four_owner_tests;

#[cfg(all(test, feature = "plugins"))]
#[path = "published_map_consumer_tests.rs"]
mod map_consumer_tests;

#[cfg(all(test, feature = "plugins"))]
#[path = "published_map_read_tests.rs"]
mod map_read_tests;

#[cfg(all(test, feature = "plugins"))]
#[path = "published_map_array_source_tests.rs"]
mod map_array_source_tests;

#[cfg(all(test, feature = "plugins"))]
#[path = "published_static_map_tests.rs"]
mod static_map_tests;
