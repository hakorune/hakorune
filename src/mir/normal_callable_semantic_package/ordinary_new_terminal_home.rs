//! Borrow-only source join for terminal Home field reads.
//! The parent owns candidate selection; no definition or field facts escape.
use super::*;
use crate::mir::builder::SelectedNormalCallableKeyV1;
use hakorune_mir_defs::SameModuleCallableNamespaceV1;

#[path = "ordinary_new_expression_field_root_source.rs"]
mod expression_root;
pub(in crate::mir::normal_callable_semantic_package) use expression_root::ExpressionFieldRootSourceV1;

pub(super) fn candidates_for_home<'a>(
    candidates: &'a [OrdinaryNewCandidate],
    home: BindingRefV1,
    acquisition: Option<&'a OwnedExprSiteV1>,
) -> impl Iterator<Item = &'a OrdinaryNewCandidate> {
    candidates.iter().filter(move |candidate| {
        candidate.destination == home && acquisition.is_none_or(|site| candidate.site == *site)
    })
}

pub(super) fn initialized_integer_field(
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    candidates: &[OrdinaryNewCandidate],
    home: BindingRefV1,
    acquisition: Option<&OwnedExprSiteV1>,
    field: &str,
) -> Result<Option<hakorune_mir_defs::CanonicalFieldRefV1>, OrdinaryNewCoSealIssueV1> {
    let mut matching = candidates_for_home(candidates, home, acquisition);
    let Some(candidate) = matching.next() else {
        return Ok(None);
    };
    if matching.next().is_some() {
        return Err(OrdinaryNewCoSealIssueV1::InitializerBindingMismatch {
            site: candidate.site.clone(),
        });
    }
    // Unavailable construction (including overrides) remains a retained descriptor.
    let Ok(plan) = &candidate.construction else {
        return Ok(None);
    };
    let lookup_error = |error| OrdinaryNewCoSealIssueV1::ConstructorLookup {
        site: candidate.site.clone(),
        class: candidate.class.clone(),
        error,
    };
    constructors
        .with_source_object_definition(&candidate.box_source, |object, definition| {
            if plan.object() != object {
                return Err(lookup_error(
                    InstanceConstructorBirthLookupErrorV1::ParentSourceMismatch,
                ));
            }
            let mut fields = definition
                .fields()
                .iter()
                .enumerate()
                .filter(|(_, row)| row.name == field);
            let Some((ordinal, declaration)) = fields.next() else {
                return Ok(None);
            };
            if fields.next().is_some()
                || declaration.is_weak
                || declaration.declared_type_name.as_deref() != Some("i64")
            {
                return Ok(None);
            }
            hakorune_mir_defs::CanonicalFieldRefV1::from_declaration_ordinal(object, ordinal)
                .map(Some)
                .ok_or_else(|| {
                    lookup_error(InstanceConstructorBirthLookupErrorV1::ObjectDefinitionMissing)
                })
        })
        .map_err(lookup_error)?
}

/// Entry-loan receiver proof shared by the readiness probe and the
/// verified walk: the declaration's own box source row, resolved through
/// the selected callable's ordinary-box coverage. `None` when the owner
/// is not an instance-box method or carries no entry loan.
pub(in crate::mir::normal_callable_semantic_package) fn entry_receiver_box_proof<'a>(
    selected: &crate::mir::normal_callable_semantic_package::selected_mapping::VerifiedSelectedCallableBatchMapV1,
    batch: &'a crate::mir::callable_semantic_batch::VerifiedResolvedCallableSemanticBatchV1,
    entry_home: Option<&crate::mir::resolved_semantics::VerifiedInstanceEntryHomeLoanV1>,
    batch_slot: u32,
) -> Option<(BindingRefV1, &'a crate::parser::ParserOrdinaryBoxSourceRowV1)> {
    let owner_box = selected
        .keys()
        .filter_map(|selected_key| {
            let SelectedNormalCallableKeyV1::Cataloged(key) = selected_key else {
                return None;
            };
            (selected.batch_slot(selected_key) == Some(batch_slot)
                && key.namespace() == SameModuleCallableNamespaceV1::InstanceBoxMethod)
            .then(|| key.owner())
        })
        .next()?;
    entry_home.and_then(|loan| {
        batch
            .ordinary_box_coverage()
            .row_for(owner_box)
            .ok()
            .flatten()
            .map(|row| (loan.receiver(), row))
    })
}

/// Shared entry-receiver field lookup: `home` must be the sole entry
/// loan's receiver binding owned by this declaration — the field is then
/// proven on this declaration's own box source definition. `scalar`
/// alone decides the declared-type contract; weak and duplicate
/// declarations stay unproven either way.
fn entry_receiver_field(
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    receiver: Option<(BindingRefV1, &crate::parser::ParserOrdinaryBoxSourceRowV1)>,
    site: &OwnedExprSiteV1,
    home: BindingRefV1,
    field: &str,
    scalar: impl FnOnce(Option<&str>) -> bool,
) -> Result<Option<hakorune_mir_defs::CanonicalFieldRefV1>, OrdinaryNewCoSealIssueV1> {
    let Some((receiver, box_source)) = receiver else {
        return Ok(None);
    };
    // The receiver arm admits only the entry loan's exact receiver root:
    // the sole Home ABI issuer bound `me` to this declaration's box.
    if home != receiver || receiver.owner() != site.owner() {
        return Ok(None);
    }
    let class: Box<str> = box_source.name().into();
    let lookup_error = |error| OrdinaryNewCoSealIssueV1::ConstructorLookup {
        site: site.clone(),
        class: class.clone(),
        error,
    };
    constructors
        .with_source_object_definition(box_source, |object, definition| {
            let mut fields = definition
                .fields()
                .iter()
                .enumerate()
                .filter(|(_, row)| row.name == field);
            let Some((ordinal, declaration)) = fields.next() else {
                return Ok(None);
            };
            if fields.next().is_some()
                || declaration.is_weak
                || !scalar(declaration.declared_type_name.as_deref())
            {
                return Ok(None);
            }
            hakorune_mir_defs::CanonicalFieldRefV1::from_declaration_ordinal(object, ordinal)
                .map(Some)
                .ok_or_else(|| {
                    lookup_error(InstanceConstructorBirthLookupErrorV1::ObjectDefinitionMissing)
                })
        })
        .map_err(lookup_error)?
}

/// Argument-position `receiver.field` proof for one selected `new` site.
///
/// Two disjoint families admit a read:
/// - the receiver's handle root is a claim-local selected `new` Home —
///   the existing `initialized_integer_field` provenance decides;
/// - the root is the sole entry loan's receiver binding — the field is
///   proven `i64` on this declaration's own box source definition.
///
/// Anything else returns `None`; the scanner names that row
/// `ArgumentNotTrivial`. No MIR type or runtime layout participates.
pub(super) fn argument_integer_field(
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    candidates: &[OrdinaryNewCandidate],
    site: &OwnedExprSiteV1,
    receiver: Option<(BindingRefV1, &crate::parser::ParserOrdinaryBoxSourceRowV1)>,
    home: BindingRefV1,
    field: &str,
) -> Result<Option<hakorune_mir_defs::CanonicalFieldRefV1>, OrdinaryNewCoSealIssueV1> {
    if let Some(field) = initialized_integer_field(constructors, candidates, home, None, field)? {
        return Ok(Some(field));
    }
    entry_receiver_field(constructors, receiver, site, home, field, |name| {
        name == Some("i64")
    })
}

/// Receiver-side scalar-field proof for `me.<field>` reads inside a
/// self-rooted field-write RHS. The entry loan's receiver root is proven
/// against this declaration's own box source; the numeric substrate's
/// integer-scalar name set (`usize` included) decides the contract —
/// argument-position `i64` admission is a separate authority and stays
/// unchanged.
pub(in crate::mir::normal_callable_semantic_package) fn receiver_scalar_field(
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    receiver: Option<(BindingRefV1, &crate::parser::ParserOrdinaryBoxSourceRowV1)>,
    site: &OwnedExprSiteV1,
    home: BindingRefV1,
    field: &str,
) -> Result<Option<hakorune_mir_defs::CanonicalFieldRefV1>, OrdinaryNewCoSealIssueV1> {
    entry_receiver_field(constructors, receiver, site, home, field, |name| {
        name.is_some_and(crate::mir::numeric_substrate::is_numeric_integer_type_name)
    })
}

/// Receiver-side array-field proof for `me.<field>` receivers of a `.set`
/// element write. The entry loan's receiver root is proven against this
/// declaration's own box source and the declared type must spell exactly
/// `ArrayBox`; any other receiver or element class stays outside admission.
pub(in crate::mir::normal_callable_semantic_package) fn receiver_array_field(
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    receiver: Option<(BindingRefV1, &crate::parser::ParserOrdinaryBoxSourceRowV1)>,
    site: &OwnedExprSiteV1,
    home: BindingRefV1,
    field: &str,
) -> Result<Option<hakorune_mir_defs::CanonicalFieldRefV1>, OrdinaryNewCoSealIssueV1> {
    let Some(field_ref) = entry_receiver_field(constructors, receiver, site, home, field, |_| true)? else { return Ok(None); };
    Ok(constructors.is_array_field(field_ref).map_err(|_| OrdinaryNewCoSealIssueV1::BatchLoan)?.then_some(field_ref))
}

/// Shared declared-field lookup on one proven box source row: the field
/// must be declared exactly once and non-weak. The result carries the
/// declared type name — possibly absent — alongside the canonical ref;
/// the caller alone classifies the result contract.
pub(in crate::mir::normal_callable_semantic_package) fn source_declared_field(
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    box_source: &crate::parser::ParserOrdinaryBoxSourceRowV1,
    site: &OwnedExprSiteV1,
    field: &str,
) -> Result<
    Option<(hakorune_mir_defs::CanonicalFieldRefV1, Option<String>)>,
    OrdinaryNewCoSealIssueV1,
> {
    let class: Box<str> = box_source.name().into();
    let lookup_error = |error| OrdinaryNewCoSealIssueV1::ConstructorLookup {
        site: site.clone(),
        class: class.clone(),
        error,
    };
    constructors
        .with_source_object_definition(box_source, |object, definition| {
            let mut fields = definition
                .fields()
                .iter()
                .enumerate()
                .filter(|(_, row)| row.name == field);
            let Some((ordinal, declaration)) = fields.next() else {
                return Ok(None);
            };
            if fields.next().is_some() || declaration.is_weak {
                return Ok(None);
            }
            match hakorune_mir_defs::CanonicalFieldRefV1::from_declaration_ordinal(object, ordinal) {
                Some(field) => Ok(Some((field, declaration.declared_type_name.clone()))),
                None => Err(lookup_error(
                    InstanceConstructorBirthLookupErrorV1::ObjectDefinitionMissing,
                )),
            }
        })
        .map_err(lookup_error)?
}

/// Local-initializer `receiver.field` read membership. Three disjoint
/// receiver provenances admit a read, each proven on its own class
/// authority — never a MIR type or runtime layout:
///
/// - `alias_class` — the receiver is a binding produced by an earlier
///   proven field read; its declared class resolves the box source row
///   directly through the package's ordinary-box coverage.
/// - a claim-local selected `new` Home — `home` is the candidate's
///   destination; the candidate's own box source decides, and the
///   canonical candidate object must equal the declaration's object. Birth
///   execution eligibility remains with the construction owner.
/// - the sole entry loan's receiver root — `me`'s field is proven on this
///   declaration's own box source.
///
/// The declared type name classifies the result: a numeric-integer name
/// is `Scalar`, a name the coverage proves is an ordinary box is `Alias`.
/// Anything else — unknown field, weak field, duplicate declaration,
/// absent or unrecognized type — returns `None`; the scanner keeps
/// `PrefixNotCovered`.
pub(super) fn local_read_field_declaration(
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    candidates: &[OrdinaryNewCandidate],
    coverage: &crate::parser::ParserOrdinaryBoxSourceCoverageV1,
    receiver: Option<(BindingRefV1, &crate::parser::ParserOrdinaryBoxSourceRowV1)>,
    site: &OwnedExprSiteV1, home: BindingRefV1, acquisition: Option<&OwnedExprSiteV1>,
    alias_class: Option<&str>, field: &str,
) -> Result<Option<(hakorune_mir_defs::CanonicalFieldRefV1, Option<String>)>, OrdinaryNewCoSealIssueV1> {
    let declared = if let Some(class) = alias_class {
        let Ok(Some(box_source)) = coverage.row_for(class) else {
            return Ok(None);
        };
        source_declared_field(constructors, box_source, site, field)?
    } else if let Some(candidate) = {
        let mut matching = candidates_for_home(candidates, home, acquisition);
        match (matching.next(), matching.next()) {
            (Some(candidate), None) => Some(candidate),
            (None, _) => None,
            (Some(candidate), Some(_)) => {
                return Err(OrdinaryNewCoSealIssueV1::InitializerBindingMismatch {
                    site: candidate.site.clone(),
                });
            }
        }
    } {
        // Declaration lookup lends field identity/class only. It must not
        // depend on whether the independent Birth body can already execute.
        let declared = source_declared_field(constructors, &candidate.box_source, site, field)?;
        if declared.as_ref().is_some_and(|(field, _)| field.object() != candidate.object) {
            return Err(OrdinaryNewCoSealIssueV1::ConstructorLookup {
                site: candidate.site.clone(),
                class: candidate.class.clone(),
                error: InstanceConstructorBirthLookupErrorV1::ParentSourceMismatch,
            });
        }
        declared
    } else {
        let Some((entry, box_source)) = receiver else {
            return Ok(None);
        };
        // The receiver arm admits only the entry loan's exact receiver
        // root — parameters and handle aliases keep `None`.
        if home != entry || entry.owner() != site.owner() {
            return Ok(None);
        }
        source_declared_field(constructors, box_source, site, field)?
    };
    Ok(declared)
}

pub(super) fn local_read_field(
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    candidates: &[OrdinaryNewCandidate],
    coverage: &crate::parser::ParserOrdinaryBoxSourceCoverageV1,
    receiver: Option<(BindingRefV1, &crate::parser::ParserOrdinaryBoxSourceRowV1)>,
    site: &OwnedExprSiteV1,
    home: BindingRefV1,
    acquisition: Option<&OwnedExprSiteV1>,
    alias_class: Option<&str>,
    field: &str,
) -> Result<
    Option<Rc<LocalFieldReadSourceV1>>,
    OrdinaryNewCoSealIssueV1,
> {
    let declared = local_read_field_declaration(constructors, candidates, coverage,
        receiver, site, home, acquisition, alias_class, field)?;
    Ok(classify_declared_read_field_v1(coverage, declared))
}

/// The declared field law is independent of the payload's local/result position.
pub(super) fn classify_declared_read_field_v1(
    coverage: &crate::parser::ParserOrdinaryBoxSourceCoverageV1,
    declared: Option<(hakorune_mir_defs::CanonicalFieldRefV1, Option<String>)>,
) -> Option<Rc<LocalFieldReadSourceV1>> {
    let Some((field_ref, declared)) = declared else {
        return None;
    };
    use crate::mir::resolved_semantics::home_new_prefix::LocalFieldReadResultV1;
    let result = match declared.as_deref() {
        Some(name) if crate::mir::numeric_substrate::is_numeric_integer_type_name(name) => {
            LocalFieldReadResultV1::Scalar
        }
        Some(name) => {
            let ty = crate::mir::declared_type_storage::declared_object_field_type_v1(name)?;
            if !coverage.contains_box(ty.class_name()) { return None; }
            LocalFieldReadResultV1::Alias(ty.class_name().into())
        },
        _ => return None,
    };
    Some(LocalFieldReadSourceV1::from_declaration(
        field_ref, result, Some(declared.expect("classified declared field type").into_boxed_str()),
    ))
}

/// Integer-field proof for a non-null-narrowed received nullable: `class`
/// is the sealed `NullableObject` claim name the issuer resolved, the
/// coverage row names its box source, and the field must be declared
/// exactly `i64` — the same contract `initialized_integer_field` enforces
/// on a `new` Home.
pub(in crate::mir::normal_callable_semantic_package) fn nullable_result_integer_field(
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    coverage: &crate::parser::ParserOrdinaryBoxSourceCoverageV1,
    class: &str,
    site: &OwnedExprSiteV1,
    field: &str,
) -> Result<Option<hakorune_mir_defs::CanonicalFieldRefV1>, OrdinaryNewCoSealIssueV1> {
    let Ok(Some(box_source)) = coverage.row_for(class) else {
        return Ok(None);
    };
    let Some((field_ref, declared)) = source_declared_field(constructors, box_source, site, field)?
    else {
        return Ok(None);
    };
    Ok((declared.as_deref() == Some("i64")).then_some(field_ref))
}

/// Receiver-side container-field proof for `me.<field>` receivers of
/// builtin container calls. The entry loan's receiver root is proven
/// against this declaration's own box source; only a declared `ArrayBox`
/// field admits — the generated core-method manifest then decides which
/// (selector, arity) pairs exist and what they return.
pub(super) fn receiver_container_field(
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    receiver: Option<(BindingRefV1, &crate::parser::ParserOrdinaryBoxSourceRowV1)>,
    site: &OwnedExprSiteV1,
    home: BindingRefV1,
    field: &str,
) -> Result<Option<hakorune_mir_defs::CanonicalFieldRefV1>, OrdinaryNewCoSealIssueV1> {
    receiver_array_field(constructors, receiver, site, home, field)
}

/// Receiver-side element-integer `ArrayBox` field proof for `me.<field>`
/// receivers of `get` calls. The entry loan's receiver root and the
/// declared `ArrayBox` type prove the container identity only; the field
/// must additionally sit inside `proven` — the issuer's whole-Box
/// element-integer census — before any `get` result may claim i64.
pub(super) fn receiver_array_i64_field(
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    receiver: Option<(BindingRefV1, &crate::parser::ParserOrdinaryBoxSourceRowV1)>,
    site: &OwnedExprSiteV1,
    home: BindingRefV1,
    field: &str,
    proven: &std::collections::BTreeSet<hakorune_mir_defs::CanonicalFieldRefV1>,
) -> Result<Option<hakorune_mir_defs::CanonicalFieldRefV1>, OrdinaryNewCoSealIssueV1> {
    let Some(field_ref) = receiver_array_field(constructors, receiver, site, home, field)?
    else {
        return Ok(None);
    };
    Ok(proven.contains(&field_ref).then_some(field_ref))
}

/// Reuse the same receiver-field authority and whole-Box element census in
/// both probing and verified Home walks.
pub(super) fn receiver_array_i64_field_from_census_v1(
    constructors: &VerifiedInstanceConstructorSemanticBatchV1,
    receiver: Option<(BindingRefV1, &crate::parser::ParserOrdinaryBoxSourceRowV1)>,
    census: &std::collections::BTreeMap<Box<str>, std::collections::BTreeSet<hakorune_mir_defs::CanonicalFieldRefV1>>,
    site: &OwnedExprSiteV1,
    home: BindingRefV1,
    field: &str,
) -> Result<bool, OrdinaryNewCoSealIssueV1> {
    let Some((_, box_source)) = receiver else { return Ok(false) };
    let Some(proven) = census.get(box_source.name()) else { return Ok(false) };
    receiver_array_i64_field(constructors, receiver, site, home, field, proven)
        .map(|field| field.is_some())
}
