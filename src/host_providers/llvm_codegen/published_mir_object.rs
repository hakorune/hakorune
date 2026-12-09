//! Canonical published-MIR object ingress for the first backend cohort.
//!
//! Static V2 retains one parsed body across query, frame planning and compile.
//! Published targets/sites remain typed rows; failures never retry a legacy route.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[cfg(test)]
use crate::mir::emit_lifecycle_physical_abi_json;
use crate::mir::function::{PublishedMirBackendView, PublishedStaticMethodRouteV1};
use crate::mir::MirModule;

use super::{
    boundary_default_object_opts, capi_transport, lifecycle_invocation::LifecycleInvocationInputV1,
    runtime_abi_descriptor::LifecycleRuntimeSessionV1, transport_io,
};

/// Compile the published view when it contains a selected typed row.  A
/// compatibility-only module returns `Ok(false)` so its explicit caller can
/// remain in control; no semantic fallback is performed here.
pub(crate) fn try_compile_published_static_method_object(
    module: &MirModule,
    obj_out: &str,
) -> Result<bool, String> {
    let view = PublishedMirBackendView::try_new(module)
        .map_err(|error| format!("published MIR backend admission failed: {error}"))?;
    try_compile_published_view_object(&view, obj_out, None)
}

pub(crate) fn try_compile_published_view_object(
    view: &PublishedMirBackendView<'_>,
    obj_out: &str,
    nyrt_dir: Option<&str>,
) -> Result<bool, String> {
    if !select_published_route(view)? {
        return Ok(false);
    }
    let session = select_lifecycle_session(view, nyrt_dir)?;
    compile_published_view_object(view, obj_out, session.as_ref())?;
    Ok(true)
}

// Retained Script is admitted by its completed physical input below. The view's
// callable route does not grant or deny this separately retained root cohort.
fn select_published_route(view: &PublishedMirBackendView<'_>) -> Result<bool, String> {
    if view.retained_script_array().is_some() {
        return Ok(true);
    }
    if view.has_lifecycle_instructions() {
        crate::mir::typed_array_backend_capability::enforce_typed_array_backend_supported(
            view.module(),
            "ny-llvmc-obj",
        )?;
    }
    match view.route() {
        PublishedStaticMethodRouteV1::CanonicalTyped => Ok(true),
        PublishedStaticMethodRouteV1::ExplicitCompatibility => Ok(false),
        PublishedStaticMethodRouteV1::UnsupportedBeforeObject => Err(
            "[freeze:contract][published-mir-backend-object] UnsupportedBeforeObject: canonical call family has no selected-C consumer".to_owned(),
        ),
    }
}

fn select_lifecycle_session(
    view: &PublishedMirBackendView<'_>,
    nyrt_dir: Option<&str>,
) -> Result<Option<LifecycleRuntimeSessionV1>, String> {
    if !view.has_lifecycle_instructions() {
        return Ok(None);
    }
    required_lifecycle_session(nyrt_dir).map(Some)
}

fn required_lifecycle_session(nyrt_dir: Option<&str>) -> Result<LifecycleRuntimeSessionV1, String> {
    let directory = nyrt_dir.ok_or(
        "published lifecycle ingress requires an explicit runtime directory (--emit-exe-nyrt)",
    )?;
    LifecycleRuntimeSessionV1::select(PathBuf::from(directory).join("libnyash_lifecycle_kernel.a"))
}

fn compile_portable_string_object(
    root: &crate::mir::MirFunction,
    output: &Path,
    session: &LifecycleRuntimeSessionV1,
) -> Result<(), String> {
    let physical = crate::mir::issue_portable_string_input(root)?;
    let input = LifecycleInvocationInputV1::bind_portable_string(physical, session)?;
    let opts = boundary_default_object_opts(None, None, None, None);
    capi_transport::compile_published_lifecycle_physical_v4(&input, output, &opts)
}

pub(crate) fn emit_portable_string_exe(
    verified_root: &crate::mir::MirFunction,
    exe_out: &str,
    nyrt_dir: Option<&str>,
    extra_libs: Option<&str>,
) -> Result<(Duration, Duration), String> {
    let object_path = format!("{exe_out}.published-static-method.o");
    let result = (|| {
        let physical_start = Instant::now();
        let session = required_lifecycle_session(nyrt_dir)?;
        compile_portable_string_object(verified_root, Path::new(&object_path), &session)?;
        let physical_time = physical_start.elapsed();
        let link_start = Instant::now();
        super::link_object_capi_v2(
            Path::new(&object_path),
            Path::new(exe_out),
            session.runtime_archive(),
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
) -> Result<Option<&'session Path>, String> {
    compile_published_view_artifact(view, obj_out, lifecycle_session, false)
}

fn compile_published_view_artifact<'session>(
    view: &PublishedMirBackendView<'_>,
    obj_out: &str,
    lifecycle_session: Option<&'session LifecycleRuntimeSessionV1>,
    for_process: bool,
) -> Result<Option<&'session Path>, String> {
    if view.has_lifecycle_instructions() {
        if view.retained_script_array().is_none() {
            crate::mir::typed_array_backend_capability::enforce_typed_array_backend_supported(
                view.module(),
                "ny-llvmc-obj",
            )?;
        }
        let session = lifecycle_session
            .ok_or("published lifecycle object ingress requires an explicit runtime session")?;
        // The portable root has no layout obligations. Other source cohorts
        // still use the finalized physical ABI input and its source checks.
        if view.lifecycle_storage_profile().is_some_and(|profile| profile.wire_id() == 1) {
            if let Some(root) = crate::mir::portable_string::root(view.module())
                .filter(|root| !crate::mir::portable_string::uses_extended_text(root))
            {
                if !view
                    .retained_root()
                    .is_some_and(|retained| std::ptr::eq(retained, root))
                {
                    return Err(
                        "[freeze:contract][published-lifecycle/portable-string-root-drift]".into(),
                    );
                }
                compile_portable_string_object(root, Path::new(obj_out), session)?;
                return Ok(Some(session.runtime_archive()));
            }
        }
        let input = view.issue_lifecycle_physical_abi_input()?;
        crate::mir::backend_capability::enforce_published_lifecycle_backend_supported(
            view, &input,
        )?;
        let input = LifecycleInvocationInputV1::bind(input, session)?;
        let opts = boundary_default_object_opts(None, None, None, None);
        capi_transport::compile_published_lifecycle_physical_v4(&input, Path::new(obj_out), &opts)?;
        return Ok(Some(input.runtime_archive()));
    }
    crate::mir::backend_capability::enforce_published_backend_supported(view, "ny-llvmc-obj")?;
    let body = if for_process {
        crate::runner::mir_json_emit::emit_published_exe_body(view)?
    } else {
        crate::runner::mir_json_emit::emit_published_view_body(view)?
    };
    let output = PathBuf::from(obj_out);
    transport_io::ensure_backend_output_parent(&output);
    let opts = boundary_default_object_opts(Some(output.clone()), None, None, None);
    let result = capi_transport::compile_published_static_v2(view, &body, &output, &opts);
    result.map(|()| None)
}

/// Emit and link one canonical published-call module. `false` means the
/// module has no selected-family call and must use its explicit compatibility
/// caller; `true` means the typed path owned the emission.
pub(crate) fn emit_published_static_method_exe(
    module: &MirModule,
    exe_out: &str,
    nyrt_dir: Option<&str>,
    extra_libs: Option<&str>,
) -> Result<bool, String> {
    let view = PublishedMirBackendView::try_new(module)
        .map_err(|error| format!("published MIR backend admission failed: {error}"))?;
    emit_published_view_exe(&view, exe_out, nyrt_dir, extra_libs)
}

pub(crate) fn emit_published_view_exe(
    view: &PublishedMirBackendView<'_>,
    exe_out: &str,
    nyrt_dir: Option<&str>,
    extra_libs: Option<&str>,
) -> Result<bool, String> {
    if !select_published_route(view)? {
        return Ok(false);
    }
    if !view.has_lifecycle_instructions() {
        crate::mir::backend_capability::enforce_published_backend_supported(
            view,
            "ny-llvmc-exe",
        )?;
    }
    let object_path = format!("{}.published-static-method.o", exe_out);
    let result = (|| {
        let runtime_dir = nyrt_dir
            .ok_or("published EXE requires an explicit runtime directory (--emit-exe-nyrt)")?;
        let lifecycle_session = select_lifecycle_session(view, Some(runtime_dir))?;
        let legacy_archive = PathBuf::from(runtime_dir).join("libnyash_kernel.a");
        let archive =
            compile_published_view_artifact(view, &object_path, lifecycle_session.as_ref(), true)?
                .unwrap_or(&legacy_archive);
        super::link_object_capi_v2(
            Path::new(&object_path),
            Path::new(exe_out),
            archive,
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
