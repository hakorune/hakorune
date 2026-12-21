// Pure call-shape matching used by the passive dead-text region plan.
// This module owns no plan state and issues no semantic target.

use crate::mir::string_corridor_names::is_len_method_name;
use crate::mir::{Callee, MirInstruction, ValueId};

pub(crate) fn match_dead_text_len_call(inst: &MirInstruction) -> Option<(ValueId, Vec<ValueId>)> {
    match inst {
        MirInstruction::Call(call) => match &call.callee {
            Callee::Method {
                method,
                receiver: Some(receiver),
                ..
            } if is_len_method_name(method) => {
                let mut values = vec![*receiver];
                values.extend(call.args.iter().copied());
                Some((call.dst?, values))
            }
            callee => {
                let handle = crate::mir::string_corridor_recognizer::lowered_len_handle(callee, &call.args)?;
                Some((call.dst?, vec![handle]))
            }
        },

        _ => None,
    }
}
