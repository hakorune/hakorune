//! Match exact Loop exit responsibilities against verified source scopes.
use super::*;

fn current_home_matches(
    binding: crate::mir::resolved_semantics::BindingRefV1,
    producer: &SourceProducer,
    home: &LiveHomeV1,
) -> bool {
    match (producer, home) {
        (SourceProducer::Text(TextProducer::Residence(actual)), LiveHomeV1::Text(expected)) =>
            actual == expected,
        (SourceProducer::Text(TextProducer::BranchNormal(actual)), LiveHomeV1::TextBranch(expected)) =>
            actual == expected,
        (SourceProducer::Dynamic(DynamicProducer::BindingRebind(actual)), LiveHomeV1::DynamicRebind(expected)) =>
            Rc::ptr_eq(actual, expected),
        (actual, LiveHomeV1::LoopCarrier { binding: slot, producer: expected }) =>
            binding == *slot && actual == expected,
        _ => false,
    }
}

pub(super) fn lexical_fault_carriers_covered(
    carriers: &BTreeMap<crate::mir::resolved_semantics::BindingRefV1, SourceLoopCarrierStateV2>,
    homes: &[LiveHomeV1],
) -> bool {
    carriers.iter().all(|(&binding, state)| {
        matches!(state.producer, SourceProducer::Text(TextProducer::Static { .. }))
            || homes.iter().any(|home| home.binding() == binding
                && current_home_matches(binding, &state.producer, home))
    })
}

pub(super) fn normal_port(
    input: ResolvedOwnerLoweringInputV1<'_>,
    source: &Summary,
    port: usize,
    homes: &[LiveHomeV1],
    carriers: &BTreeMap<
        crate::mir::resolved_semantics::BindingRefV1,
        SourceLoopCarrierStateV2,
    >,
) -> Result<(), String> {
    let port = source
        .ports
        .get(port)
        .ok_or_else(|| reject("execution-normal-port"))?;
    if port.homes() != homes {
        return Err(reject("execution-port-homes"));
    }
    let mut unique = BTreeSet::new();
    let mut ends = Vec::new();
    let text_bindings: BTreeSet<_> = source
        .headers
        .iter()
        .filter_map(|(binding, basis)| {
            (basis.entry_producer().class() == Class::String).then_some(*binding)
        })
        .collect();
    if carriers.iter().filter_map(|(&binding, state)| {
        matches!(state.producer, SourceProducer::Text(_)).then_some(binding)
    }).collect::<BTreeSet<_>>() != text_bindings {
        return Err(reject("execution-text-carrier-census"));
    }
    for home in homes.iter().rev() {
        let binding = input
            .core()
            .binding(home.binding())
            .ok_or_else(|| reject("execution-home-binding"))?;
        if !unique.insert(home.binding()) {
            return Err(reject("execution-home-duplicate"));
        }
        if port.crossed_scopes().contains(&binding.owner_scope()) {
            ends.push(home.clone());
        }
    }
    if ends.as_slice() != port.normal_ends() {
        return Err(reject("execution-normal-home-closure"));
    }
    port.next_iteration().map_err(reject)?;
    // A Break targets After. Header obligations were already sealed on
    // the original Backedge and Continue ports during the source walk.
    if matches!(port.kind, crate::mir::resolved_semantics::home_new_prefix::SourceLoopPortKindV1::Break(_)) {
        let retained = homes.iter().filter(|home| !ends.contains(home)).map(LiveHomeV1::binding);
        let prior = source.condition.prior_homes().iter().map(LiveHomeV1::binding);
        if !retained.eq(prior) {
            return Err(reject("execution-normal-home-closure"));
        }
    }
    verify_carrier_port(source, &port.kind, carriers, homes)?;
    Ok(())
}

fn verify_carrier_port(
    source: &Summary,
    port: &crate::mir::resolved_semantics::home_new_prefix::SourceLoopPortKindV1,
    carriers: &BTreeMap<
        crate::mir::resolved_semantics::BindingRefV1,
        SourceLoopCarrierStateV2,
    >,
    homes: &[LiveHomeV1],
) -> Result<(), String> {
    use crate::mir::resolved_semantics::home_new_prefix::SourceLoopPortKindV1 as Port;
    let edge = port.edge_v1();
    let after = matches!(port, Port::Break(_));
    let incoming = source.incoming_rows().map_err(reject)?;
    for (binding, state) in carriers {
        let mut rows = incoming
            .iter()
            .filter(|row| row.basis.binding() == *binding && Rc::ptr_eq(&row.basis, &state.basis))
            .flat_map(|row| {
                if after {
                    row.after_incoming().iter()
                } else {
                    row.header_incoming().iter()
                }
            })
            .filter(|row| row.edge == edge);
        let row = rows
            .next()
            .ok_or_else(|| reject("execution-text-edge-missing"))?;
        if rows.next().is_some() {
            return Err(reject("execution-text-edge-duplicate"));
        }
        let header = match &state.producer {
            SourceProducer::Text(TextProducer::Header(basis))
            | SourceProducer::Dynamic(DynamicProducer::Header(basis)) => Some(basis),
            _ => None,
        };
        let matches = state.producer == row.producer
            || header.is_some_and(|basis| Rc::ptr_eq(basis, &state.basis)
                && state.basis.entry_producer() == &row.producer);
        if !matches {
            return Err(reject("execution-text-edge-producer"));
        }
        if !matches!(state.producer, SourceProducer::Text(TextProducer::Static { .. }))
            && !homes.iter().any(|home| home.binding() == *binding
                && current_home_matches(*binding, &state.producer, home))
        {
            return Err(reject("execution-carrier-home"));
        }
    }
    Ok(())
}
