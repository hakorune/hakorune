/*!
 * Generic value consumer facts.
 *
 * This module owns function-local consumer capability facts that backend
 * emitters may consume without re-scanning MIR JSON for semantic ownership.
 */

use super::{
    string_corridor_recognizer::match_method_set_call, MirFunction, MirInstruction, ValueId,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ValueConsumerFacts {
    pub direct_set_consumer: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct ValueConsumerUseCounts {
    direct_set_uses: usize,
    other_uses: usize,
}

fn record_other_uses(
    counts: &mut BTreeMap<ValueId, ValueConsumerUseCounts>,
    values: impl IntoIterator<Item = ValueId>,
) {
    let mut seen = BTreeSet::new();
    for value in values {
        if seen.insert(value) {
            counts.entry(value).or_default().other_uses += 1;
        }
    }
}

fn record_direct_set_consumer_use(
    counts: &mut BTreeMap<ValueId, ValueConsumerUseCounts>,
    value: ValueId,
) {
    counts.entry(value).or_default().direct_set_uses += 1;
}

fn record_instruction_uses(
    counts: &mut BTreeMap<ValueId, ValueConsumerUseCounts>,
    inst: &MirInstruction,
) {
    if let Some(store) = match_method_set_call(inst) {
        record_direct_set_consumer_use(counts, store.value);
        record_other_uses(
            counts,
            value_consumer_used_values(inst)
                .into_iter()
                .filter(|value| *value != store.value),
        );
        return;
    }

    record_other_uses(counts, value_consumer_used_values(inst));
}

fn value_consumer_used_values(inst: &MirInstruction) -> Vec<ValueId> {
    match inst {
        // Consumer facts also count the handler's exception slot as an observation.
        MirInstruction::Catch {
            exception_value, ..
        } => vec![*exception_value],
        _ => inst.used_values(),
    }
}

pub fn refresh_function_value_consumer_facts(function: &mut MirFunction) {
    let mut counts = BTreeMap::new();

    for block in function.blocks.values() {
        for inst in &block.instructions {
            record_instruction_uses(&mut counts, inst);
        }
        if let Some(term) = &block.terminator {
            record_instruction_uses(&mut counts, term);
        }
    }

    function.metadata.value_consumer_facts = counts
        .into_iter()
        .filter_map(|(value, counts)| {
            let facts = ValueConsumerFacts {
                direct_set_consumer: counts.direct_set_uses == 1 && counts.other_uses == 0,
            };
            facts.direct_set_consumer.then_some((value, facts))
        })
        .collect();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::Span;
    use crate::mir::definitions::call_unified::{CalleeBoxKind, TypeCertainty};
    use crate::mir::{BasicBlockId, EffectMask, MirType};

    fn method_call(
        dst: Option<ValueId>,
        receiver: ValueId,
        method: &str,
        args: Vec<ValueId>,
    ) -> MirInstruction {
        MirInstruction::call(
            dst,
            crate::mir::Callee::Method {
                box_name: "RuntimeDataBox".to_string(),
                method: method.to_string(),
                receiver: Some(receiver),
                certainty: TypeCertainty::Known,
                box_kind: CalleeBoxKind::RuntimeData,
            },
            args,
            EffectMask::PURE,
        )
    }

    fn make_function() -> MirFunction {
        crate::mir::test_support::pure_function(
            "main".to_string(),
            vec![MirType::Box("RuntimeDataBox".to_string())],
            MirType::Void,
        )
    }

    #[test]
    fn refresh_value_consumer_facts_marks_single_direct_set_value() {
        let mut function = make_function();
        let block = function
            .blocks
            .get_mut(&BasicBlockId::new(0))
            .expect("entry");
        block.instructions.extend([method_call(
            None,
            ValueId::new(0),
            "set",
            vec![ValueId::new(1), ValueId::new(2)],
        )]);
        block.instruction_spans.extend([Span::unknown()]);

        refresh_function_value_consumer_facts(&mut function);

        assert_eq!(
            function.metadata.value_consumer_facts.get(&ValueId::new(2)),
            Some(&ValueConsumerFacts {
                direct_set_consumer: true
            })
        );
        assert!(!function
            .metadata
            .value_consumer_facts
            .contains_key(&ValueId::new(1)));
    }

    #[test]
    fn refresh_value_consumer_facts_rejects_extra_uses() {
        let mut function = make_function();
        let block = function
            .blocks
            .get_mut(&BasicBlockId::new(0))
            .expect("entry");
        block.instructions.extend([
            method_call(
                None,
                ValueId::new(0),
                "set",
                vec![ValueId::new(1), ValueId::new(2)],
            ),
            MirInstruction::Return {
                value: Some(ValueId::new(2)),
            },
        ]);
        block.instruction_spans.extend([Span::unknown(); 2]);

        refresh_function_value_consumer_facts(&mut function);

        assert!(!function
            .metadata
            .value_consumer_facts
            .contains_key(&ValueId::new(2)));

        let mut counts = BTreeMap::new();
        let handler = MirInstruction::Catch {
            exception_type: None,
            exception_value: ValueId::new(2),
            handler_bb: BasicBlockId::new(0),
        };
        assert!(handler.used_values().is_empty());
        record_instruction_uses(&mut counts, &handler);
        assert_eq!(counts[&ValueId::new(2)].other_uses, 1);
    }

    #[test]
    fn refresh_value_consumer_facts_counts_typed_callee_targets_as_other_uses() {
        let mut function = make_function();
        let captured = ValueId::new(7);
        let me = ValueId::new(8);
        let block = function
            .blocks
            .get_mut(&BasicBlockId::new(0))
            .expect("entry");
        block.instructions.extend([
            MirInstruction::call(
                Some(ValueId::new(20)),
                crate::mir::Callee::Value(captured),
                vec![],
                EffectMask::PURE,
            ),
            MirInstruction::call(
                Some(ValueId::new(21)),
                crate::mir::Callee::Closure {
                    params: vec!["x".to_string()],
                    captures: vec![("captured".to_string(), captured)],
                    me_capture: Some(me),
                },
                vec![],
                EffectMask::PURE,
            ),
            method_call(
                None,
                ValueId::new(0),
                "set",
                vec![ValueId::new(1), captured],
            ),
            method_call(None, ValueId::new(0), "set", vec![ValueId::new(2), me]),
        ]);
        block.instruction_spans.extend([Span::unknown(); 4]);

        refresh_function_value_consumer_facts(&mut function);

        assert!(!function
            .metadata
            .value_consumer_facts
            .contains_key(&captured));
        assert!(!function.metadata.value_consumer_facts.contains_key(&me));
    }

    #[test]
    fn refresh_value_consumer_facts_ignores_typed_func_and_dst_decoration() {
        let mut function = make_function();
        let stale_func = ValueId::new(55);
        let block = function
            .blocks
            .get_mut(&BasicBlockId::new(0))
            .expect("entry");
        block.instructions.extend([
            MirInstruction::call(
                Some(ValueId::new(56)),
                crate::mir::Callee::Global(crate::mir::test_global_target("global".to_string())),
                vec![],
                EffectMask::PURE,
            ),
            method_call(
                None,
                ValueId::new(0),
                "set",
                vec![ValueId::new(1), stale_func],
            ),
        ]);
        block.instruction_spans.extend([Span::unknown(); 2]);

        refresh_function_value_consumer_facts(&mut function);

        assert_eq!(
            function.metadata.value_consumer_facts.get(&stale_func),
            Some(&ValueConsumerFacts {
                direct_set_consumer: true
            })
        );
        assert!(!function
            .metadata
            .value_consumer_facts
            .contains_key(&ValueId::new(56)));
    }
}
