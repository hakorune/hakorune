//! Method implementations for MIR Instructions
//!
//! Contains utility methods for MIR instruction analysis including:
//! - Effect tracking (effects())
//! - Destination value extraction (dst_value())
//! - Used values collection (used_values())

use super::super::{Effect, EffectMask, ValueId};
use crate::mir::definitions::{Callee, MirCall};
use crate::mir::instruction::MirInstruction;
use crate::mir::types::{BarrierOp, WeakRefOp};

impl MirInstruction {
    /// Borrow occurrences for frame-free Text read verification. Never source permission.
    pub(crate) fn text_read_operands_v1(
        &self,
    ) -> Option<(
        ValueId,
        crate::mir::MirType,
        Vec<&super::StringInvokeOperand>,
    )> {
        let (dst, kind) = self.scalar_read_result_v1()?;
        let operands = match self {
            Self::StringLength { value, .. } => vec![value],
            Self::StringIndexOf { value, needle, .. } => vec![value, needle],
            Self::StringCompare { left, right, .. } => vec![left, right],
            _ => return None,
        };
        Some((dst, kind, operands))
    }

    /// Intrinsic scalar results of read instructions, without Text-operand assumptions.
    pub(crate) fn scalar_read_result_v1(&self) -> Option<(ValueId, crate::mir::MirType)> {
        match self {
            Self::StringLength { dst, .. } | Self::StringIndexOf { dst, .. } => {
                Some((*dst, crate::mir::MirType::Integer))
            }
            Self::StringCompare { dst, .. } | Self::NullCompare { dst, .. } => {
                Some((*dst, crate::mir::MirType::Bool))
            }
            _ => None,
        }
    }

    /// Materialize an already-resolved canonical Call without classifying its target.
    pub(crate) fn call(
        dst: Option<ValueId>,
        callee: Callee,
        args: Vec<ValueId>,
        effects: EffectMask,
    ) -> Self {
        let mut call = MirCall::new(dst, callee, args);
        call.effects = effects;
        Self::Call(call)
    }

    /// Get the external callee name for unified extern call instructions.
    pub fn extern_name(&self) -> Option<&str> {
        match self {
            MirInstruction::Call(MirCall {
                callee: Callee::Extern(name),
                ..
            }) => Some(name.as_str()),
            MirInstruction::LegacyCallV0 {
                callee: Some(Callee::Extern(name)),
                ..
            } => Some(name.as_str()),
            _ => None,
        }
    }

    /// Get the effect mask for this instruction
    pub fn effects(&self) -> EffectMask {
        if matches!(self, MirInstruction::Compare { op, .. } if op.reads_dynamic()) {
            return EffectMask::READ;
        }
        match self {
            // Pure operations
            MirInstruction::Invoke { operation, .. } => operation.effects(),
            MirInstruction::ReturnFault { .. } | MirInstruction::FaultFrameEnter { .. } => {
                EffectMask::CONTROL
            }
            MirInstruction::InvokeNormalResult { .. } => EffectMask::PURE,
            MirInstruction::Const { .. }
            | MirInstruction::BinOp { .. }
            | MirInstruction::UnaryOp { .. }
            | MirInstruction::Compare { .. }
            | MirInstruction::VariantMake { .. }
            | MirInstruction::VariantTag { .. }
            | MirInstruction::VariantProject { .. }
            | MirInstruction::TypeOp { .. }
            | MirInstruction::Copy { .. }
            | MirInstruction::Phi { .. }
            | MirInstruction::Select { .. }
            | MirInstruction::KeepAlive { .. } => EffectMask::PURE,

            // Runtime contract validation may reject execution.
            MirInstruction::LocalContractWrite { .. }
            | MirInstruction::RecordFieldContractCheck { .. }
            | MirInstruction::RecordValuePublish { .. } => EffectMask::CONTROL,

            MirInstruction::MapLiteralEntryWrite { .. } => {
                EffectMask::MUT.add(crate::mir::Effect::Io)
            }

            // Memory operations
            MirInstruction::Load { .. }
            | MirInstruction::StaticDataLoad { .. }
            | MirInstruction::FieldGet { .. }
            | MirInstruction::ObjectFieldGet { .. }
            | MirInstruction::ArrayRead { .. }
            | MirInstruction::StringLength { .. }
            | MirInstruction::StringIndexOf { .. }
            | MirInstruction::StringCompare { .. }
            | MirInstruction::NullCompare { .. } => EffectMask::READ,
            MirInstruction::Store { .. }
            | MirInstruction::FieldSet { .. }
            | MirInstruction::WeakFieldWrite { .. }
            | MirInstruction::ArrayElementWrite { .. }
            | MirInstruction::ArrayStateContractClaim { .. } => EffectMask::WRITE,

            // Phase 287: Reference lifecycle
            MirInstruction::CopyOwned { .. }
            | MirInstruction::DestroyOwned { .. }
            | MirInstruction::ArrayResidenceRelease { .. }
            | MirInstruction::StringResidenceInstall { .. }
            | MirInstruction::ReleaseStrong { .. } => EffectMask::WRITE,

            // Function calls use provided effect mask
            MirInstruction::Call(call) => call.effects,
            MirInstruction::LegacyCallV0 { effects, .. } => *effects,
            MirInstruction::MemOp { effects, .. } => *effects,
            MirInstruction::PinnedTextOp { .. } => EffectMask::READ,
            MirInstruction::PinnedTextResidenceEnter { .. } => {
                EffectMask::WRITE.add(Effect::Barrier).add(Effect::Control)
            }
            MirInstruction::PinnedTextResidenceTrap { .. } => {
                EffectMask::CONTROL.add(Effect::Panic)
            }
            MirInstruction::PinnedTextResidenceFinish { .. } => {
                EffectMask::WRITE.add(Effect::Barrier).add(Effect::Panic)
            }

            // Control flow (pure but affects execution)
            MirInstruction::Branch { .. }
            | MirInstruction::Jump { .. }
            | MirInstruction::Return { .. }
            | MirInstruction::CheckedCallOutNormalResult { .. } => EffectMask::PURE,

            MirInstruction::CheckedCallOutFault { .. } => EffectMask::CONTROL,

            MirInstruction::CheckedCallOutEnd { .. } => EffectMask::WRITE,

            // The effect is a verified cache projected from the function-local
            // CheckedCallOut site plan.  No selector/provider lookup occurs here.
            MirInstruction::CheckedCallOut { effects, .. } => *effects,

            // Box creation may allocate
            MirInstruction::NewBox { .. } => EffectMask::PURE.add(Effect::Alloc),

            // Debug has debug effect
            MirInstruction::Debug { .. } => EffectMask::PURE.add(Effect::Debug),

            // Phase 5: Control flow & exception handling
            MirInstruction::Throw { effects, .. } => *effects,
            MirInstruction::Catch { .. } => EffectMask::CONTROL, // Handler setup affects control handling
            MirInstruction::Safepoint => EffectMask::PURE,       // No-op for now

            // Phase 6: Box reference operations
            MirInstruction::RefNew { .. } => EffectMask::PURE, // Creating reference is pure
            // PoC unified ops mirror legacy effects
            MirInstruction::WeakRef { op, .. } => match op {
                WeakRefOp::New => EffectMask::PURE,
                WeakRefOp::Load => EffectMask::READ,
            },
            MirInstruction::Barrier { op, .. } => match op {
                BarrierOp::Read => EffectMask::READ.add(Effect::Barrier),
                BarrierOp::Write => EffectMask::WRITE.add(Effect::Barrier),
            },

            // Phase 7: Async/Future Operations
            MirInstruction::FutureNew { .. } => EffectMask::PURE.add(Effect::Alloc), // Creating future may allocate
            MirInstruction::FutureSet { .. } => EffectMask::WRITE, // Setting future has write effects
            MirInstruction::Await { .. } => EffectMask::READ.add(Effect::Async), // Await blocks and reads

            // Function value construction: treat as pure with allocation
            MirInstruction::NewClosure { .. } => EffectMask::PURE.add(Effect::Alloc),
        }
    }

    /// Get the destination ValueId if this instruction produces a value
    pub fn dst_value(&self) -> Option<ValueId> {
        match self {
            MirInstruction::Invoke { .. } | MirInstruction::ReturnFault { .. } => None,
            MirInstruction::InvokeNormalResult { dst, .. }
            | MirInstruction::FaultFrameEnter { dst, .. } => Some(*dst),
            MirInstruction::Const { dst, .. }
            | MirInstruction::BinOp { dst, .. }
            | MirInstruction::UnaryOp { dst, .. }
            | MirInstruction::Compare { dst, .. }
            | MirInstruction::NullCompare { dst, .. }
            | MirInstruction::Load { dst, .. }
            | MirInstruction::StaticDataLoad { dst, .. }
            | MirInstruction::FieldGet { dst, .. }
            | MirInstruction::ObjectFieldGet { dst, .. }
            | MirInstruction::VariantMake { dst, .. }
            | MirInstruction::VariantTag { dst, .. }
            | MirInstruction::VariantProject { dst, .. }
            | MirInstruction::Phi { dst, .. }
            | MirInstruction::NewBox { dst, .. }
            | MirInstruction::TypeOp { dst, .. }
            | MirInstruction::Copy { dst, .. }
            | MirInstruction::CopyOwned { dst, .. }
            | MirInstruction::LocalContractWrite { dst, .. }
            | MirInstruction::RecordValuePublish { dst, .. }
            | MirInstruction::RefNew { dst, .. }
            | MirInstruction::WeakRef { dst, .. }
            | MirInstruction::FutureNew { dst, .. }
            | MirInstruction::Await { dst, .. }
            | MirInstruction::Select { dst, .. }
            | MirInstruction::StringLength { dst, .. }
            | MirInstruction::StringIndexOf { dst, .. }
            | MirInstruction::StringCompare { dst, .. } => Some(*dst),
            MirInstruction::NewClosure { dst, .. } => Some(*dst),

            MirInstruction::Call(call) => call.dst,
            MirInstruction::LegacyCallV0 { dst, .. } => *dst,
            MirInstruction::ArrayElementWrite { dst, .. }
            | MirInstruction::ArrayRead { dst, .. } => *dst,
            MirInstruction::MemOp { dst, .. } => *dst,
            MirInstruction::PinnedTextOp { dst, .. } => Some(*dst),

            MirInstruction::MapLiteralEntryWrite { .. }
            | MirInstruction::Store { .. }
            | MirInstruction::FieldSet { .. }
            | MirInstruction::WeakFieldWrite { .. }
            | MirInstruction::Branch { .. }
            | MirInstruction::Jump { .. }
            | MirInstruction::Return { .. }
            | MirInstruction::CheckedCallOut { .. }
            | MirInstruction::CheckedCallOutEnd { .. }
            | MirInstruction::CheckedCallOutFault { .. }
            | MirInstruction::PinnedTextResidenceEnter { .. }
            | MirInstruction::PinnedTextResidenceTrap { .. }
            | MirInstruction::PinnedTextResidenceFinish { .. }
            | MirInstruction::Debug { .. }
            | MirInstruction::KeepAlive { .. }
            | MirInstruction::DestroyOwned { .. }
            | MirInstruction::ArrayResidenceRelease { .. }
            | MirInstruction::StringResidenceInstall { .. }
            | MirInstruction::ReleaseStrong { .. }
            | MirInstruction::Throw { .. }
            | MirInstruction::Barrier { .. }
            | MirInstruction::FutureSet { .. }
            | MirInstruction::RecordFieldContractCheck { .. }
            | MirInstruction::ArrayStateContractClaim { .. }
            | MirInstruction::Safepoint => None,

            MirInstruction::CheckedCallOutNormalResult { dst, .. } => Some(*dst),

            MirInstruction::Catch {
                exception_value, ..
            } => Some(*exception_value),
        }
    }

    /// Get all ValueIds used by this instruction
    pub fn used_values(&self) -> Vec<ValueId> {
        match self {
            MirInstruction::Const { .. }
            | MirInstruction::CheckedCallOutNormalResult { .. }
            | MirInstruction::CheckedCallOutEnd { .. }
            | MirInstruction::CheckedCallOutFault { .. }
            | MirInstruction::PinnedTextResidenceEnter { .. }
            | MirInstruction::PinnedTextResidenceTrap { .. }
            | MirInstruction::PinnedTextResidenceFinish { .. } => Vec::new(),

            MirInstruction::Invoke {
                operation,
                fault_frame,
                ..
            } => {
                let mut values = operation.used_values();
                values.push(*fault_frame);
                values
            }
            MirInstruction::InvokeNormalResult { .. } | MirInstruction::FaultFrameEnter { .. } => {
                Vec::new()
            }
            MirInstruction::ReturnFault { fault_frame } => vec![*fault_frame],

            MirInstruction::CheckedCallOut {
                receiver,
                arguments,
                ..
            } => {
                let mut values = vec![*receiver];
                values.extend(arguments.iter().copied());
                values
            }

            MirInstruction::MapLiteralEntryWrite {
                receiver,
                key,
                value,
            } => vec![*receiver, *key, *value],

            MirInstruction::ArrayStateContractClaim { array, .. } => vec![*array],

            MirInstruction::ArrayElementWrite {
                receiver,
                index,
                value,
                ..
            } => {
                let mut values = vec![*receiver];
                values.extend(index.iter().copied());
                values.push(*value);
                values
            }

            MirInstruction::ArrayRead {
                receiver,
                operation,
                ..
            } => {
                let mut values = vec![*receiver];
                values.extend(operation.used_values());
                values
            }

            MirInstruction::UnaryOp { operand, .. }
            | MirInstruction::Load { ptr: operand, .. }
            | MirInstruction::StaticDataLoad { index: operand, .. }
            | MirInstruction::TypeOp { value: operand, .. }
            | MirInstruction::Copy { src: operand, .. }
            | MirInstruction::CopyOwned { src: operand, .. }
            | MirInstruction::LocalContractWrite { src: operand, .. }
            | MirInstruction::RecordFieldContractCheck { value: operand, .. }
            | MirInstruction::Debug { value: operand, .. } => vec![*operand],

            MirInstruction::BinOp { lhs, rhs, .. }
            | MirInstruction::Compare { lhs, rhs, .. }
            | MirInstruction::NullCompare { lhs, rhs, .. }
            | MirInstruction::Store {
                value: lhs,
                ptr: rhs,
                ..
            } => vec![*lhs, *rhs],

            MirInstruction::FieldGet { base, .. } | MirInstruction::ObjectFieldGet { base, .. } => {
                vec![*base]
            }
            MirInstruction::FieldSet { base, value, .. } => vec![*base, *value],
            MirInstruction::WeakFieldWrite { base, value, .. } => vec![*base, *value],
            MirInstruction::VariantMake { payload, .. } => payload.iter().copied().collect(),
            MirInstruction::VariantTag { value, .. }
            | MirInstruction::VariantProject { value, .. } => {
                vec![*value]
            }

            // Phase 287: Lifecycle management uses all values
            MirInstruction::KeepAlive { values } => values.clone(),
            MirInstruction::DestroyOwned { value }
            | MirInstruction::ArrayResidenceRelease { value } => vec![*value],
            MirInstruction::StringLength { value, .. } => value.value().into_iter().collect(),
            MirInstruction::StringIndexOf { value, needle, .. } => {
                value.value().into_iter().chain(needle.value()).collect()
            }
            MirInstruction::StringCompare { left, right, .. } => {
                left.value().into_iter().chain(right.value()).collect()
            }
            MirInstruction::StringResidenceInstall {
                value, replaces, ..
            } => std::iter::once(*value).chain(*replaces).collect(),
            MirInstruction::ReleaseStrong { values } => values.clone(),

            // Phase 256 P1.5: Select instruction uses cond, then_val, else_val
            MirInstruction::Select {
                cond,
                then_val,
                else_val,
                ..
            } => vec![*cond, *then_val, *else_val],

            MirInstruction::Branch {
                condition,
                then_edge_args,
                else_edge_args,
                ..
            } => {
                let mut used = vec![*condition];
                if let Some(args) = then_edge_args {
                    used.extend(args.values.iter().copied());
                }
                if let Some(args) = else_edge_args {
                    used.extend(args.values.iter().copied());
                }
                used
            }
            MirInstruction::Jump { edge_args, .. } => edge_args
                .as_ref()
                .map(|args| args.values.clone())
                .unwrap_or_default(),

            MirInstruction::Return { value } => value.map(|v| vec![v]).unwrap_or_default(),

            MirInstruction::Call(call) => {
                let mut used = Vec::new();
                call.for_each_value_operand(|value| used.push(value));
                used
            }
            MirInstruction::LegacyCallV0 {
                callee, func, args, ..
            } => {
                let mut used = Vec::new();
                if let Some(callee) = callee {
                    callee.for_each_value_operand(|value| used.push(value));
                } else {
                    // Legacy path: func ValueId is the callable.
                    used.push(*func);
                }
                used.extend(args.iter().copied());
                used
            }
            MirInstruction::NewClosure { captures, me, .. } => {
                let mut used: Vec<ValueId> = Vec::new();
                used.extend(captures.iter().map(|(_, v)| *v));
                if let Some(m) = me {
                    used.push(*m);
                }
                used
            }

            MirInstruction::NewBox { args, .. } => args.clone(),

            MirInstruction::RecordValuePublish { base, fields, .. } => {
                let mut values = base.iter().copied().collect::<Vec<_>>();
                values.extend(fields.iter().copied());
                values
            }

            MirInstruction::Phi { inputs, .. } => inputs.iter().map(|(_, value)| *value).collect(),

            // Phase 5: Control flow & exception handling
            MirInstruction::Throw { exception, .. } => vec![*exception],
            MirInstruction::Catch { .. } => Vec::new(), // Handler setup doesn't use values
            MirInstruction::Safepoint => Vec::new(),

            // Phase 6: Box reference operations
            MirInstruction::RefNew { box_val, .. } => vec![*box_val],
            MirInstruction::WeakRef { value, .. } => vec![*value],
            MirInstruction::Barrier { ptr, .. } => vec![*ptr],

            // Phase 7: Async/Future Operations
            MirInstruction::FutureNew { value, .. } => vec![*value],
            MirInstruction::FutureSet { future, value } => vec![*future, *value],
            MirInstruction::Await { future, .. } => vec![*future],
            MirInstruction::MemOp { operands, .. } => operands.clone(),
            MirInstruction::PinnedTextOp { kind, .. } => kind.used_values(),
        }
    }

    /// Rewrite value operands, preserving definitions and CFG targets.
    pub(crate) fn rewrite_value_uses(&mut self, mut rewrite: impl FnMut(&mut ValueId)) {
        match self {
            MirInstruction::Invoke {
                operation,
                fault_frame,
                ..
            } => {
                operation.rewrite_values(&mut rewrite);
                rewrite(fault_frame);
            }
            MirInstruction::ReturnFault { fault_frame } => rewrite(fault_frame),
            MirInstruction::InvokeNormalResult { .. } | MirInstruction::FaultFrameEnter { .. } => {}
            MirInstruction::Const { .. }
            | MirInstruction::Catch { .. }
            | MirInstruction::Safepoint
            | MirInstruction::CheckedCallOutEnd { .. }
            | MirInstruction::CheckedCallOutFault { .. }
            | MirInstruction::PinnedTextResidenceFinish { .. }
            | MirInstruction::PinnedTextResidenceEnter { .. }
            | MirInstruction::PinnedTextResidenceTrap { .. } => {}
            MirInstruction::MemOp { operands, .. } => {
                for operand in operands {
                    rewrite(operand);
                }
            }
            MirInstruction::PinnedTextOp { kind, .. } => {
                kind.rewrite_values(&mut rewrite);
            }
            MirInstruction::BinOp { lhs, rhs, .. }
            | MirInstruction::Compare { lhs, rhs, .. }
            | MirInstruction::NullCompare { lhs, rhs, .. } => {
                rewrite(lhs);
                rewrite(rhs);
            }
            MirInstruction::UnaryOp { operand, .. }
            | MirInstruction::Load { ptr: operand, .. }
            | MirInstruction::StaticDataLoad { index: operand, .. }
            | MirInstruction::FieldGet { base: operand, .. }
            | MirInstruction::ObjectFieldGet { base: operand, .. }
            | MirInstruction::VariantTag { value: operand, .. }
            | MirInstruction::VariantProject { value: operand, .. }
            | MirInstruction::TypeOp { value: operand, .. }
            | MirInstruction::Copy { src: operand, .. }
            | MirInstruction::CopyOwned { src: operand, .. }
            | MirInstruction::LocalContractWrite { src: operand, .. }
            | MirInstruction::RecordFieldContractCheck { value: operand, .. }
            | MirInstruction::Debug { value: operand, .. }
            | MirInstruction::Throw {
                exception: operand, ..
            }
            | MirInstruction::RefNew {
                box_val: operand, ..
            }
            | MirInstruction::WeakRef { value: operand, .. }
            | MirInstruction::Barrier { ptr: operand, .. }
            | MirInstruction::FutureNew { value: operand, .. }
            | MirInstruction::Await {
                future: operand, ..
            } => rewrite(operand),
            MirInstruction::Store { value, ptr } => {
                rewrite(value);
                rewrite(ptr);
            }
            MirInstruction::MapLiteralEntryWrite {
                receiver,
                key,
                value,
            } => {
                rewrite(receiver);
                rewrite(key);
                rewrite(value);
            }
            MirInstruction::ArrayElementWrite {
                receiver,
                index,
                value,
                ..
            } => {
                rewrite(receiver);
                if let Some(index) = index {
                    rewrite(index);
                }
                rewrite(value);
            }
            MirInstruction::StringLength { value, .. } => value.rewrite_value(&mut rewrite),
            MirInstruction::StringIndexOf { value, needle, .. } => {
                value.rewrite_value(&mut rewrite);
                needle.rewrite_value(&mut rewrite);
            }
            MirInstruction::StringCompare { left, right, .. } => {
                left.rewrite_value(&mut rewrite);
                right.rewrite_value(&mut rewrite);
            }
            MirInstruction::ArrayRead {
                receiver,
                operation,
                ..
            } => {
                rewrite(receiver);
                operation.rewrite_values(&mut rewrite);
            }
            MirInstruction::ArrayStateContractClaim { array, .. } => {
                rewrite(array);
            }
            MirInstruction::FieldSet { base, value, .. } => {
                rewrite(base);
                rewrite(value);
            }
            MirInstruction::WeakFieldWrite { base, value, .. } => {
                rewrite(base);
                rewrite(value);
            }
            MirInstruction::VariantMake { payload, .. } => {
                if let Some(payload) = payload {
                    rewrite(payload);
                }
            }
            MirInstruction::Call(call) => {
                call.rewrite_value_operands(&mut rewrite);
            }
            MirInstruction::LegacyCallV0 {
                func, callee, args, ..
            } => {
                if let Some(callee) = callee {
                    callee.rewrite_value_operands(&mut rewrite);
                } else {
                    rewrite(func);
                }
                for arg in args {
                    rewrite(arg);
                }
            }
            MirInstruction::NewClosure { captures, me, .. } => {
                for (_, capture) in captures {
                    rewrite(capture);
                }
                if let Some(me) = me {
                    rewrite(me);
                }
            }
            MirInstruction::Branch {
                condition,
                then_edge_args,
                else_edge_args,
                ..
            } => {
                rewrite(condition);
                for args in then_edge_args.iter_mut().chain(else_edge_args) {
                    args.values.iter_mut().for_each(&mut rewrite);
                }
            }
            MirInstruction::Jump { edge_args, .. } => {
                if let Some(args) = edge_args {
                    args.values.iter_mut().for_each(&mut rewrite);
                }
            }
            MirInstruction::Return { value } => {
                if let Some(value) = value {
                    rewrite(value);
                }
            }
            MirInstruction::CheckedCallOut {
                receiver,
                arguments,
                ..
            } => {
                rewrite(receiver);
                for argument in arguments {
                    rewrite(argument);
                }
            }
            MirInstruction::CheckedCallOutNormalResult { .. } => {}
            MirInstruction::Phi { inputs, .. } => {
                for (_, incoming_value) in inputs {
                    rewrite(incoming_value);
                }
            }
            MirInstruction::NewBox { args, .. } => {
                for arg in args {
                    rewrite(arg);
                }
            }
            MirInstruction::RecordValuePublish { base, fields, .. } => {
                if let Some(base) = base {
                    rewrite(base);
                }
                for field in fields {
                    rewrite(field);
                }
            }
            MirInstruction::KeepAlive { values } | MirInstruction::ReleaseStrong { values } => {
                for value in values {
                    rewrite(value);
                }
            }
            MirInstruction::DestroyOwned { value }
            | MirInstruction::ArrayResidenceRelease { value } => rewrite(value),
            MirInstruction::StringResidenceInstall {
                value, replaces, ..
            } => {
                rewrite(value);
                if let Some(previous) = replaces {
                    rewrite(previous);
                }
            }
            MirInstruction::FutureSet { future, value } => {
                rewrite(future);
                rewrite(value);
            }
            MirInstruction::Select {
                cond,
                then_val,
                else_val,
                ..
            } => {
                rewrite(cond);
                rewrite(then_val);
                rewrite(else_val);
            }
        }
    }
}
