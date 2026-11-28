//! Phase 189: JoinIR ID Remapper - ValueId/BlockId ID空間変換の独立化
//!
//! 責務:
//! - ValueId/BlockId の ID割り当て
//! - JoinIR fragment → host MIR への ID変換
//! - 決定性を重視した実装

use crate::mir::instruction::ArrayReadOperationV1;
use crate::mir::{BasicBlockId, MirInstruction, ValueId};
#[path = "joinir_id_remapper_values.rs"]
mod values;
use std::collections::BTreeMap; // Phase 222.5-E: HashMap → BTreeMap for determinism

/// JoinIR ID space を host MIR ID space に変換する
pub struct JoinIrIdRemapper {
    /// (func_name, old_block_id) → new_block_id のマッピング
    /// Phase 222.5-E: HashMap → BTreeMap for determinism
    block_map: BTreeMap<(String, BasicBlockId), BasicBlockId>,
    /// old_value_id → new_value_id のマッピング
    /// Phase 222.5-E: HashMap → BTreeMap for determinism
    value_map: BTreeMap<ValueId, ValueId>,
}

impl JoinIrIdRemapper {
    pub fn new() -> Self {
        Self {
            // Phase 222.5-E: HashMap → BTreeMap for determinism
            block_map: BTreeMap::new(),
            value_map: BTreeMap::new(),
        }
    }

    /// Block ID mapping を取得
    pub fn get_block(&self, func_name: &str, old_id: BasicBlockId) -> Option<BasicBlockId> {
        self.block_map
            .get(&(func_name.to_string(), old_id))
            .copied()
    }

    /// Value ID mapping を取得
    pub fn get_value(&self, old_id: ValueId) -> Option<ValueId> {
        self.value_map.get(&old_id).copied()
    }

    /// Block mapping を設定
    pub fn set_block(&mut self, func_name: String, old_id: BasicBlockId, new_id: BasicBlockId) {
        self.block_map.insert((func_name, old_id), new_id);
    }

    /// Value mapping を設定
    pub fn set_value(&mut self, old_id: ValueId, new_id: ValueId) {
        self.value_map.insert(old_id, new_id);
    }

    /// 命令を新しい ID空間にリマップ
    pub fn remap_instruction(&self, inst: &MirInstruction) -> MirInstruction {
        use crate::mir::EdgeArgs;
        use crate::mir::MirInstruction::*;

        let remap = |v: ValueId| self.value_map.get(&v).copied().unwrap_or(v);
        let remap_edge_args = |edge_args: &Option<EdgeArgs>| {
            edge_args.as_ref().map(|args| EdgeArgs {
                layout: args.layout,
                values: args.values.iter().map(|&v| remap(v)).collect(),
            })
        };
        let remap_callee = |callee: &crate::mir::Callee| -> crate::mir::Callee {
            match callee {
                crate::mir::Callee::Global(name) => crate::mir::Callee::Global(name.clone()),
                crate::mir::Callee::Method {
                    box_name,
                    method,
                    receiver,
                    certainty,
                    box_kind,
                } => crate::mir::Callee::Method {
                    box_name: box_name.clone(),
                    method: method.clone(),
                    receiver: receiver.map(remap),
                    certainty: *certainty,
                    box_kind: *box_kind,
                },
                crate::mir::Callee::SameModuleInstance { key, receiver } => {
                    crate::mir::Callee::SameModuleInstance {
                        key: key.clone(),
                        receiver: remap(*receiver),
                    }
                }
                crate::mir::Callee::BirthConstructor { key, receiver } => {
                    crate::mir::Callee::BirthConstructor {
                        key: key.clone(),
                        receiver: remap(*receiver),
                    }
                }
                crate::mir::Callee::Constructor { box_type } => crate::mir::Callee::Constructor {
                    box_type: box_type.clone(),
                },
                crate::mir::Callee::Closure {
                    params,
                    captures,
                    me_capture,
                } => crate::mir::Callee::Closure {
                    params: params.clone(),
                    captures: captures
                        .iter()
                        .map(|(name, value)| (name.clone(), remap(*value)))
                        .collect(),
                    me_capture: me_capture.map(remap),
                },
                crate::mir::Callee::Value(v) => crate::mir::Callee::Value(remap(*v)),
                crate::mir::Callee::Extern(name) => crate::mir::Callee::Extern(name.clone()),
            }
        };

        match inst {
            Const { dst, value } => Const {
                dst: remap(*dst),
                value: value.clone(),
            },
            UnaryOp { dst, op, operand } => UnaryOp {
                dst: remap(*dst),
                op: *op,
                operand: remap(*operand),
            },
            BinOp { dst, op, lhs, rhs } => BinOp {
                dst: remap(*dst),
                op: *op,
                lhs: remap(*lhs),
                rhs: remap(*rhs),
            },
            Compare { dst, op, lhs, rhs } => Compare {
                dst: remap(*dst),
                op: *op,
                lhs: remap(*lhs),
                rhs: remap(*rhs),
            },
            NullCompare { dst, op, lhs, rhs } => NullCompare {
                dst: remap(*dst),
                op: *op,
                lhs: remap(*lhs),
                rhs: remap(*rhs),
            },
            Load { dst, ptr } => Load {
                dst: remap(*dst),
                ptr: remap(*ptr),
            },
            StaticDataLoad {
                dst,
                source_name,
                symbol,
                element,
                len,
                align,
                index,
            } => StaticDataLoad {
                dst: remap(*dst),
                source_name: source_name.clone(),
                symbol: symbol.clone(),
                element: element.clone(),
                len: *len,
                align: *align,
                index: remap(*index),
            },
            Store { value, ptr } => Store {
                value: remap(*value),
                ptr: remap(*ptr),
            },
            MapLiteralEntryWrite {
                receiver,
                key,
                value,
            } => MapLiteralEntryWrite {
                receiver: remap(*receiver),
                key: remap(*key),
                value: remap(*value),
            },
            ArrayElementWrite {
                site_id,
                dst,
                kind,
                producer,
                receiver,
                index,
                value,
            } => ArrayElementWrite {
                site_id: *site_id,
                dst: dst.map(|value| remap(value)),
                kind: *kind,
                producer: *producer,
                receiver: remap(*receiver),
                index: index.map(|value| remap(value)),
                value: remap(*value),
            },
            StringIndexOf { dst, value, needle } => {
                let (mut value, mut needle) = (value.clone(), needle.clone());
                value.rewrite_value(|v| *v = remap(*v));
                needle.rewrite_value(|v| *v = remap(*v));
                StringIndexOf { dst: remap(*dst), value, needle }
            }
            StringCompare { dst, op, left, right } => {
                let (mut left, mut right) = (left.clone(), right.clone());
                left.rewrite_value(|v| *v = remap(*v));
                right.rewrite_value(|v| *v = remap(*v));
                StringCompare { dst: remap(*dst), op: *op, left, right }
            }
            StringLength { dst, value } => {
                let mut value = value.clone();
                value.rewrite_value(|v| *v = remap(*v));
                StringLength { dst: remap(*dst), value }
            }
            ArrayRead {
                site_id,
                dst,
                receiver,
                operation,
            } => ArrayRead {
                site_id: *site_id,
                dst: dst.map(|value| remap(value)),
                receiver: remap(*receiver),
                operation: remap_array_read(*operation, |value| remap(value)),
            },
            ArrayStateContractClaim { contract_id, array } => ArrayStateContractClaim {
                contract_id: contract_id.clone(),
                array: remap(*array),
            },
            MemOp {
                region,
                kind,
                dst,
                operands,
                access,
                effects,
            } => MemOp {
                region: *region,
                kind: *kind,
                dst: dst.map(remap),
                operands: operands.iter().map(|&v| remap(v)).collect(),
                access: access.clone(),
                effects: *effects,
            },
            PinnedTextOp { dst, plan, kind } => {
                let mut kind = *kind;
                kind.rewrite_values(|id| *id = remap(*id));
                PinnedTextOp {
                    dst: remap(*dst),
                    plan: *plan,
                    kind,
                }
            }
            ObjectFieldGet { dst, base, field } => ObjectFieldGet {
                dst: remap(*dst),
                base: remap(*base),
                field: *field,
            },
            FieldGet {
                dst,
                base,
                field,
                declared_type,
            } => FieldGet {
                dst: remap(*dst),
                base: remap(*base),
                field: field.clone(),
                declared_type: declared_type.clone(),
            },
            FieldSet {
                base,
                field,
                value,
                declared_type,
            } => FieldSet {
                base: remap(*base),
                field: field.clone(),
                value: remap(*value),
                declared_type: declared_type.clone(),
            },
            WeakFieldWrite {
                site_id,
                contract_id,
                base,
                field_index,
                value,
            } => WeakFieldWrite {
                site_id: *site_id,
                contract_id: contract_id.clone(),
                base: remap(*base),
                field_index: *field_index,
                value: remap(*value),
            },
            VariantMake {
                dst,
                enum_name,
                variant,
                tag,
                payload,
                payload_type,
            } => VariantMake {
                dst: remap(*dst),
                enum_name: enum_name.clone(),
                variant: variant.clone(),
                tag: *tag,
                payload: payload.map(remap),
                payload_type: payload_type.clone(),
            },
            VariantTag {
                dst,
                value,
                enum_name,
            } => VariantTag {
                dst: remap(*dst),
                value: remap(*value),
                enum_name: enum_name.clone(),
            },
            VariantProject {
                dst,
                value,
                enum_name,
                variant,
                tag,
                payload_type,
            } => VariantProject {
                dst: remap(*dst),
                value: remap(*value),
                enum_name: enum_name.clone(),
                variant: variant.clone(),
                tag: *tag,
                payload_type: payload_type.clone(),
            },
            Call(call) => {
                let mut call = call.clone();
                call.dst = call.dst.map(remap);
                call.rewrite_value_operands(|value| *value = remap(*value));
                Call(call)
            },
            LegacyCallV0 {
                dst,
                func,
                callee,
                args,
                effects,
            } => LegacyCallV0 {
                dst: dst.map(remap),
                func: remap(*func),
                callee: callee.as_ref().map(remap_callee),
                args: args.iter().map(|&a| remap(a)).collect(),
                effects: *effects,
            },
            Copy { dst, src } => Copy {
                dst: remap(*dst),
                src: remap(*src),
            },
            LocalContractWrite {
                dst,
                src,
                local_slot_id,
                write_kind,
            } => LocalContractWrite {
                dst: remap(*dst),
                src: remap(*src),
                local_slot_id: *local_slot_id,
                write_kind: *write_kind,
            },
            RecordFieldContractCheck {
                contract_id,
                schema_fingerprint,
                field_index,
                value,
            } => RecordFieldContractCheck {
                contract_id: contract_id.clone(),
                schema_fingerprint: schema_fingerprint.clone(),
                field_index: *field_index,
                value: remap(*value),
            },
            RecordValuePublish {
                dst,
                contract_id,
                boundary,
                diagnostic_record_name,
                schema_fingerprint,
                base,
                fields,
            } => RecordValuePublish {
                dst: remap(*dst),
                contract_id: contract_id.clone(),
                boundary: *boundary,
                diagnostic_record_name: diagnostic_record_name.clone(),
                schema_fingerprint: schema_fingerprint.clone(),
                base: base.map(remap),
                fields: fields.iter().copied().map(remap).collect(),
            },
            NewBox { dst, target, args } => NewBox {
                dst: remap(*dst),
                target: target.clone(),
                args: args.iter().map(|&a| remap(a)).collect(),
            },
            NewClosure {
                dst,
                params,
                body_id,
                body,
                captures,
                me,
            } => NewClosure {
                dst: remap(*dst),
                params: params.clone(),
                body_id: *body_id,
                body: body.clone(),
                captures: captures
                    .iter()
                    .map(|(n, v)| (n.clone(), remap(*v)))
                    .collect(),
                me: me.map(remap),
            },
            Debug { value, message } => Debug {
                value: remap(*value),
                message: message.clone(),
            },
            // Phase 287: Lifecycle management remaps all values
            KeepAlive { values } => KeepAlive {
                values: values.iter().map(|&v| remap(v)).collect(),
            },
            CopyOwned { dst, src } => CopyOwned {
                dst: remap(*dst),
                src: remap(*src),
            },
            DestroyOwned { value } => DestroyOwned {
                value: remap(*value),
            },
            StringResidenceInstall { value, replaces, returning } => StringResidenceInstall { value: remap(*value), replaces: replaces.map(remap), returning: *returning },
            ArrayResidenceRelease { value } => ArrayResidenceRelease {
                value: remap(*value),
            },
            ReleaseStrong { values } => ReleaseStrong {
                values: values.iter().map(|&v| remap(v)).collect(),
            },
            Throw { exception, effects } => Throw {
                exception: remap(*exception),
                effects: *effects,
            },
            Catch {
                exception_type,
                exception_value,
                handler_bb,
            } => Catch {
                exception_type: exception_type.clone(),
                exception_value: remap(*exception_value),
                handler_bb: *handler_bb,
            },
            RefNew { dst, box_val } => RefNew {
                dst: remap(*dst),
                box_val: remap(*box_val),
            },
            WeakRef { dst, op, value } => WeakRef {
                dst: remap(*dst),
                op: *op,
                value: remap(*value),
            },
            Barrier { op, ptr } => Barrier {
                op: *op,
                ptr: remap(*ptr),
            },
            FutureNew { dst, value } => FutureNew {
                dst: remap(*dst),
                value: remap(*value),
            },
            FutureSet { future, value } => FutureSet {
                future: remap(*future),
                value: remap(*value),
            },
            Await { dst, future } => Await {
                dst: remap(*dst),
                future: remap(*future),
            },
            TypeOp { dst, op, value, ty } => TypeOp {
                dst: remap(*dst),
                op: *op,
                value: remap(*value),
                ty: ty.clone(),
            },
            // Phase 189 FIX: Remap PHI dst and input values (BlockId remapping is done in control_flow.rs)
            Phi {
                dst,
                inputs,
                type_hint,
            } => Phi {
                dst: remap(*dst),
                inputs: inputs.iter().map(|(bb, val)| (*bb, remap(*val))).collect(),
                type_hint: type_hint.clone(),
            },
            // Phase 256 P1.5: Remap Select instruction (ternary conditional)
            Select {
                dst,
                cond,
                then_val,
                else_val,
            } => Select {
                dst: remap(*dst),
                cond: remap(*cond),
                then_val: remap(*then_val),
                else_val: remap(*else_val),
            },
            Branch {
                condition,
                then_bb,
                else_bb,
                then_edge_args,
                else_edge_args,
            } => Branch {
                condition: remap(*condition),
                then_bb: *then_bb,
                else_bb: *else_bb,
                then_edge_args: remap_edge_args(then_edge_args),
                else_edge_args: remap_edge_args(else_edge_args),
            },
            Jump { target, edge_args } => Jump {
                target: *target,
                edge_args: remap_edge_args(edge_args),
            },
            Return { value } => Return {
                value: value.map(remap),
            },
            Invoke {
                operation,
                fault_frame,
                normal_landing,
                fault_landing,
            } => {
                let mut operation = operation.clone();
                operation.rewrite_values(|value| *value = remap(*value));
                Invoke {
                    operation,
                    fault_frame: remap(*fault_frame),
                    normal_landing: *normal_landing,
                    fault_landing: *fault_landing,
                }
            }
            InvokeNormalResult { invoke_block, dst } => InvokeNormalResult {
                invoke_block: *invoke_block,
                dst: remap(*dst),
            },
            ReturnFault { fault_frame } => ReturnFault {
                fault_frame: remap(*fault_frame),
            },
            FaultFrameEnter { dst, mode } => FaultFrameEnter {
                dst: remap(*dst),
                mode: *mode,
            },
            CheckedCallOut {
                site_id,
                receiver,
                arguments,
                normal_landing,
                fault_landing,
                effects,
            } => CheckedCallOut {
                site_id: *site_id,
                receiver: remap(*receiver),
                arguments: arguments.iter().map(|&value| remap(value)).collect(),
                normal_landing: *normal_landing,
                fault_landing: *fault_landing,
                effects: *effects,
            },
            CheckedCallOutNormalResult { site_id, dst } => CheckedCallOutNormalResult {
                site_id: *site_id,
                dst: remap(*dst),
            },
            CheckedCallOutEnd { .. } | CheckedCallOutFault { .. } => inst.clone(),
            PinnedTextResidenceFinish { .. }
            | PinnedTextResidenceEnter { .. }
            | PinnedTextResidenceTrap { .. } => inst.clone(),
            // Pass through unchanged
            Safepoint => inst.clone(),
        }
    }

    /// Value ID をリマップ
    pub fn remap_value(&self, v: ValueId) -> ValueId {
        self.value_map.get(&v).copied().unwrap_or(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_remapper_new() {
        let remapper = JoinIrIdRemapper::new();
        assert_eq!(remapper.get_value(ValueId(0)), None);
    }

    #[test]
    fn test_remapper_set_and_get_value() {
        let mut remapper = JoinIrIdRemapper::new();
        remapper.set_value(ValueId(0), ValueId(10));
        assert_eq!(remapper.get_value(ValueId(0)), Some(ValueId(10)));
    }

    #[test]
    fn test_remapper_set_and_get_block() {
        let mut remapper = JoinIrIdRemapper::new();
        remapper.set_block("main".to_string(), BasicBlockId(0), BasicBlockId(100));
        assert_eq!(
            remapper.get_block("main", BasicBlockId(0)),
            Some(BasicBlockId(100))
        );
    }

    #[test]
    fn test_remap_value() {
        let mut remapper = JoinIrIdRemapper::new();
        remapper.set_value(ValueId(5), ValueId(50));
        assert_eq!(remapper.remap_value(ValueId(5)), ValueId(50));
        assert_eq!(remapper.remap_value(ValueId(99)), ValueId(99)); // Unmapped returns original
    }

    #[test]
    fn test_collect_values_simple() {
        let remapper = JoinIrIdRemapper::new();
        let inst = MirInstruction::BinOp {
            dst: ValueId(1),
            op: crate::mir::types::BinaryOp::Add,
            lhs: ValueId(2),
            rhs: ValueId(3),
        };
        let values = remapper.collect_values_in_instruction(&inst);
        assert_eq!(values, vec![ValueId(1), ValueId(2), ValueId(3)]);
    }

    #[test]
    fn exact_field_read_remaps_values_without_changing_definition() {
        let mut remapper = JoinIrIdRemapper::new();
        remapper.set_value(ValueId(1), ValueId(11));
        remapper.set_value(ValueId(2), ValueId(22));
        let object = hakorune_mir_defs::CanonicalObjectIdV1::from_declaration_index(3).unwrap();
        let field =
            hakorune_mir_defs::CanonicalFieldRefV1::from_declaration_ordinal(object, 4).unwrap();
        let instruction = MirInstruction::ObjectFieldGet {
            dst: ValueId(1),
            base: ValueId(2),
            field,
        };
        assert_eq!(
            remapper.collect_values_in_instruction(&instruction),
            vec![ValueId(1), ValueId(2)]
        );
        assert_eq!(
            remapper.remap_instruction(&instruction),
            MirInstruction::ObjectFieldGet {
                dst: ValueId(11),
                base: ValueId(22),
                field,
            }
        );
    }
}

fn remap_array_read(
    operation: ArrayReadOperationV1,
    mut remap: impl FnMut(ValueId) -> ValueId,
) -> ArrayReadOperationV1 {
    match operation {
        ArrayReadOperationV1::Element { index } => ArrayReadOperationV1::Element {
            index: remap(index),
        },
        ArrayReadOperationV1::Count => ArrayReadOperationV1::Count,
    }
}
