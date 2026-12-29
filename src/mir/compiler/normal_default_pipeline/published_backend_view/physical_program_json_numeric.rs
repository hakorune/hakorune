//! Physical scalar wire rows and already-issued coordinate obligations.
//! No declaration, range proof or semantic permission is inferred here.
use super::super::physical_program::typed_wire_unary;
use super::*;

pub(super) fn range_check(
    input: Option<&PublishedLifecyclePhysicalAbiInputV1<'_>>, function: u32,
    context: Option<CallContext<'_>>,
) -> Value {
    context.and_then(|(_, _, (block, index), _)|
        input.and_then(|input| input.exact_numeric_check_at(function, block.0, index)))
        .map(|declared_type| json!({"kind": "dynamic_integer_range", "declared_type": declared_type}))
        .unwrap_or_else(|| json!({"kind": "none"}))
}

// A typed unary folds a block-local constant into the existing wire operations.
#[derive(Default)]
pub(super) struct UnaryProjection {
    blocks: BTreeMap<BasicBlockId, Vec<(crate::mir::UnaryOp, u32, ValueId)>>,
}

impl UnaryProjection {
    pub(super) fn issue(function: &PublishedLifecyclePhysicalFunctionV1<'_>) -> Result<Self, String> {
        let mut first = function.blocks().iter().flat_map(|block| {
            let mut seen = Vec::new();
            block.instructions().iter().filter_map(move |row| {
                let (op, _, _) = typed_wire_unary(row.instruction(), function.value_types())?;
                if seen.contains(&op) { return None; }
                seen.push(op);
                Some((block.id(), op, row.index()))
            })
        }).peekable();
        if first.peek().is_none() {
            return Ok(Self::default());
        }
        let (definitions, _) = crate::mir::value_origin::indexed_value_definitions(function.function());
        let uses = function.function().blocks.values()
            .flat_map(crate::mir::BasicBlock::all_instructions)
            .flat_map(MirInstruction::used_values);
        let mut next = definitions.keys().chain(function.value_types().keys()).copied()
            .chain(uses).map(|id| id.0).max().unwrap_or_default();
        let mut projection = Self::default();
        for (block, op, index) in first {
            next = next.checked_add(1).ok_or_else(|| fault("bool-not-value-id"))?;
            projection.blocks.entry(block).or_default().push((op, index, ValueId(next)));
        }
        Ok(projection)
    }

    pub(super) fn index(&self, block: BasicBlockId, source_index: u32) -> Result<u32, String> {
        // The C wire uses dense indices. Source evidence always keeps its original index.
        let offset = self.blocks.get(&block).into_iter().flatten()
            .filter(|(_, first, _)| *first <= source_index).count() as u32;
        source_index.checked_add(offset).ok_or_else(|| fault("instruction-index"))
    }

    pub(super) fn encode(
        &self,
        block: BasicBlockId,
        index: u32,
        row: &MirInstruction,
        function: &PublishedLifecyclePhysicalFunctionV1<'_>,
        instructions: &mut Vec<Value>,
    ) -> Result<bool, String> {
        let Some((op, dst, operand)) = typed_wire_unary(row, function.value_types()) else {
            return Ok(false);
        };
        let (_, first, constant) = self.blocks.get(&block).into_iter().flatten()
            .find(|(kind, _, _)| *kind == op).ok_or_else(|| fault("bool-not-block"))?;
        let boolean = op == crate::mir::UnaryOp::Not;
        let output_index = self.index(block, index)?;
        let constant_index = self.index(block, *first)? - 1;
        if index == *first {
            let instruction = if boolean { encode_bool_constant(*constant, false) }
                else { json!({ "op": "const_i64", "dst": constant.0, "value": 0 }) };
            instructions.push(json!({ "index": constant_index, "instruction": instruction }));
        }
        let instruction = if boolean { encode_comparison(dst, operand, *constant, "eq") }
            else { json!({ "op": "sub", "dst": dst.0, "lhs": constant.0, "rhs": operand.0 }) };
        if !boolean {
            let zero = instructions.get(constant_index as usize)
                .ok_or_else(|| fault("instruction-unsupported"))?;
            verify_integer_negation(zero, &instruction, *constant, dst, operand)?;
        }
        instructions.push(json!({ "index": output_index, "instruction": instruction }));
        Ok(true)
    }
}

pub(super) fn verify_integer_negation(zero: &Value, row: &Value, constant: ValueId, dst: ValueId, operand: ValueId) -> Result<(), String> {
    let zero = &zero["instruction"];
    if zero["op"] == "const_i64" && zero["dst"] == constant.0 && zero["value"] == 0
        && row["op"] == "sub" && row["dst"] == dst.0 && row["lhs"] == constant.0
        && row["rhs"] == operand.0
    {
        Ok(())
    } else {
        Err(fault("instruction-unsupported"))
    }
}
