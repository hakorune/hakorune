//! The exact header profile a free static callable must have for the App Main
//! resolver to record that such a helper exists.

use super::CallableHeaderSyntaxViewV1;

/// `i64` and `MapBox` formals and, when annotated, a physical result
/// spelling. A zero-parameter header is admitted only without a result
/// annotation. A top-level source function is receiver-less even though its
/// AST flag is not the static-box method flag, so it does not require one.
pub(super) fn is_app_main_free_static_profile_v1(
    view: CallableHeaderSyntaxViewV1<'_>,
    require_static: bool,
) -> bool {
    if (require_static && !view.is_static())
        || view.name() == "main"
        || view.name().contains('/')
        || view.is_override()
        || !view.metadata_is_empty()
        || (view.params().is_empty() && view.return_type_name().is_some())
        || view.params().len() != view.param_decls().len()
        || u32::try_from(view.params().len()).is_err()
    {
        return false;
    }
    let exact_params = view.params().iter().zip(view.param_decls()).all(|(name, declaration)| {
        declaration.name == *name
            && matches!(declaration.declared_type_name.as_deref(), Some("i64" | "MapBox"))
    });
    exact_params
        && view.return_type_name().map_or(true, |name| {
            crate::mir::exact_trivial_scalar_abi::DeclaredResultKindV1::classify_physical_return(name, None)
                .is_some()
        })
}

#[cfg(test)]
#[path = "callable_header_profile_tests.rs"]
mod tests;
