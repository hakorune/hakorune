// Compiled-stage1 route table and local probes for using_resolver,
// BuildBox and llvm backend string-module dispatch helpers.
// Keep it internal-only and do not let it grow into a general semantic owner.

use crate::plugin::{materialize_owned_string, owned_string_from_handle};
use std::sync::OnceLock;

#[path = "module_string_dispatch/build_surrogate.rs"]
mod build_surrogate;
#[path = "module_string_dispatch/compat/llvm_backend_surrogate.rs"]
mod llvm_backend_surrogate;

const USING_RESOLVER_BOX_MODULE: &str = "lang.compiler.entry.using_resolver_box";
const USING_RESOLVER_MODULE: &str = "lang.compiler.entry.using_resolver";
const STAGE1_MODULE_DISPATCH_TAG: &str = "[stage1/module_dispatch]";

#[inline(always)]
fn trace_log_args(args: std::fmt::Arguments<'_>) {
    static TRACE_ENABLED: OnceLock<bool> = OnceLock::new();
    if crate::env_flags::stage1_module_dispatch_trace_cached(&TRACE_ENABLED) {
        eprintln!("{}", args);
    }
}

#[derive(Clone, Copy)]
pub(super) struct DispatchRoute {
    pub(super) module: &'static str,
    pub(super) method: &'static str,
    pub(super) action: DispatchAction,
}

#[derive(Clone, Copy)]
pub(super) enum DispatchAction {
    ReturnEmptyString,
}

const DISPATCH_ROUTES: [DispatchRoute; 2] = [
    DispatchRoute {
        module: USING_RESOLVER_BOX_MODULE,
        method: "resolve_for_source",
        action: DispatchAction::ReturnEmptyString,
    },
    DispatchRoute {
        module: USING_RESOLVER_MODULE,
        method: "resolve_for_source",
        action: DispatchAction::ReturnEmptyString,
    },
];

pub(crate) fn try_dispatch(
    recv_handle: i64,
    method_name: &str,
    arg_count: i64,
    arg1: i64,
    arg2: i64,
) -> Option<i64> {
    let module_name = owned_string_from_handle(recv_handle)?;
    trace_log_args(format_args!(
        "{} probe module={} method={} argc={}",
        STAGE1_MODULE_DISPATCH_TAG, module_name, method_name, arg_count
    ));

    if let Some(result) =
        build_surrogate::try_dispatch(&module_name, method_name, arg_count, arg1, arg2)
    {
        trace_log_args(format_args!(
            "{} hit build_surrogate module={} method={}",
            STAGE1_MODULE_DISPATCH_TAG, module_name, method_name
        ));
        return Some(result);
    }

    if let Some(result) =
        llvm_backend_surrogate::try_dispatch(&module_name, method_name, arg_count, arg1, arg2)
    {
        trace_log_args(format_args!(
            "{} hit llvm_backend_surrogate module={} method={}",
            STAGE1_MODULE_DISPATCH_TAG, module_name, method_name
        ));
        return Some(result);
    }


    for route in DISPATCH_ROUTES {
        if module_name == route.module && method_name == route.method {
            trace_log_args(format_args!(
                "{} hit module module={} method={}",
                STAGE1_MODULE_DISPATCH_TAG, route.module, route.method
            ));
            return match route.action {
                DispatchAction::ReturnEmptyString => Some(materialize_owned_string(String::new())),
            };
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_route_returns_none() {
        let recv = materialize_owned_string("lang.compiler.unknown".to_owned());
        assert_eq!(try_dispatch(recv, "resolve_for_source", 0, 0, 0), None);
    }

    #[test]
    fn using_resolver_route_returns_empty_string_handle() {
        let recv = materialize_owned_string(USING_RESOLVER_MODULE.to_owned());
        let out = try_dispatch(recv, "resolve_for_source", 0, 0, 0).expect("dispatch result");
        assert_eq!(
            owned_string_from_handle(out).expect("result string handle"),
            ""
        );
    }

}
