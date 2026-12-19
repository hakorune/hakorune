use std::collections::BTreeSet;

use crate::mir::value_origin::{resolve_value_origin, ValueDefMap};
use crate::mir::{MirFunction, MirInstruction, ValueId};

use super::state::FieldKey;
use super::value_analysis::box_name_for_value;

fn typed_object_collection_field_key(
    function: &MirFunction,
    def_map: &ValueDefMap,
    value: ValueId,
) -> Option<FieldKey> {
    typed_object_collection_field_key_inner(function, def_map, value, &mut BTreeSet::new())
}

fn typed_object_collection_field_key_inner(
    function: &MirFunction,
    def_map: &ValueDefMap,
    value: ValueId,
    visiting: &mut BTreeSet<ValueId>,
) -> Option<FieldKey> {
    let origin = resolve_value_origin(function, def_map, value);
    if !visiting.insert(origin) {
        return None;
    }
    let (block_id, instruction_index) = def_map.get(&origin).copied()?;
    let block = function.blocks.get(&block_id)?;
    let field_key = match block.instructions.get(instruction_index)? {
        MirInstruction::FieldGet { base, field, .. } => {
            let box_name = box_name_for_value(function, def_map, *base)?;
            Some((box_name, field.clone()))
        }
        MirInstruction::Phi { inputs, .. } if !inputs.is_empty() => {
            let mut field_key = None;
            for (_, input) in inputs {
                let next =
                    typed_object_collection_field_key_inner(function, def_map, *input, visiting)?;
                field_key = match field_key {
                    None => Some(next),
                    Some(existing) if existing == next => Some(existing),
                    _ => return None,
                };
            }
            field_key
        }
        _ => None,
    };
    visiting.remove(&origin);
    field_key
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mir::value_origin::build_value_def_map;
    use crate::mir::{BasicBlock, BasicBlockId, MirType};

    #[test]
    fn collection_field_key_returns_none_for_self_referential_phi() {
        let mut function = crate::mir::test_support::pure_function(
            "cycle".to_string(),
            vec![],
            MirType::Void,
        );
        let mut block = BasicBlock::new(BasicBlockId::new(0));
        block.add_instruction(MirInstruction::Phi {
            dst: ValueId::new(1),
            inputs: vec![
                (BasicBlockId::new(0), ValueId::new(1)),
                (BasicBlockId::new(0), ValueId::new(2)),
            ],
            type_hint: None,
        });
        block.add_instruction(MirInstruction::FieldGet {
            dst: ValueId::new(2),
            base: ValueId::new(3),
            field: "items".to_string(),
            declared_type: None,
        });
        function.add_block(block);

        let def_map = build_value_def_map(&function);
        assert_eq!(
            typed_object_collection_field_key(&function, &def_map, ValueId::new(1)),
            None
        );
    }
}
