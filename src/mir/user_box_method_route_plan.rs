/*!
 * MIR value-type publication from user-box parameter and field origins.
 */

use std::collections::BTreeMap;

mod convergence;
mod origin_inference;
mod return_shape;
mod target_collection;
mod value_type_publish;


use crate::mir::MirModule;
#[cfg(test)]
use crate::mir::{BasicBlockId, Callee, MirFunction, MirType, ValueId};

type ParamBoxOriginKey = (String, usize);
pub(super) type ParamBoxOriginMap = BTreeMap<ParamBoxOriginKey, BoxOriginInference>;
type FieldBoxOriginKey = (String, String);
pub(super) type FieldBoxOriginMap = BTreeMap<FieldBoxOriginKey, BoxOriginInference>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum BoxOriginInference {
    Known(String),
    Conflict,
}

pub fn refresh_module_user_box_method_routes(module: &mut MirModule) -> bool {
    convergence::refresh_module_user_box_method_routes_fixpoint(module)
}

#[cfg(test)]
#[path = "user_box_method_route_plan/tests/mod.rs"]
mod tests;
