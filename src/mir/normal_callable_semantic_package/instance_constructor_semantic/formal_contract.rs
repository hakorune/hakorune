//! Birth formal declarations co-sealed with their selected construction uses.
//!
//! This owner classifies only the exact constructor declaration loan.  It does
//! not inspect New arguments, MIR values, or C transport tags.

use crate::ast::{ASTNode, ParamDecl};
use crate::mir::exact_text_parameter_abi::ExactTextFormalAbiV1;
use crate::mir::exact_trivial_parameter_abi::ExactTrivialParameterAbiV1;
use crate::mir::resolved_semantics::SourceExprSiteV1;
use crate::mir::resolved_semantics::{
    BindingKindV1, BindingOriginV1, BindingRefV1, SourceBindingSiteV1,
};

use super::super::instance_construction::{ConstructionSourceEligibilityV1, ConstructionSourceStepV1, ConstructionStoreRhsV1};
use super::InstanceConstructorSourceDataV1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BirthFormalDeclarationClassV1 {
    Unannotated,
    ExactI64,
    ExactText,
    /// `take x: T` where `T` is a user box: the callee receives ownership of one `T`.
    ExactObjectTake,
    ExplicitUnsupported,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BirthFormalUseCoverageV1 {
    NoUse,
    I64FieldStores { sites: Box<[SourceExprSiteV1]> },
    /// Every sealed store for this formal lands in an object-typed
    /// declared field — the plan's `provided` child seal marks exactly
    /// that class authority, so the formal's wire lane admits a nullable
    /// kind/payload actual instead of a scalar-only pair.
    ObjectFieldStores { sites: Box<[SourceExprSiteV1]> },
    /// Original stores into unannotated, non-Array residences. Their value
    /// alternatives and owned initialization still require source qualification;
    /// retaining these uses grants neither an I64 nor a Text wire lane.
    UnqualifiedFieldStores { sites: Box<[SourceExprSiteV1]> },
    UncoveredSelectedBody,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BirthFormalPhysicalDispositionV1 {
    DeferredActualBinding,
    UnavailableTaggedOrCheckedRepresentation,
    UnavailableUnsupportedDeclaration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BirthFormalContractV1 {
    ordinal: u32,
    binding: BindingRefV1,
    declaration: BirthFormalDeclarationClassV1,
    uses: BirthFormalUseCoverageV1,
    disposition: BirthFormalPhysicalDispositionV1,
    /// The source declares this formal `take` (whether or not its type is admitted).
    take: bool,
}

impl BirthFormalContractV1 {
    pub(crate) const fn ordinal(&self) -> u32 {
        self.ordinal
    }

    pub(crate) const fn binding(&self) -> BindingRefV1 {
        self.binding
    }

    pub(crate) const fn declaration(&self) -> BirthFormalDeclarationClassV1 {
        self.declaration
    }

    /// The syntax carries `take` (the user wrote the mark).
    pub(crate) const fn is_take(&self) -> bool {
        self.take
    }

    /// The declaration is exactly one user box: the only type a `take` formal
    /// may own. Syntax (`is_take`) and this declaration judgement are distinct.
    pub(crate) const fn declares_exact_object(&self) -> bool {
        matches!(self.declaration, BirthFormalDeclarationClassV1::ExactObjectTake)
    }

    pub(crate) fn uses(&self) -> &BirthFormalUseCoverageV1 {
        &self.uses
    }

    /// Original stores into unannotated residences, when this declaration is
    /// admitted: `Unannotated`, plus `ExactText` when `admit_exact_text`.
    pub(crate) fn unqualified_store_sites_v1(&self, admit_exact_text: bool) -> Option<&[SourceExprSiteV1]> {
        let admitted = match self.declaration {
            BirthFormalDeclarationClassV1::Unannotated => true,
            BirthFormalDeclarationClassV1::ExactText => admit_exact_text,
            BirthFormalDeclarationClassV1::ExactI64
            | BirthFormalDeclarationClassV1::ExactObjectTake
            | BirthFormalDeclarationClassV1::ExplicitUnsupported => false,
        };
        match &self.uses {
            BirthFormalUseCoverageV1::UnqualifiedFieldStores { sites } if admitted => Some(sites),
            _ => None,
        }
    }

    pub(crate) const fn disposition(&self) -> BirthFormalPhysicalDispositionV1 {
        self.disposition
    }
}

#[derive(Debug)]
pub(crate) enum BirthFormalContractIssueV1 {
    Declaration,
    Arity,
    MissingBinding(u32),
    ForeignBinding(u32),
    BindingMismatch(u32),
    DuplicateBinding,
    ConstructionSource,
}

pub(super) fn issue_birth_formal_contracts(
    declaration: &ASTNode,
    row: &InstanceConstructorSourceDataV1,
    construction: &ConstructionSourceEligibilityV1,
    definition: &crate::mir::function::CanonicalObjectDefinitionV1,
    is_user_box: &dyn Fn(&str) -> bool,
) -> Result<Box<[BirthFormalContractV1]>, BirthFormalContractIssueV1> {
    let ASTNode::FunctionDeclaration {
        params,
        param_decls,
        ..
    } = declaration
    else {
        return Err(BirthFormalContractIssueV1::Declaration);
    };
    let source_parameters = ParamDecl::with_name_fallback(param_decls, params);
    if source_parameters.len()
        != usize::try_from(row.source_arity()).map_err(|_| BirthFormalContractIssueV1::Arity)?
    {
        return Err(BirthFormalContractIssueV1::Arity);
    }
    let [owner] = row.forest().roots() else {
        return Err(BirthFormalContractIssueV1::Declaration);
    };
    let owner = row
        .forest()
        .semantic_owner(*owner)
        .ok_or(BirthFormalContractIssueV1::Declaration)?;
    if let Ok(source) = construction {
        if source.object() != row.object
            || !matches!(source.constructor(), Some((id, source_owner))
                if id.same_as(&row.source_id) && *source_owner == owner.owner())
        {
            return Err(BirthFormalContractIssueV1::ConstructionSource);
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    source_parameters
        .iter()
        .enumerate()
        .map(|(index, parameter)| {
            let ordinal = u32::try_from(index).map_err(|_| BirthFormalContractIssueV1::Arity)?;
            let binding = owner
                .declaration_binding(&SourceBindingSiteV1::Parameter { index: ordinal })
                .ok_or(BirthFormalContractIssueV1::MissingBinding(ordinal))?;
            if binding.owner() != owner.owner() {
                return Err(BirthFormalContractIssueV1::ForeignBinding(ordinal));
            }
            let record = owner
                .binding(binding)
                .ok_or(BirthFormalContractIssueV1::ForeignBinding(ordinal))?;
            if record.kind() != (BindingKindV1::Parameter { index: ordinal })
                || record.origin()
                    != &BindingOriginV1::Source(SourceBindingSiteV1::Parameter { index: ordinal })
                || record.diagnostic_name() != parameter.name
            {
                return Err(BirthFormalContractIssueV1::BindingMismatch(ordinal));
            }
            if !seen.insert(binding) {
                return Err(BirthFormalContractIssueV1::DuplicateBinding);
            }
            let declaration = classify_declaration(parameter, row.birth_formal_is_take(ordinal), is_user_box);
            let uses = classify_uses(construction, definition, binding, declaration);
            Ok(BirthFormalContractV1 {
                ordinal,
                binding,
                declaration,
                disposition: disposition(declaration, &uses),
                uses,
                take: row.birth_formal_is_take(ordinal),
            })
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Vec::into_boxed_slice)
}

fn classify_declaration(parameter: &ParamDecl, take: bool, is_user_box: &dyn Fn(&str) -> bool) -> BirthFormalDeclarationClassV1 {
    if take {
        // A `take` formal owns exactly one user box: `T` must name a declared box
        // (never a scalar, Text, or builtin spelling); `T?` is not connected here.
        return match parameter.declared_type_name.as_deref() {
            Some(name) if is_user_box(name) => BirthFormalDeclarationClassV1::ExactObjectTake,
            _ => BirthFormalDeclarationClassV1::ExplicitUnsupported,
        };
    }
    match parameter.declared_type_name.as_deref() {
        None => BirthFormalDeclarationClassV1::Unannotated,
        // A user-declared box owns its spelling; an object formal is unsupported.
        Some(source) if crate::mir::declared_type_storage::is_declared_text_type_name_v1(source) && is_user_box(source) => {
            BirthFormalDeclarationClassV1::ExplicitUnsupported
        }
        Some(source) if ExactTrivialParameterAbiV1::classify(source) == Some(ExactTrivialParameterAbiV1::I64) => {
            BirthFormalDeclarationClassV1::ExactI64
        }
        Some(source) if ExactTextFormalAbiV1::classify(source).is_some() => {
            BirthFormalDeclarationClassV1::ExactText
        }
        Some(_) => BirthFormalDeclarationClassV1::ExplicitUnsupported,
    }
}

fn classify_uses(
    construction: &ConstructionSourceEligibilityV1,
    definition: &crate::mir::function::CanonicalObjectDefinitionV1,
    binding: BindingRefV1,
    declaration: BirthFormalDeclarationClassV1,
) -> BirthFormalUseCoverageV1 {
    let Ok(source) = construction else {
        return BirthFormalUseCoverageV1::UncoveredSelectedBody;
    };
    // Child-call argument uses are not covered by the store census. Preserve
    // their refusal until that same source owner closes the complete use set.
    if source.steps().iter().any(|step| matches!(step, ConstructionSourceStepV1::Call(call) if call.stored_child().is_some())) {
        return BirthFormalUseCoverageV1::UncoveredSelectedBody;
    }
    let mut scalar_sites = Vec::new();
    let mut object_sites = Vec::new();
    let mut unqualified_sites = Vec::new();
    for store in source.stores() {
        if let ConstructionStoreRhsV1::Parameter { site, binding: rhs, provided } = store.rhs() {
            if *rhs != binding { continue; }
            let ordinal = store.field().declaration_ordinal() as usize;
            let Some(field) = definition.fields().get(ordinal) else {
                return BirthFormalUseCoverageV1::UncoveredSelectedBody;
            };
            if store.field().object() != source.object() || field.is_weak {
                return BirthFormalUseCoverageV1::UncoveredSelectedBody;
            }
            if provided.is_some() {
                object_sites.push(site.clone());
            } else {
                match field.declared_type_name.as_deref() {
                    // An exact `i64` formal never narrows into another residence.
                    Some("usize") if declaration == BirthFormalDeclarationClassV1::ExactI64 => {
                        return BirthFormalUseCoverageV1::UncoveredSelectedBody;
                    }
                    Some("i64" | "usize") => scalar_sites.push(site.clone()),
                    _ if definition.is_dynamic_slot_field(ordinal) => unqualified_sites.push(site.clone()),
                    _ => return BirthFormalUseCoverageV1::UncoveredSelectedBody,
                }
            }
        }
    }
    match (scalar_sites.is_empty(), object_sites.is_empty(), unqualified_sites.is_empty()) {
        (true, true, true) => BirthFormalUseCoverageV1::NoUse,
        (false, true, true) => BirthFormalUseCoverageV1::I64FieldStores {
            sites: scalar_sites.into_boxed_slice(),
        },
        (true, false, true) => BirthFormalUseCoverageV1::ObjectFieldStores {
            sites: object_sites.into_boxed_slice(),
        },
        (true, true, false) => BirthFormalUseCoverageV1::UnqualifiedFieldStores {
            sites: unqualified_sites.into_boxed_slice(),
        },
        // Mixed requirements never choose a physical lane by precedence.
        _ => BirthFormalUseCoverageV1::UncoveredSelectedBody,
    }
}

fn disposition(
    declaration: BirthFormalDeclarationClassV1,
    uses: &BirthFormalUseCoverageV1,
) -> BirthFormalPhysicalDispositionV1 {
    match declaration {
        BirthFormalDeclarationClassV1::ExplicitUnsupported => {
            BirthFormalPhysicalDispositionV1::UnavailableUnsupportedDeclaration
        }
        _ if matches!(uses, BirthFormalUseCoverageV1::UnqualifiedFieldStores { .. }) => {
            BirthFormalPhysicalDispositionV1::UnavailableTaggedOrCheckedRepresentation
        }
        BirthFormalDeclarationClassV1::ExactObjectTake
            if matches!(
                uses,
                BirthFormalUseCoverageV1::NoUse | BirthFormalUseCoverageV1::ObjectFieldStores { .. }
            ) =>
        {
            BirthFormalPhysicalDispositionV1::DeferredActualBinding
        }
        BirthFormalDeclarationClassV1::ExactObjectTake => {
            BirthFormalPhysicalDispositionV1::UnavailableTaggedOrCheckedRepresentation
        }
        BirthFormalDeclarationClassV1::ExactText | BirthFormalDeclarationClassV1::Unannotated
            if !matches!(
                uses,
                BirthFormalUseCoverageV1::NoUse | BirthFormalUseCoverageV1::ObjectFieldStores { .. }
            ) =>
        {
            BirthFormalPhysicalDispositionV1::UnavailableTaggedOrCheckedRepresentation
        }
        BirthFormalDeclarationClassV1::ExactI64 | BirthFormalDeclarationClassV1::Unannotated => {
            BirthFormalPhysicalDispositionV1::DeferredActualBinding
        }
        BirthFormalDeclarationClassV1::ExactText => {
            BirthFormalPhysicalDispositionV1::UnavailableTaggedOrCheckedRepresentation
        }
    }
}
