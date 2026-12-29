//! The current checked carrier producer and its Normal replacement.
use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SourceLoopCarrierStateV2 {
    pub(crate) basis: Rc<crate::mir::resolved_semantics::home_new_prefix::LoopHeaderValueBasisV1>,
    pub(crate) producer: SourceProducer,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceLoopOldResidenceV2 {
    ConditionalHeader,
    OwnedResidence,
}
#[derive(Debug)]
pub(crate) struct SourceLoopCarrierTransitionV2 {
    pub(crate) basis: Rc<crate::mir::resolved_semantics::home_new_prefix::LoopHeaderValueBasisV1>,
    pub(crate) evaluation: Rc<Source>,
    pub(crate) before: SourceProducer,
    pub(crate) after: SourceProducer,
    pub(crate) old_residence: SourceLoopOldResidenceV2,
}

type Binding = crate::mir::resolved_semantics::BindingRefV1;
type Rebind = crate::mir::resolved_semantics::home_new_prefix::CheckedBindingRebindFrameV1;

pub(super) fn initial_carrier_state(
    source: &Summary,
) -> Result<BTreeMap<Binding, SourceLoopCarrierStateV2>, String> {
    let mut carriers = BTreeMap::new();
    let replaced: BTreeSet<_> = source.body_expressions.iter().filter_map(|plan| {
        let frame = plan.rebind_frame()?;
        frame.retains_dynamic_root_v2().then_some(frame.target())
    }).collect();
    for (&binding, basis) in &source.headers {
        let producer = match basis.entry_producer() {
            SourceProducer::Text(_) => SourceProducer::Text(TextProducer::Header(Rc::clone(basis))),
            SourceProducer::Dynamic(entry) if replaced.contains(&binding) => {
                let support = entry.invocation_home_v1().ok_or_else(|| reject("execution-home-binding"))?;
                if !source.entry_homes.contains(&LiveHomeV1::Stable(support)) {
                    return Err(reject("execution-prior-homes"));
                }
                SourceProducer::Dynamic(DynamicProducer::Header(Rc::clone(basis)))
            }
            _ => continue,
        };
        carriers.insert(binding, SourceLoopCarrierStateV2 { basis: Rc::clone(basis), producer });
    }
    Ok(carriers)
}

pub(super) fn transition_rebind(
    rebind: &Rc<Rebind>,
    carriers: &mut BTreeMap<Binding, SourceLoopCarrierStateV2>,
) -> Result<Option<SourceLoopCarrierTransitionV2>, String> {
    let (basis, after) = if let Some(basis) = rebind.text_loop_carrier_v1() {
        (basis, SourceProducer::Text(TextProducer::Residence(rebind.text_acquisition_v1())))
    } else if let Some(basis) = rebind.owned_dynamic_loop_carrier_v2() {
        (basis, SourceProducer::Dynamic(DynamicProducer::BindingRebind(Rc::clone(rebind))))
    } else {
        return Ok(None);
    };
    let state = carriers.get_mut(&rebind.target())
        .filter(|state| Rc::ptr_eq(&state.basis, basis))
        .ok_or_else(|| reject("execution-text-rebind-basis"))?;
    let old_residence = classify_old_residence_v2(basis, &state.producer, &after)
        .ok_or_else(|| reject("execution-text-rebind-prior"))?;
    let before = std::mem::replace(&mut state.producer, after.clone());
    Ok(Some(SourceLoopCarrierTransitionV2 {
        basis: Rc::clone(basis), evaluation: Rc::clone(rebind.source()),
        before, after, old_residence,
    }))
}

pub(in crate::mir::loop_recipe_contract) fn classify_old_residence_v2(
    basis: &Rc<crate::mir::resolved_semantics::home_new_prefix::LoopHeaderValueBasisV1>,
    before: &SourceProducer,
    after: &SourceProducer,
) -> Option<SourceLoopOldResidenceV2> {
    Some(match (before, after) {
        (SourceProducer::Text(TextProducer::Header(actual)), SourceProducer::Text(_))
        | (SourceProducer::Dynamic(DynamicProducer::Header(actual)), SourceProducer::Dynamic(_))
            if Rc::ptr_eq(actual, basis) => SourceLoopOldResidenceV2::ConditionalHeader,
        (SourceProducer::Text(TextProducer::Residence(_)), SourceProducer::Text(_)) =>
            SourceLoopOldResidenceV2::OwnedResidence,
        (SourceProducer::Dynamic(DynamicProducer::BindingRebind(previous)), SourceProducer::Dynamic(_))
            if previous.retains_dynamic_root_v2() && previous.target() == basis.binding() => SourceLoopOldResidenceV2::OwnedResidence,
        (SourceProducer::Text(TextProducer::BranchNormal(source)), SourceProducer::Text(_))
            if source.is_owned_residence_tree_v1() => SourceLoopOldResidenceV2::OwnedResidence,
        (SourceProducer::Text(TextProducer::BranchNormal(source)), SourceProducer::Text(_))
            if source.is_loop_header_or_owned_residence_tree_v1(basis) => SourceLoopOldResidenceV2::ConditionalHeader,
        _ => return None,
    })
}
