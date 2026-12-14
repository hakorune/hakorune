//! Object Home End verification from the published MIR alone.
//!
//! The source handoff supplies aliases and initial publication only for
//! functions that contain a checked move. Every other function with a Home
//! (`NewBox`) used to be checked only by the source-to-MIR correspondence
//! check. This module derives the same two inputs from the MIR itself — the
//! `NewBox` results, the `Birth` invokes that publish them and the single
//! `Copy` that names the published value — and runs the one path-sensitive
//! verifier over every Normal and Fault exit. It reads no generator proof;
//! the only external input is the declared `take` permission maps, which are
//! the published input's declarations and which the move path already uses.

use super::error::OwnershipSsaErrorV1 as Error;
use super::model::{FunctionResultOwnershipV1, MirOwnershipKindV1, OwnershipFunctionAbiV1, OwnershipFunctionOwnerV1};
use crate::mir::instruction::InvokeOperation;
use crate::mir::{MirFunction, MirInstruction, MirType, ValueId};
use hakorune_mir_defs::{CanonicalObjectIdV1, CanonicalSameModuleCallableKeyV1};
use std::collections::{BTreeMap, BTreeSet};

/// What the independent check established for one function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PublishedHomeVerdictV1 {
    /// The function creates no object Home.
    NoHomes,
    /// Every Home is released exactly once on every Normal and Fault exit.
    Verified,
    /// The function uses a value or instruction the ownership verifier does
    /// not model (handle results, text, owned parameters). Nothing is claimed.
    OutsideModel,
}

pub(crate) fn verify_published_object_homes_v1(
    function: &MirFunction,
    owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
    birth_takes: &BTreeMap<CanonicalSameModuleCallableKeyV1, BTreeSet<u32>>,
    call_takes: &BTreeMap<CanonicalSameModuleCallableKeyV1, BTreeMap<u32, CanonicalObjectIdV1>>,
    module: Option<&crate::mir::MirModule>,
) -> Result<PublishedHomeVerdictV1, Error> {
    verify_homes(function, OwnershipFunctionOwnerV1::source(owner), birth_takes, call_takes, module)
        .map(|(verdict, _)| verdict)
}

/// Why the source-bound counted proof of one function failed. This module
/// names every case; a verifier or a publication only carries the text.
#[derive(Debug)]
pub(crate) enum CountedProofIssueV1 {
    SourceMissing,
    OwnerUnavailable { definitions: usize },
    Ownership { owner: crate::mir::resolved_semantics::FunctionOwnerIdV1, error: Error },
}

impl CountedProofIssueV1 {
    pub(crate) fn block(&self) -> Option<crate::mir::BasicBlockId> {
        match self {
            Self::Ownership { error, .. } => error.block(),
            Self::SourceMissing | Self::OwnerUnavailable { .. } => None,
        }
    }

    pub(crate) fn diagnostic(&self, function: &str) -> String {
        match self {
            Self::SourceMissing =>
                format!("[freeze:contract][ownership/counted-source-missing] function={function}"),
            Self::OwnerUnavailable { definitions } => format!(
                "[freeze:contract][ownership/counted-owner-unavailable] function={function} definitions={definitions}"
            ),
            Self::Ownership { owner, error } =>
                format!("[ownership/counted-box] {error:?} function={function} owner={owner:?}"),
        }
    }
}

/// The real owner of a published function: the root from the handoff, an
/// ordinary function from its one canonical definition key and the handoff.
pub(crate) fn counted_function_owner(
    function: &MirFunction,
    module: &crate::mir::MirModule,
    root: &crate::mir::finalized_root_handoff::FinalizedRootHandoffV1,
) -> Result<crate::mir::resolved_semantics::FunctionOwnerIdV1, CountedProofIssueV1> {
    if root.root_key() == Some(&function.signature.name) {
        return root.root_source().map(|source| source.owner()).ok_or(CountedProofIssueV1::SourceMissing);
    }
    let mut keys = module.canonical_callable_definitions.iter()
        .filter(|(_, symbol)| **symbol == function.signature.name)
        .map(|(key, _)| key);
    let (first, others) = (keys.next(), keys.count());
    first
        .filter(|_| others == 0)
        .and_then(|key| root.callables().and_then(|rows| rows.owner_for_canonical_key(key)))
        .ok_or(CountedProofIssueV1::OwnerUnavailable { definitions: usize::from(first.is_some()) + others })
}

/// The source-bound final verify walks every counted function once, with or
/// without a Release or back edge. `None` means the function holds no
/// counted Box; a proved function with no back edge lends an empty set.
pub(crate) fn verify_counted_function_edges(
    function: &MirFunction,
    module: &crate::mir::MirModule,
    root: Option<&crate::mir::finalized_root_handoff::FinalizedRootHandoffV1>,
) -> Option<Result<super::verify::VerifiedArrayEdges, CountedProofIssueV1>> {
    if !super::contains_counted_box_v1(function) {
        return None;
    }
    Some((|| {
        let root = root.ok_or(CountedProofIssueV1::SourceMissing)?;
        let owner = counted_function_owner(function, module, root)?;
        let walked = verify_homes(function, OwnershipFunctionOwnerV1::source(owner), &BTreeMap::new(), &BTreeMap::new(), Some(module));
        match walked {
            Ok((_, Some(edges))) => Ok(edges),
            Ok((_, None)) => Err(Error::UnsupportedManagedInstruction { block: function.entry_block }),
            Err(error) => Err(error),
        }
        .map_err(|error| CountedProofIssueV1::Ownership { owner, error })
    })())
}

/// Use the same immutable published function and counted verifier as the
/// backend. An unsupported or incomplete walk never lends edge evidence.
pub(in crate::mir) fn verify_array_edges(
    function: &MirFunction,
    module: &crate::mir::MirModule,
    root: &crate::mir::finalized_root_handoff::FinalizedRootHandoffV1,
) -> Result<super::verify::VerifiedArrayEdges, Error> {
    let owner = counted_function_owner(function, module, root)
        .map_err(|_| Error::UnsupportedManagedInstruction { block: function.entry_block })?;
    verify_homes(function, OwnershipFunctionOwnerV1::source(owner), &BTreeMap::new(), &BTreeMap::new(), Some(module))?
        .1
        .ok_or(Error::UnsupportedManagedInstruction { block: function.entry_block })
}

/// The one Home walk of both entries. The source entry supplies its owner
/// and exact module; the closed entry supplies its issued proof and no module.
pub(super) fn verify_homes(
    function: &MirFunction,
    owner: OwnershipFunctionOwnerV1,
    birth_takes: &BTreeMap<CanonicalSameModuleCallableKeyV1, BTreeSet<u32>>,
    call_takes: &BTreeMap<CanonicalSameModuleCallableKeyV1, BTreeMap<u32, CanonicalObjectIdV1>>,
    module: Option<&crate::mir::MirModule>,
) -> Result<(PublishedHomeVerdictV1, Option<super::verify::VerifiedArrayEdges>), Error> {
    let counted_slots: BTreeSet<_> = super::verify::counted::counted_operations(function)
        .map(crate::mir::instruction::CountedBoxInvokeOperation::value)
        .collect();
    let strict = !counted_slots.is_empty() || function.blocks.values().any(|block| matches!(
        &block.terminator, Some(MirInstruction::Invoke { operation, .. })
            if operation.counted_container_new_target().is_some()
    ));
    let outside = |verdict| {
        if strict {
            Err(Error::UnsupportedManagedInstruction { block: function.entry_block })
        } else {
            Ok((verdict, None))
        }
    };
    let mut homes = BTreeSet::new();
    let mut shared = false;
    let mut has_direct_array = false;
    for (id, block) in &function.blocks {
        match &block.terminator {
            Some(MirInstruction::Invoke { operation, normal_landing, .. })
                if matches!(operation, InvokeOperation::NewBox { .. })
                    || operation.counted_container_new_target().is_some() => {
                has_direct_array |= operation.counted_container_new_target()
                    == Some(crate::mir::instruction::CountedBoxTargetV1::Array);
                let Some(landing) = function.blocks.get(normal_landing) else { return outside(PublishedHomeVerdictV1::OutsideModel); };
                homes.extend(landing.instructions.iter().filter_map(|row| match row {
                    MirInstruction::InvokeNormalResult { invoke_block, dst } if invoke_block == id => Some(*dst),
                    _ => None,
                }));
            }
            Some(MirInstruction::Invoke { operation: InvokeOperation::Shared(_), .. }) => shared = true,
            _ => {}
        }
    }
    if homes.is_empty() { return outside(PublishedHomeVerdictV1::NoHomes); }
    if shared { return outside(PublishedHomeVerdictV1::OutsideModel); }
    let carriers = function.metadata.physical_param_carriers.as_deref();
    let Some(parameters) = function.signature.params.iter().enumerate().map(|(index, ty)| match ty {
        MirType::Integer | MirType::Bool => Some(MirOwnershipKindV1::None),
        // Tagged formals carry no object share. Their source and lifetime are
        // checked by the mandatory module verifiers before publication.
        MirType::Unknown if has_direct_array
            && carriers.and_then(|rows| rows.get(index))
                == Some(&hakorune_mir_ir::PhysicalCallableLaneCarrierV1::BorrowedTaggedValue) =>
            Some(MirOwnershipKindV1::None),
        MirType::Box(_) => Some(MirOwnershipKindV1::Borrowed),
        _ => None,
    }).collect::<Option<Vec<_>>>() else { return outside(PublishedHomeVerdictV1::OutsideModel); };
    if !matches!(function.signature.return_type, MirType::Integer | MirType::Bool | MirType::Void) {
        return outside(PublishedHomeVerdictV1::OutsideModel);
    }
    let birth_receivers: BTreeSet<ValueId> = function.blocks.values().filter_map(|block| match &block.terminator {
        Some(MirInstruction::Invoke { operation: InvokeOperation::Birth(row), .. }) => Some(row.receiver),
        _ => None,
    }).collect();
    let mut aliases = BTreeMap::new();
    if strict {
        let definitions = crate::mir::value_origin::build_value_def_map(function);
        for instruction in function.blocks.values().flat_map(|row| &row.instructions) {
            let MirInstruction::Copy { dst, .. } = instruction else { continue; };
            let (root, _) = crate::mir::value_origin::trace_value_origin_with(*dst, None, |value| {
                // A release operand must prove its own acquisition, even
                // when the acquisition is missing from the program.
                if counted_slots.contains(&value) {
                    return None;
                }
                let (block, index) = definitions.get(&value)?;
                function.blocks.get(block)?.instructions.get(*index)
            });
            if root != *dst && homes.contains(&root) {
                aliases.insert(*dst, root);
            }
        }
    } else {
        for home in &homes {
            let mut copies = function.blocks.values().flat_map(|block| &block.instructions)
                .filter_map(|row| match row { MirInstruction::Copy { dst, src } if src == home => Some(*dst), _ => None });
            match (copies.next(), copies.next()) {
                (Some(dst), None) => { aliases.insert(dst, *home); }
                // Several copies (a Home plus LocalSSA read temporaries) cannot be
                // told apart from the MIR alone: make no claim.
                (Some(_), Some(_)) => return outside(PublishedHomeVerdictV1::OutsideModel),
                _ => {}
            }
        }
    }
    let initially_published = homes.iter().copied().filter(|home| !strict && !birth_receivers.contains(home)).collect();
    let abi = OwnershipFunctionAbiV1::new(owner, parameters, FunctionResultOwnershipV1::None)
        .with_source_aliases(aliases)
        .with_initially_published(initially_published)
        .with_source_birth_takes(birth_takes.clone())
        .with_source_call_takes(call_takes.clone());
    match super::verify::verify(function, &abi, module) {
        Ok(verified) => Ok((PublishedHomeVerdictV1::Verified, Some(verified.array_edges))),
        Err(Error::UnsupportedManagedInstruction { .. } | Error::InvalidAcquisition { .. }
            | Error::ManagedCallOwnershipUnsupported { .. } | Error::InvalidSourceAlias { .. }
            | Error::UnknownValueKind { .. } | Error::EdgeArgumentsForbidden { .. }) if !strict => Ok((PublishedHomeVerdictV1::OutsideModel, None)),
        Err(error) => Err(error),
    }
}
