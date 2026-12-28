//! Structural validation of the SAME complete End body; source correspondence
//! and permission remain with the lifecycle owner and finished bindings.
use crate::mir::instruction::{ObjectEndStepV1 as Step, FieldResidenceEndModeV1 as Mode};
use crate::mir::MirModule;
use hakorune_mir_defs::{CanonicalFieldRefV1, CanonicalObjectIdV1};

fn releasable(module: &MirModule, object: CanonicalObjectIdV1) -> bool {
    module.canonical_object_definition(object)
        .is_some_and(|row| row.destruction_disposition().has_no_hook())
}

pub(super) fn check_placements(module: &MirModule) -> Result<(), String> {
    module.validate_direct_object_placements()
}

pub(in crate::mir) fn check(module: &MirModule, object: CanonicalObjectIdV1, end: &[Step]) -> bool {
    // A valid subset is not a complete End. Equality also retains the original
    // canonical fields, modes, reverse order, cardinality and outer-last law.
    steps(module, object).is_some_and(|required| end == required)
}

/// The one teardown order of an object: every owned field end, newest first,
/// then the outer release. The whole-object End and the ownership walk of the
/// separate field ends both read it.
pub(in crate::mir) fn steps(module: &MirModule, object: CanonicalObjectIdV1) -> Option<Vec<Step>> {
    if !releasable(module, object) { return None; }
    let definition = module.canonical_object_definition(object).expect("checked above");
    let mut required = Vec::new();
    for (ordinal, row) in definition.fields().iter().enumerate() {
        if row.is_weak { continue; }
        let field = CanonicalFieldRefV1::from_declaration_ordinal(object, ordinal)?;
        let step = if module.canonical_array_field(field) {
            Step::FieldResidence { field, mode: Mode::ArrayResidence }
        } else if definition.is_dynamic_slot_field(ordinal) {
            if !super::dynamic_field(module, field) { return None; }
            Step::FieldResidence { field, mode: Mode::DynamicResidence }
        } else if row.declared_type_name.as_deref().and_then(
            crate::mir::declared_type_storage::exact_numeric_storage_for_declared_type).is_some() {
            continue;
        } else {
            let child = module.canonical_object_field_child_v1(field)
                .filter(|child| releasable(module, *child))?;
            Step::ObjectField { field, child }
        };
        required.push(step);
    }
    required.reverse();
    required.push(Step::ReleaseOuter);
    Some(required)
}
