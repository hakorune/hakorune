//! Corroborate SAME child packets against the source writer's ordered frames.
use super::*;
use crate::mir::builder::EmittedSourceLoopGraphV2;

impl EmittedSourceLoopProjectionV2 {
    pub(super) fn validate_frames_v2(
        &self,
        graph: &EmittedSourceLoopGraphV2,
        context: CallValidationContextV1<'_>,
        function: &MirFunction,
        finishing: Option<&crate::mir::normal_callable_semantic_package::ordinary_new_coseal::local_commit::physical_boundary::FinishedBindings>,
        validate_children: bool,
    ) -> Result<Vec<RootLifecyclePrefixBindingGroupV1>, String> {
        let mut children = self.snapshot();
        let completing = self.completion.get().is_none();
        if !Rc::ptr_eq(self.product(), &graph.product)
            || children.len() != self.expected.len()
            || children.len() != graph.frames.len() + graph.effects.iter().filter(|row| row.packet.is_some()).count() + graph.children.len()
        {
            return Err(freeze("source-loop/frame-census"));
        }
        let mut index = 0;
        for (child, expected) in children.iter_mut().zip(&self.expected) {
            if let LifecyclePrefixSourceV1::Call { site, statement, .. } = expected {
                let mut rows = graph.effects.iter().filter(|row| row.packet.as_ref().is_some_and(|packet| packet.site() == site));
                let row = rows
                    .next()
                    .ok_or_else(|| freeze("source-loop/call-source"))?;
                let mut calls = graph
                    .product
                    .schedule()
                    .calls_v2()
                    .filter_map(|step| match step {
                        crate::mir::loop_recipe_contract::SourceLoopScheduledStepV2::Call {
                            site: original,
                            observation,
                            result,
                            ..
                        } if original == statement && observation.site() == site => {
                            Some((observation, result))
                        }
                        _ => None,
                    });
                let (observation, result) = calls
                    .next()
                    .ok_or_else(|| freeze("source-loop/call-source"))?;
                if calls.next().is_some()
                    || rows.next().is_some()
                    || !child.matches_source(expected)
                    || row.packet.as_ref().is_none_or(|packet| !child.same_effect_packet_v2(packet))
                    || row.result.is_some() != result.is_some()
                {
                    return Err(freeze("source-loop/call-source"));
                }
                child.corroborate_loop_call_v2(
                    observation,
                    row.entry,
                    row.end,
                    row.result.as_ref().map(|relation| relation.values().0),
                    context,
                    function,
                    finishing.is_none(),
                )?;
                child.check_result_relation_v2(row.result.as_ref(), completing)?;
                child.check_physical_bindings_v1(function, finishing)?;
                if validate_children {
                    child.validate_recorded_in_context(context, function, finishing)?;
                }
                continue;
            }
            if let LifecyclePrefixSourceV1::Loop { product, .. } = expected {
                // A child Loop group is its own completed source product; this
                // parent corroborates the SAME product and its recorded group.
                let mut rows = graph.children.iter().filter(|row| Rc::ptr_eq(&row.product, product));
                let row = rows.next().ok_or_else(|| freeze("source-loop/child-loop-source"))?;
                let packet = child.source_loop_rc().ok_or_else(|| freeze("source-loop/child-loop-packet"))?;
                if rows.next().is_some() || !child.matches_source(expected)
                    || !Rc::ptr_eq(packet.product(), &row.product) {
                    return Err(freeze("source-loop/child-loop-source"));
                }
                child.check_physical_bindings_v1(function, finishing)?;
                if validate_children {
                    child.validate_recorded_in_context(context, function, finishing)?;
                }
                continue;
            }
            if let LifecyclePrefixSourceV1::OwnedArrayAppend { site, .. }
                | LifecyclePrefixSourceV1::FieldArrayAppend { site, .. } = expected
            {
                let mut rows = graph.effects.iter().filter(|row| row.packet.as_ref().is_some_and(|packet| packet.site() == site));
                let row = rows
                    .next()
                    .ok_or_else(|| freeze("source-loop/append-source"))?;
                if rows.next().is_some()
                    || !child.matches_source(expected)
                    || row.packet.as_ref().is_none_or(|packet| !child.same_effect_packet_v2(packet))
                {
                    return Err(freeze("source-loop/append-source"));
                }
                child.check_physical_bindings_v1(function, finishing)?;
                if validate_children {
                    child.validate_recorded_in_context(context, function, finishing)?;
                }
                continue;
            }
            let observed = graph
                .frames
                .get(index)
                .ok_or_else(|| freeze("source-loop/frame-census"))?;
            if index != observed.index || !child.matches_source(expected)
                || observed.canonical.values().1 != observed.value
            {
                return Err(freeze("source-loop/frame-source"));
            }
            match expected {
                LifecyclePrefixSourceV1::InitializerExpression { .. } => {
                    let packet = child.initializer()
                        .ok_or_else(|| freeze("source-loop/initializer-packet"))?;
                    packet.corroborate_binding_write_loop_v2(
                        context.ledger(), observed.entry, observed.end, packet.value(), observed.value,
                    )?;
                }
                LifecyclePrefixSourceV1::BindingRebind { .. } => {
                    let packet = child.rebind()
                        .ok_or_else(|| freeze("source-loop/rebind-packet"))?;
                    packet.corroborate_binding_write_loop_v2(
                        context.ledger(), observed.entry, observed.end, packet.value(), observed.value,
                    )?;
                }
                LifecyclePrefixSourceV1::BoolCondition { frame, .. } => {
                    let materialization = observed
                        .condition
                        .as_ref()
                        .ok_or_else(|| freeze("source-loop/condition-materialization"))?;
                    let targets = observed
                        .targets
                        .ok_or_else(|| freeze("source-loop/condition-targets"))?;
                    child
                        .bool_condition()
                        .ok_or_else(|| freeze("source-loop/condition-packet"))?
                        .corroborate_loop_frame_v2(
                            &graph.product,
                            frame,
                            observed.entry,
                            observed.end,
                            observed.value,
                            materialization,
                            targets,
                        )?;
                }
                LifecyclePrefixSourceV1::PrintExpression { .. } => {
                    child
                        .print_expression()
                        .ok_or_else(|| freeze("source-loop/print-packet"))?
                        .corroborate_loop_frame_v2(context.ledger(), observed.entry, observed.end)?;
                }
                _ => return Err(freeze("source-loop/frame-purpose")),
            }
            child.require_sealed_condition_v1()?;
            child.check_result_relation_v2(Some(&observed.canonical), completing)?;
            child.check_physical_bindings_v1(function, finishing)?;
            if validate_children {
                child.validate_recorded_in_context(context, function, finishing)?;
            }
            index += 1;
        }
        if index != graph.frames.len() {
            return Err(freeze("source-loop/frame-census"));
        }
        Ok(children)
    }
}

impl RootLifecyclePrefixBindingGroupV1 {
    fn check_result_relation_v2(
        &mut self,
        source: Option<&Rc<crate::mir::builder::LocalSsaPhysicalRelationV1>>,
        completing: bool,
    ) -> Result<(), String> {
        match (completing, self.result_relation.as_ref(), source) {
            (true, None, original) => self.result_relation = original.cloned(),
            (false, None, None) => {}
            (false, Some(old), Some(original)) if Rc::ptr_eq(old, original) => {}
            _ => return Err(freeze("source-loop/frame-result")),
        }
        Ok(())
    }
}
