//! Source Loop registration and optional normal continuation publication.
use super::*;

impl PrefixLocalFlow<'_> {
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn publish_source_loop_v2(
        &mut self,
        product: std::rc::Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopProductV2>,
        homes: &mut HomesV1,
    ) -> Result<std::ops::ControlFlow<()>, &'static str> {
        if product.source.source.owner() != self.input.owner()
            || product.source.entry_homes.as_ref() != &**homes
        {
            return Err("source Loop entry homes mismatch");
        }
        let (condition_false, reaches_break) = product.source.normal_exit_ports_v1()?;
        if !condition_false && !reaches_break {
            self.register_source_loop_v2(&product)?;
            return Ok(std::ops::ControlFlow::Break(()));
        }
        let flow = self.input.core().expression_source().value_flow()
            .ok_or("source Loop value flow missing")?;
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
                let mut rows = incoming.iter().filter(|row| row.after == Some(after)
                    && row.basis.binding() == *binding && Rc::ptr_eq(&row.basis, basis));
                (home_matches && rows.next().is_some() && rows.next().is_none())
                    .then_some((*binding, AfterClass::Dynamic))
            } else {
                None
            }
        }).collect::<Option<Vec<_>>>().filter(|updates| !updates.is_empty())
            .ok_or("source Loop After binding census mismatch")?;
        let mut after_homes = HomesV1::snapshot(product.source.condition.prior_homes());
        for &(binding, class) in &updated {
            match class {
                AfterClass::Text => {
                    let producer = SourceLoopValueProducerV1::Text(SourceLoopTextProducerV1::After { product: product.clone(), binding });
                    if !after_homes.replace_loop_carrier_v1(LiveHomeV1::LoopCarrier { binding, producer }) {
                        return Err("source Loop After home mismatch");
                    }
                }
                AfterClass::Dynamic => {
                    if product.source.rebinds_dynamic_carrier_v2(binding) {
                        let producer = SourceLoopValueProducerV1::Dynamic(
                            SourceLoopDynamicProducerV1::After { product: Rc::clone(&product), binding },
                        );
                        let home = LiveHomeV1::LoopCarrier { binding, producer };
                        if !after_homes.replace_loop_carrier_v1(home) {
                            return Err("source Loop After home mismatch");
                        }
                    } else {
                        after_homes.release(binding);
                    }
                }
                AfterClass::Scalar => {}
            }
        }
        self.register_source_loop_v2(&product)?;
        self.forget_loop_mutable_narrowing(product.source.source.site());
        for (binding, class) in updated {
            let local = match class {
                AfterClass::Text => StoredLocal::LoopText { product: Rc::clone(&product) },
                AfterClass::Dynamic => StoredLocal::TaggedDynamic,
                AfterClass::Scalar => StoredLocal::Trivial(Some(SourceScalarKind::Integer)),
            };
            self.store(binding, local);
        }
        homes.commit(after_homes);
        Ok(std::ops::ControlFlow::Continue(()))
    }

    fn register_source_loop_v2(
        &self, product: &Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopProductV2>,
    ) -> Result<(), &'static str> {
        let mut plans = self.expression_plans.borrow_mut();
        let mut plans = plans.iter_mut()
            .filter(|plan| Rc::ptr_eq(plan.source(), product.source.condition.source()));
        let plan = plans.next().ok_or("source Loop condition plan missing")?;
        if plans.next().is_some() || !plan.attach_loop_product_v2(Rc::clone(product)) {
            return Err("source Loop condition plan already registered");
        }
        Ok(())
    }
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn source_loop_after_for_value_v2(
        &self,
        flow: &Arc<VerifiedSourceValueFlowV1>,
        value: SourceValueRefV1,
    ) -> Option<CurrentScalarProducerV1> {
        let plans = self.expression_plans.borrow();
        let mut matching = plans
            .iter()
            .filter_map(|plan| plan.loop_product_v2())
            .flat_map(|product| {
                product
                    .source
                    .incoming
                    .as_ref()
                    .ok()
                    .into_iter()
                    .flat_map(move |rows| rows.iter())
                    .filter(move |row| {
                        row.after == Some(value)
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
