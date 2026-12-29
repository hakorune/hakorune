//! Atomic source Loop After publication and its retained product lookup.
use super::*;

impl PrefixLocalFlow<'_> {
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn apply_source_loop_after_v2(
        &mut self,
        product: std::rc::Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>,
        homes: &mut HomesV1,
    ) -> bool {
        if product.source.source.owner() != self.input.owner()
            || product.source.entry_homes.as_ref() != &**homes
        {
            return false;
        }
        let flow = match self.input.core().expression_source().value_flow() {
            Some(flow) => flow,
            None => return false,
        };
        #[derive(Clone, Copy)]
        enum AfterClass { Scalar, Text, Dynamic }
        let updated: Vec<_> = product.source.headers.iter().map(|(binding, basis)| {
            if basis.entry_producer().scalar().is_some() {
                self.can_rebind_integer_v1(*binding, homes).then_some((*binding, AfterClass::Scalar))
            } else if basis.entry_producer().class()
                == crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::String {
                self.text_producer_for_value_v1(*binding, basis.entry(), flow, homes)
                    .filter(|(origin, producer)| *origin == basis.entry_origin()
                        && matches!(basis.entry_producer(), SourceLoopValueProducerV1::Text(expected) if expected == producer))
                    .map(|_| (*binding, AfterClass::Text))
            } else if basis.entry_producer().class()
                == crate::mir::resolved_value_profile::expression_class::ExpressionValueClassV1::Dynamic {
                let owns = product.source.rebinds_dynamic_carrier_v2(*binding);
                let home_matches = if owns {
                    basis.admits_dynamic_carrier_home_v2(homes)
                } else {
                    !homes.iter().any(|home| home.binding() == *binding)
                };
                let Some((after, _)) = flow.loop_join(product.source.source.site(), *binding, Join::LoopAfter) else {
                    return None;
                };
                let incoming = product.source.incoming.as_ref().ok()?;
                let mut rows = incoming.iter().filter(|row| row.after == after
                    && row.basis.binding() == *binding && Rc::ptr_eq(&row.basis, basis));
                (home_matches && rows.next().is_some() && rows.next().is_none())
                    .then_some((*binding, AfterClass::Dynamic))
            } else {
                None
            }
        }).collect::<Option<Vec<_>>>().unwrap_or_default();
        if updated.len() != product.source.headers.len() || updated.is_empty() {
            return false;
        }
        let mut plans = self.expression_plans.borrow_mut();
        let indices: Vec<_> = plans
            .iter()
            .enumerate()
            .filter_map(|(index, plan)| {
                std::rc::Rc::ptr_eq(plan.source(), product.source.condition.source())
                    .then_some(index)
            })
            .collect();
        if indices.len() != 1 {
            return false;
        }
        if !plans[indices[0]].attach_loop_recipe_v2(Rc::clone(&product)) {
            return false;
        }
        drop(plans);
        self.forget_loop_mutable_narrowing(product.source.source.site());
        let mut after_homes = HomesV1::snapshot(product.source.condition.prior_homes());
        for (binding, class) in updated {
            match class {
                AfterClass::Text => {
                    self.store(binding, StoredLocal::LoopText { product: Rc::clone(&product) });
                    let producer = SourceLoopValueProducerV1::Text(SourceLoopTextProducerV1::After { product: product.clone(), binding });
                    if !after_homes.replace_loop_carrier_v1(LiveHomeV1::LoopCarrier { binding, producer }) {
                        return false;
                    }
                }
                AfterClass::Dynamic => {
                    self.store(binding, StoredLocal::TaggedDynamic);
                    if product.source.rebinds_dynamic_carrier_v2(binding) {
                        let producer = SourceLoopValueProducerV1::Dynamic(
                            SourceLoopDynamicProducerV1::After { product: Rc::clone(&product), binding },
                        );
                        let home = LiveHomeV1::LoopCarrier { binding, producer };
                        if !after_homes.replace_loop_carrier_v1(home) {
                            return false;
                        }
                    } else {
                        after_homes.release(binding);
                    }
                }
                AfterClass::Scalar => self.store(
                    binding,
                    StoredLocal::Trivial(Some(SourceScalarKind::Integer)),
                ),
            }
        }
        homes.commit(after_homes);
        true
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn source_loop_after_for_value_v2(
        &self,
        flow: &Arc<VerifiedSourceValueFlowV1>,
        value: SourceValueRefV1,
    ) -> Option<CurrentScalarProducerV1> {
        let plans = self.expression_plans.borrow();
        let mut matching = plans
            .iter()
            .filter_map(|plan| plan.loop_recipe_v2())
            .flat_map(|product| {
                product
                    .source
                    .incoming
                    .as_ref()
                    .ok()
                    .into_iter()
                    .flat_map(move |rows| rows.iter())
                    .filter(move |row| {
                        row.after == value
                            && row.basis.entry_producer().scalar().is_some()
                            && Arc::ptr_eq(&row.basis.flow, flow)
                    })
                    .map(move |row| (product, row.basis.binding()))
            });
        let (product, binding) = matching.next()?;
        if matching.next().is_some() {
            return None;
        }
        Some(CurrentScalarProducerV1::LoopAfter {
            product: Rc::clone(product),
            binding,
        })
    }
}
