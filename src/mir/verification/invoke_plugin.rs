//! Independently check selected declarations and the external Homes on MIR edges.

use std::collections::{BTreeMap, BTreeSet};

use crate::box_callable::BoxCallableRole as Role;
use crate::mir::instruction::{InvokeOperation, PluginInvokeV1};
use crate::mir::{BasicBlockId, MirFunction, MirInstruction as Inst, MirType, ValueId};

pub(super) fn check(function: &MirFunction) -> Result<(), (BasicBlockId, &'static str)> {
    let mut births = BTreeMap::<ValueId, &PluginInvokeV1>::new();
    let mut acquired_at = BTreeMap::new();
    let mut external = BTreeSet::new();
    for (&block, body) in &function.blocks {
        let Some(Inst::Invoke {
            operation: InvokeOperation::PluginInvoke(call),
            normal_landing,
            ..
        }) = &body.terminator
        else {
            continue;
        };
        external.insert(block);
        if !call.has_checked_signature() || !call.matches_registry() {
            return Err((block, "plugin/declaration"));
        }
        let expected = match call.declaration.role {
            Role::Birth => MirType::Box(call.declaration.box_name.clone()),
            Role::Method => MirType::Integer,
            Role::Fini => continue,
            _ => return Err((block, "plugin/role")),
        };
        let dst = function.blocks.get(normal_landing).and_then(|landing| {
            landing.instructions.iter().find_map(|inst| match inst {
                Inst::InvokeNormalResult { dst, invoke_block } if *invoke_block == block => {
                    Some(*dst)
                }
                _ => None,
            })
        });
        let Some(dst) = dst else {
            return Err((block, "plugin/normal-result"));
        };
        if function
            .metadata
            .value_types
            .get(&dst)
            .is_some_and(|actual| *actual != expected)
        {
            return Err((block, "plugin/result-type"));
        }
        if call.declaration.role == Role::Birth {
            births.insert(dst, call);
            acquired_at.insert(block, dst);
        }
    }
    if external.is_empty() {
        return Ok(());
    }
    for (&block, body) in &function.blocks {
        for inst in body.all_instructions() {
            match inst {
                Inst::Invoke {
                    operation: InvokeOperation::PluginInvoke(call),
                    ..
                } => {
                    if let Some(receiver) = call.receiver {
                        let Some(birth) = births.get(&receiver) else {
                            return Err((block, "plugin/receiver-origin"));
                        };
                        if !same_box(birth, call) {
                            return Err((block, "plugin/receiver-declaration"));
                        }
                    }
                }
                _ if inst
                    .used_values()
                    .iter()
                    .any(|value| births.contains_key(value)) =>
                {
                    return Err((block, "plugin/handle-escaped"))
                }
                _ => {}
            }
        }
    }
    let empty = Vec::<ValueId>::new();
    let mut pending = vec![(function.entry_block, false, empty)];
    let mut reached = BTreeMap::new();
    while let Some((block, faulted, mut live)) = pending.pop() {
        if let Some(previous) = reached.get(&(block, faulted)) {
            if previous != &live {
                return Err((block, "plugin/home-join"));
            }
            continue;
        }
        reached.insert((block, faulted), live.clone());
        let body = function.blocks.get(&block).ok_or((block, "plugin/edge"))?;
        match &body.terminator {
            Some(Inst::Invoke {
                operation,
                normal_landing,
                fault_landing,
                ..
            }) => {
                let mut normal = live.clone();
                if let InvokeOperation::PluginInvoke(call) = operation {
                    match call.declaration.role {
                        Role::Birth if !faulted => {
                            let dst = acquired_at[&block];
                            if live.contains(&dst) {
                                return Err((block, "plugin/home-reacquired"));
                            }
                            normal.push(dst);
                        }
                        Role::Method
                            if !faulted && call.receiver.is_some_and(|id| live.contains(&id)) => {}
                        Role::Fini
                            if call.receiver.is_some() && live.last() == call.receiver.as_ref() =>
                        {
                            live.pop();
                            normal.pop();
                        }
                        _ => return Err((block, "plugin/home-transition")),
                    }
                }
                pending.push((*fault_landing, true, live));
                pending.push((*normal_landing, faulted, normal));
            }
            Some(Inst::Return { .. } | Inst::ReturnFault { .. }) => {
                if !live.is_empty() {
                    return Err((block, "plugin/home-at-exit"));
                }
            }
            _ => pending.extend(
                body.successors_from_terminator()
                    .into_iter()
                    .map(|target| (target, faulted, live.clone())),
            ),
        }
    }
    if let Some(block) = external
        .into_iter()
        .find(|id| !reached.contains_key(&(*id, false)) && !reached.contains_key(&(*id, true)))
    {
        return Err((block, "plugin/unreachable-operation"));
    }
    Ok(())
}

fn same_box(left: &PluginInvokeV1, right: &PluginInvokeV1) -> bool {
    let (a, b) = (&left.declaration, &right.declaration);
    left.config == right.config
        && a.provider == b.provider
        && a.library == b.library
        && a.abi_version == b.abi_version
        && a.box_name == b.box_name
        && a.type_id == b.type_id
}

#[cfg(test)]
#[path = "invoke_plugin_tests.rs"]
mod tests;
