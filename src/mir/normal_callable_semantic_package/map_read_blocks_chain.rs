//! Source issuer for the bounded `blocks[0].get("kind")` read chain.
//!
//! This stays beside the main Map-read Fact issuer because the parent module
//! is already near its source-size boundary.  It only issues the same
//! `MapLookup -> ArrayIndex -> MapLookup(TextView)` rows used by the landed
//! `functions[0].get("name")` chain; no new physical authority is introduced.

use super::{
    is_formal_key_lookup, literal_integer, literal_string, unique_call, MapReadFactEdge,
    MapReadFactIssueV1, MapReadFactV1, MapReadOperandV1, MapReadOperationV1, MapReadResultClassV1,
};
use crate::mir::normal_callable_semantic_package::OrdinaryNewClaimLedgerV1;
use crate::mir::resolved_semantics::home_new_prefix::{
    ArrayElementSource, MapEntryStoreClassV1, MapHomeEntry, MapHomeFlow, MapValueSource,
};
use crate::mir::resolved_semantics::{BindingRefV1, OwnedExprSiteV1};
use std::collections::BTreeSet;

pub(super) fn has_blocks_kind_candidate(
    function: &crate::mir::resolved_semantics::VerifiedResolvedFunctionV1,
    formal_binding: BindingRefV1,
) -> bool {
    function
        .method_calls()
        .any(|(_, call)| is_blocks_kind_lookup(function, formal_binding, call))
}

pub(super) fn has_blocks_length_candidate(
    function: &crate::mir::resolved_semantics::VerifiedResolvedFunctionV1,
    formal_binding: BindingRefV1,
) -> bool {
    function
        .method_calls()
        .any(|(_, call)| is_blocks_length_lookup(function, formal_binding, call))
}

pub(super) fn issue_blocks_kind_chain(
    function: &crate::mir::resolved_semantics::VerifiedResolvedFunctionV1,
    formal_binding: BindingRefV1,
    call_site: OwnedExprSiteV1,
    argument_ordinal: u32,
    actual_map: &OwnedExprSiteV1,
    actual_flow: &MapHomeFlow,
    ledger: &OrdinaryNewClaimLedgerV1,
) -> Result<Vec<MapReadFactV1>, MapReadFactIssueV1> {
    let first = unique_call(
        function,
        |call| is_blocks_kind_lookup(function, formal_binding, call),
        MapReadFactIssueV1::BlocksEntryMissing {
            site: actual_map.clone(),
        },
        MapReadFactIssueV1::FirstLookupDuplicate {
            owner: actual_map.owner(),
        },
    )?;
    let second = unique_call(
        function,
        |call| {
            call.receiver_site() == first.site() && call.selector() == "get" && call.arity() == 1
        },
        MapReadFactIssueV1::ArrayIndexMissing {
            owner: actual_map.owner(),
        },
        MapReadFactIssueV1::ArrayIndexDuplicate {
            owner: actual_map.owner(),
        },
    )?;
    if literal_integer(function, second.arguments()[0].site()) != Some(0) {
        return Err(MapReadFactIssueV1::ArrayIndexOperandMismatch {
            owner: actual_map.owner(),
        });
    }
    let third = unique_call(
        function,
        |call| {
            call.receiver_site() == second.site() && call.selector() == "get" && call.arity() == 1
        },
        MapReadFactIssueV1::KindEntryMissing {
            site: actual_map.clone(),
        },
        MapReadFactIssueV1::KindEntryDuplicate {
            site: actual_map.clone(),
        },
    )?;
    if literal_string(function, third.arguments()[0].site()) != Some("kind") {
        return Err(MapReadFactIssueV1::KindEntryOperandMismatch {
            site: actual_map.clone(),
        });
    }

    let blocks = actual_flow
        .entries()
        .iter()
        .find(|entry| entry.key() == "blocks")
        .ok_or_else(|| MapReadFactIssueV1::BlocksEntryMissing {
            site: actual_map.clone(),
        })?;
    if blocks.array_elements().is_none() {
        return Err(MapReadFactIssueV1::BlocksEntryNotArray {
            site: actual_map.clone(),
        });
    }
    if blocks.store_class() != MapEntryStoreClassV1::BorrowedArray {
        return Err(MapReadFactIssueV1::BlocksEntryUnsupported {
            site: actual_map.clone(),
        });
    }
    let elements = blocks
        .array_elements()
        .expect("BorrowedArray has sealed elements");
    let element = elements
        .first()
        .ok_or_else(|| MapReadFactIssueV1::BlocksElementMissing {
            site: actual_map.clone(),
        })?;
    let Some(MapValueSource::MapLocal(binding)) = element.value_source() else {
        return Err(MapReadFactIssueV1::BlocksElementNotMapLocal {
            site: OwnedExprSiteV1::new(actual_map.owner(), element.site().clone()),
        });
    };
    let child = ledger
        .map_flow_for_local_binding(*binding)
        .ok()
        .flatten()
        .ok_or_else(|| MapReadFactIssueV1::BlocksChildMapUnavailable {
            site: OwnedExprSiteV1::new(actual_map.owner(), element.site().clone()),
        })?;
    let kind = child
        .entries()
        .iter()
        .find(|entry| entry.key() == "kind")
        .ok_or_else(|| MapReadFactIssueV1::KindEntryMissing {
            site: child.site().clone(),
        })?;
    if !matches!(kind.value_source(), Some(MapValueSource::String(_))) {
        return Err(MapReadFactIssueV1::KindValueNotText {
            site: child.site().clone(),
        });
    }

    let mut containment = vec![actual_map.clone()];
    containment.push(OwnedExprSiteV1::new(
        actual_map.owner(),
        blocks.site().clone(),
    ));
    containment.push(OwnedExprSiteV1::new(
        actual_map.owner(),
        element.site().clone(),
    ));
    if child.site() != actual_map {
        containment.push(child.site().clone());
    }
    let owner = first.owner();
    let borrow_roots = borrow_roots(actual_flow, blocks, child);
    let edge = MapReadFactEdge {
        owner,
        call_site: &call_site,
        argument_ordinal,
        receiver_binding: formal_binding,
        containment: &containment,
        borrow_roots: &borrow_roots,
    };
    Ok(vec![
        edge.fact(
            first,
            MapReadOperationV1::MapLookup,
            MapReadOperandV1::Key("blocks".into()),
            MapReadResultClassV1::ArrayView,
        ),
        edge.fact(
            second,
            MapReadOperationV1::ArrayIndex,
            MapReadOperandV1::Index(0),
            MapReadResultClassV1::MapView,
        ),
        edge.fact(
            third,
            MapReadOperationV1::MapLookup,
            MapReadOperandV1::Key("kind".into()),
            MapReadResultClassV1::TextView,
        ),
    ])
}

pub(super) fn issue_blocks_length_chain(
    function: &crate::mir::resolved_semantics::VerifiedResolvedFunctionV1,
    formal_binding: BindingRefV1,
    call_site: OwnedExprSiteV1,
    argument_ordinal: u32,
    actual_map: &OwnedExprSiteV1,
    actual_flow: &MapHomeFlow,
) -> Result<Vec<MapReadFactV1>, MapReadFactIssueV1> {
    let first = unique_call(
        function,
        |call| is_blocks_length_lookup(function, formal_binding, call),
        MapReadFactIssueV1::BlocksEntryMissing {
            site: actual_map.clone(),
        },
        MapReadFactIssueV1::FirstLookupDuplicate {
            owner: actual_map.owner(),
        },
    )?;
    let length = unique_call(
        function,
        |call| {
            call.receiver_site() == first.site() && call.selector() == "length" && call.arity() == 0
        },
        MapReadFactIssueV1::BlocksLengthMissing {
            site: actual_map.clone(),
        },
        MapReadFactIssueV1::BlocksLengthDuplicate {
            site: actual_map.clone(),
        },
    )?;
    let blocks = actual_flow
        .entries()
        .iter()
        .find(|entry| entry.key() == "blocks")
        .ok_or_else(|| MapReadFactIssueV1::BlocksEntryMissing {
            site: actual_map.clone(),
        })?;
    let elements =
        blocks
            .array_elements()
            .ok_or_else(|| MapReadFactIssueV1::BlocksEntryNotArray {
                site: actual_map.clone(),
            })?;
    let element = elements
        .first()
        .ok_or_else(|| MapReadFactIssueV1::BlocksElementMissing {
            site: actual_map.clone(),
        })?;
    if blocks.store_class() != MapEntryStoreClassV1::BorrowedArray {
        return Err(MapReadFactIssueV1::BlocksEntryUnsupported {
            site: actual_map.clone(),
        });
    }
    for element in elements {
        if !matches!(element.value_source(), Some(MapValueSource::MapLocal(_))) {
            return Err(MapReadFactIssueV1::BlocksElementNotMapLocal {
                site: OwnedExprSiteV1::new(actual_map.owner(), element.site().clone()),
            });
        }
    }
    let owner = first.owner();
    let containment = vec![
        actual_map.clone(),
        OwnedExprSiteV1::new(actual_map.owner(), blocks.site().clone()),
        OwnedExprSiteV1::new(actual_map.owner(), element.site().clone()),
    ];
    let borrow_roots = borrow_roots_for_entry(actual_flow, blocks);
    let edge = MapReadFactEdge {
        owner,
        call_site: &call_site,
        argument_ordinal,
        receiver_binding: formal_binding,
        containment: &containment,
        borrow_roots: &borrow_roots,
    };
    Ok(vec![
        edge.fact(
            first,
            MapReadOperationV1::MapLookup,
            MapReadOperandV1::Key("blocks".into()),
            MapReadResultClassV1::ArrayView,
        ),
        edge.fact(
            length,
            MapReadOperationV1::ArrayLength,
            MapReadOperandV1::Key("blocks".into()),
            MapReadResultClassV1::I64,
        ),
    ])
}

fn is_blocks_lookup(
    function: &crate::mir::resolved_semantics::VerifiedResolvedFunctionV1,
    formal_binding: BindingRefV1,
    call: &crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1,
) -> bool {
    is_formal_key_lookup(function, formal_binding, call, "blocks")
}

fn is_blocks_kind_lookup(
    function: &crate::mir::resolved_semantics::VerifiedResolvedFunctionV1,
    formal_binding: BindingRefV1,
    call: &crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1,
) -> bool {
    is_blocks_lookup(function, formal_binding, call)
        && function.method_calls().any(|(_, child)| {
            child.receiver_site() == call.site() && child.selector() == "get" && child.arity() == 1
        })
}

fn is_blocks_length_lookup(
    function: &crate::mir::resolved_semantics::VerifiedResolvedFunctionV1,
    formal_binding: BindingRefV1,
    call: &crate::mir::resolved_semantics::VerifiedResolvedMethodCallSourceV1,
) -> bool {
    is_blocks_lookup(function, formal_binding, call)
        && function.method_calls().any(|(_, child)| {
            child.receiver_site() == call.site()
                && child.selector() == "length"
                && child.arity() == 0
        })
}

pub(super) fn borrow_roots(
    actual: &MapHomeFlow,
    entry: &MapHomeEntry,
    child: &MapHomeFlow,
) -> Vec<BindingRefV1> {
    let mut roots = BTreeSet::new();
    roots.extend(actual.allocation_fault().map(|home| home.binding()));
    roots.extend(child.allocation_fault().map(|home| home.binding()));
    if let Some(elements) = entry.array_elements() {
        collect_element_roots(elements, &mut roots);
    }
    roots.into_iter().collect()
}

pub(super) fn borrow_roots_for_entry(
    actual: &MapHomeFlow,
    entry: &MapHomeEntry,
) -> Vec<BindingRefV1> {
    let mut roots = BTreeSet::new();
    roots.extend(actual.allocation_fault().map(|home| home.binding()));
    if let Some(elements) = entry.array_elements() {
        collect_element_roots(elements, &mut roots);
    }
    roots.into_iter().collect()
}

pub(super) fn child_map_for_element<'a>(
    ledger: &'a OrdinaryNewClaimLedgerV1,
    element: &ArrayElementSource,
) -> Option<&'a MapHomeFlow> {
    if let Some(site) = element.nested_map() {
        return ledger.map_flow(site).ok();
    }
    let Some(MapValueSource::MapLocal(binding)) = element.value_source() else {
        return None;
    };
    ledger.map_flow_for_local_binding(*binding).ok().flatten()
}

fn collect_element_roots(elements: &[ArrayElementSource], roots: &mut BTreeSet<BindingRefV1>) {
    for element in elements {
        if let Some(source) = element.value_source() {
            if let Some((_, root)) = source.borrowed_root() {
                roots.insert(root);
            }
        }
        if let Some(nested) = element.nested_elements() {
            collect_element_roots(nested, roots);
        }
    }
}
