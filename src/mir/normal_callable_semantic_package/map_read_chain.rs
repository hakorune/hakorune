//! Interpret the supported Map read contracts against the original call and Home rows.

use super::{
    is_formal_key_lookup, literal_integer, literal_string, unique_call, MapReadFactEdge,
    MapReadFactIssueV1 as Issue, MapReadFactV1, MapReadOperandV1, MapReadOperationV1 as Op,
    MapReadResultClassV1 as Class,
};
use crate::mir::normal_callable_semantic_package::OrdinaryNewClaimLedgerV1;
use crate::mir::resolved_semantics::home_new_prefix::{
    ArrayElementSource, MapEntryStoreClassV1 as Store, MapHomeFlow, MapValueSource,
};
use crate::mir::resolved_semantics::{
    BindingRefV1, OwnedExprSiteV1, SourceExprSiteV1, VerifiedResolvedOwnerCoreV1 as Function,
    VerifiedResolvedMethodCallSourceV1 as Call,
};
use std::collections::BTreeSet;

type Refusal = fn(&OwnedExprSiteV1) -> Issue;

enum Follower {
    Key(&'static str),
    Index(u32),
    Length,
}

struct Step {
    read: Follower,
    missing: Refusal,
    duplicate: Refusal,
    // When supplied, select the unique call before testing its operand.
    operand_mismatch: Option<Refusal>,
}

enum Trigger {
    Root,
    LengthAnywhere,
    Child,
}

enum Elements {
    Unused,
    FirstMap {
        missing: Refusal,
        invalid: Refusal,
        unavailable: Refusal,
        allow_inline: bool,
        missing_text: Refusal,
        invalid_text: Refusal,
    },
    NonemptyLocalMaps {
        missing: Refusal,
        invalid: Refusal,
    },
}

struct ArrayContract {
    stores: &'static [Store],
    missing: Refusal,
    not_array: Refusal,
    unsupported: Refusal,
    elements: Elements,
}

struct ReadChain {
    key: &'static str,
    trigger: Trigger,
    lookup_missing: Refusal,
    steps: &'static [Step],
    array: ArrayContract,
}

const FIRST_LOOKUP_MISSING: Refusal = |at| Issue::FirstLookupMissing { owner: at.owner() };
const FIRST_LOOKUP_DUPLICATE: Refusal = |at| Issue::FirstLookupDuplicate { owner: at.owner() };
const INDEX_MISSING: Refusal = |at| Issue::ArrayIndexMissing { owner: at.owner() };
const INDEX_DUPLICATE: Refusal = |at| Issue::ArrayIndexDuplicate { owner: at.owner() };
const BLOCKS_MISSING: Refusal = |at| Issue::BlocksEntryMissing { site: at.clone() };
const BLOCKS_NOT_ARRAY: Refusal = |at| Issue::BlocksEntryNotArray { site: at.clone() };
const BLOCKS_STORE: Refusal = |at| Issue::BlocksEntryUnsupported { site: at.clone() };
const BLOCKS_EMPTY: Refusal = |at| Issue::BlocksElementMissing { site: at.clone() };
const BLOCKS_ELEMENT: Refusal = |at| Issue::BlocksElementNotMapLocal { site: at.clone() };
const KIND_MISSING: Refusal = |at| Issue::KindEntryMissing { site: at.clone() };

const CHAINS: &[ReadChain] = &[
    ReadChain {
        key: "functions",
        trigger: Trigger::Root,
        lookup_missing: FIRST_LOOKUP_MISSING,
        steps: &[
            Step {
                read: Follower::Index(0),
                missing: INDEX_MISSING,
                duplicate: INDEX_DUPLICATE,
                operand_mismatch: None,
            },
            Step {
                read: Follower::Key("name"),
                missing: |at| Issue::TextLookupMissing { owner: at.owner() },
                duplicate: |at| Issue::TextLookupDuplicate { owner: at.owner() },
                operand_mismatch: None,
            },
        ],
        array: ArrayContract {
            stores: &[],
            missing: |at| Issue::FunctionsEntryMissing { site: at.clone() },
            not_array: |at| Issue::FunctionsEntryNotArray { site: at.clone() },
            unsupported: |at| Issue::FunctionsEntryNotArray { site: at.clone() },
            elements: Elements::FirstMap {
                missing: |at| Issue::ArrayElementMissing { site: at.clone() },
                invalid: |at| Issue::ArrayElementNotMap { site: at.clone() },
                unavailable: |at| Issue::ArrayElementNotMap { site: at.clone() },
                allow_inline: true,
                missing_text: |at| Issue::NameEntryMissing { site: at.clone() },
                invalid_text: |at| Issue::NameValueNotText { site: at.clone() },
            },
        },
    },
    ReadChain {
        key: "params",
        trigger: Trigger::LengthAnywhere,
        lookup_missing: FIRST_LOOKUP_MISSING,
        steps: &[Step {
            read: Follower::Length,
            missing: |at| Issue::ArrayLengthMissing { owner: at.owner() },
            duplicate: |at| Issue::ArrayLengthDuplicate { owner: at.owner() },
            operand_mismatch: None,
        }],
        array: ArrayContract {
            stores: &[Store::EmptyArray, Store::BorrowedArray],
            missing: |at| Issue::ParamsEntryMissing { site: at.clone() },
            not_array: |at| Issue::ParamsEntryNotArray { site: at.clone() },
            unsupported: |at| Issue::ParamsEntryUnsupported { site: at.clone() },
            elements: Elements::Unused,
        },
    },
    ReadChain {
        key: "blocks",
        trigger: Trigger::Child,
        lookup_missing: BLOCKS_MISSING,
        steps: &[
            Step {
                read: Follower::Index(0),
                missing: INDEX_MISSING,
                duplicate: INDEX_DUPLICATE,
                operand_mismatch: Some(|at| Issue::ArrayIndexOperandMismatch { owner: at.owner() }),
            },
            Step {
                read: Follower::Key("kind"),
                missing: KIND_MISSING,
                duplicate: |at| Issue::KindEntryDuplicate { site: at.clone() },
                operand_mismatch: Some(|at| Issue::KindEntryOperandMismatch { site: at.clone() }),
            },
        ],
        array: ArrayContract {
            stores: &[Store::BorrowedArray],
            missing: BLOCKS_MISSING,
            not_array: BLOCKS_NOT_ARRAY,
            unsupported: BLOCKS_STORE,
            elements: Elements::FirstMap {
                missing: BLOCKS_EMPTY,
                invalid: BLOCKS_ELEMENT,
                unavailable: |at| Issue::BlocksChildMapUnavailable { site: at.clone() },
                allow_inline: false,
                missing_text: KIND_MISSING,
                invalid_text: |at| Issue::KindValueNotText { site: at.clone() },
            },
        },
    },
    ReadChain {
        key: "blocks",
        trigger: Trigger::Child,
        lookup_missing: BLOCKS_MISSING,
        steps: &[Step {
            read: Follower::Length,
            missing: |at| Issue::BlocksLengthMissing { site: at.clone() },
            duplicate: |at| Issue::BlocksLengthDuplicate { site: at.clone() },
            operand_mismatch: None,
        }],
        array: ArrayContract {
            stores: &[Store::BorrowedArray],
            missing: BLOCKS_MISSING,
            not_array: BLOCKS_NOT_ARRAY,
            unsupported: BLOCKS_STORE,
            elements: Elements::NonemptyLocalMaps {
                missing: BLOCKS_EMPTY,
                invalid: BLOCKS_ELEMENT,
            },
        },
    },
];

impl Follower {
    fn selects(&self, call: &Call) -> bool {
        match self {
            Self::Key(_) | Self::Index(_) => call.selector() == "get" && call.arity() == 1,
            Self::Length => call.selector() == "length" && call.arity() == 0,
        }
    }

    fn matches_operand(&self, function: &Function, call: &Call) -> bool {
        match self {
            Self::Key(key) => literal_string(function, call.arguments()[0].site()) == Some(*key),
            Self::Index(index) => {
                literal_integer(function, call.arguments()[0].site()) == Some(i64::from(*index))
            }
            Self::Length => true,
        }
    }

    fn fact(&self, edge: &MapReadFactEdge<'_>, call: &Call, key: &str) -> MapReadFactV1 {
        match self {
            Self::Key(key) => edge.fact(
                call,
                Op::MapLookup,
                MapReadOperandV1::Key((*key).into()),
                Class::TextView,
            ),
            Self::Index(index) => edge.fact(
                call,
                Op::ArrayIndex,
                MapReadOperandV1::Index(*index),
                Class::MapView,
            ),
            Self::Length => edge.fact(
                call,
                Op::ArrayLength,
                MapReadOperandV1::Key(key.into()),
                Class::I64,
            ),
        }
    }
}

struct Walker<'a> {
    function: &'a Function,
    formal: BindingRefV1,
    call_site: &'a OwnedExprSiteV1,
    ordinal: u32,
    actual: &'a MapHomeFlow,
    ledger: &'a OrdinaryNewClaimLedgerV1,
}

pub(super) fn read_chains(
    function: &Function,
    formal: BindingRefV1,
    call_site: &OwnedExprSiteV1,
    ordinal: u32,
    actual: &MapHomeFlow,
    ledger: &OrdinaryNewClaimLedgerV1,
) -> Result<Vec<MapReadFactV1>, Issue> {
    let walker = Walker {
        function,
        formal,
        call_site,
        ordinal,
        actual,
        ledger,
    };
    let mut facts = Vec::new();
    for contract in CHAINS {
        walker.walk(contract, &mut facts)?;
    }
    Ok(facts)
}

impl Walker<'_> {
    fn walk(&self, contract: &ReadChain, facts: &mut Vec<MapReadFactV1>) -> Result<(), Issue> {
        let function = self.function;
        let actual = self.actual;
        let site = actual.site();
        let first_step = &contract.steps[0].read;
        let candidate = |call: &Call| {
            is_formal_key_lookup(function, self.formal, call, contract.key)
                && match contract.trigger {
                    Trigger::Root | Trigger::LengthAnywhere => true,
                    Trigger::Child => function.method_calls().any(|(_, child)| {
                        child.receiver_site() == call.site() && first_step.selects(child)
                    }),
                }
        };
        if !function.method_calls().any(|(_, call)| candidate(call))
            || matches!(contract.trigger, Trigger::LengthAnywhere)
                && !function
                    .method_calls()
                    .any(|(_, call)| first_step.selects(call))
        {
            return Ok(());
        }
        let first = unique_call(
            function,
            candidate,
            (contract.lookup_missing)(site),
            FIRST_LOOKUP_DUPLICATE(site),
        )?;
        let mut parent = first;
        let mut calls = Vec::with_capacity(contract.steps.len());
        for step in contract.steps {
            let next = unique_call(
                function,
                |call| {
                    call.receiver_site() == parent.site()
                        && step.read.selects(call)
                        && (step.operand_mismatch.is_some()
                            || step.read.matches_operand(function, call))
                },
                (step.missing)(site),
                (step.duplicate)(site),
            )?;
            if let Some(mismatch) = step.operand_mismatch {
                if !step.read.matches_operand(function, next) {
                    return Err(mismatch(site));
                }
            }
            calls.push(next);
            parent = next;
        }

        let array = &contract.array;
        let entry = actual
            .entries()
            .iter()
            .find(|entry| entry.key() == contract.key)
            .ok_or_else(|| (array.missing)(site))?;
        let elements = entry
            .array_elements()
            .ok_or_else(|| (array.not_array)(site))?;
        let element_site = |element: &ArrayElementSource| {
            OwnedExprSiteV1::new(site.owner(), element.site().clone())
        };
        let mut containment = vec![
            site.clone(),
            OwnedExprSiteV1::new(site.owner(), entry.site().clone()),
        ];
        // A nonempty length contract reports the missing element before store class.
        if let Elements::NonemptyLocalMaps { missing, .. } = array.elements {
            let first = elements.first().ok_or_else(|| missing(site))?;
            containment.push(element_site(first));
        }
        if !array.stores.is_empty() && !array.stores.contains(&entry.store_class()) {
            return Err((array.unsupported)(site));
        }
        let child = match array.elements {
            Elements::Unused => None,
            Elements::NonemptyLocalMaps { invalid, .. } => {
                if let Some(element) = elements.iter().find(|element| {
                    !matches!(element.value_source(), Some(MapValueSource::MapLocal(_)))
                }) {
                    return Err(invalid(&element_site(element)));
                }
                None
            }
            Elements::FirstMap {
                missing,
                invalid,
                unavailable,
                allow_inline,
                missing_text,
                invalid_text,
            } => {
                let element = elements.first().ok_or_else(|| missing(site))?;
                let element_source = element_site(element);
                let child = match element.nested_map().filter(|_| allow_inline) {
                    Some(child) => self.ledger.map_flow(child).ok(),
                    None => {
                        let Some(MapValueSource::MapLocal(binding)) = element.value_source() else {
                            return Err(invalid(&element_source));
                        };
                        self.ledger
                            .map_flow_for_local_binding(*binding)
                            .ok()
                            .flatten()
                    }
                }
                .ok_or_else(|| unavailable(&element_source))?;
                let Some(Step {
                    read: Follower::Key(key),
                    ..
                }) = contract.steps.last()
                else {
                    unreachable!("indexed text read contract ends in a key");
                };
                let leaf = child
                    .entries()
                    .iter()
                    .find(|entry| entry.key() == *key)
                    .ok_or_else(|| missing_text(child.site()))?;
                if !matches!(leaf.value_source(), Some(MapValueSource::String(_))) {
                    return Err(invalid_text(child.site()));
                }
                containment.push(element_source);
                if child.site() != site {
                    containment.push(child.site().clone());
                }
                Some(child)
            }
        };
        let mut roots = BTreeSet::new();
        roots.extend(actual.allocation_fault().map(|home| home.binding()));
        if let Some(child) = child {
            roots.extend(child.allocation_fault().map(|home| home.binding()));
        }
        collect_element_roots(elements, &mut roots);
        let roots: Vec<_> = roots.into_iter().collect();
        let edge = MapReadFactEdge {
            owner: first.owner(),
            call_site: self.call_site,
            argument_ordinal: self.ordinal,
            receiver_binding: self.formal,
            containment: &containment,
            borrow_roots: &roots,
        };
        facts.push(edge.fact(
            first,
            Op::MapLookup,
            MapReadOperandV1::Key(contract.key.into()),
            Class::ArrayView,
        ));
        facts.extend(
            contract
                .steps
                .iter()
                .zip(calls)
                .map(|(step, call)| step.read.fact(&edge, call, contract.key)),
        );
        Ok(())
    }
}

fn collect_element_roots(elements: &[ArrayElementSource], roots: &mut BTreeSet<BindingRefV1>) {
    for element in elements {
        if let Some((_, root)) = element
            .value_source()
            .and_then(MapValueSource::borrowed_root)
        {
            roots.insert(root);
        }
        if let Some(nested) = element.nested_elements() {
            collect_element_roots(nested, roots);
        }
    }
}
