//! Display implementation for MIR Instructions
//!
//! Provides human-readable string representation of MIR instructions for debugging and analysis.

use crate::mir::instruction::{InvokeOperation, MapInvokeOperation, MapPlacementV1, MirInstruction, StringInvokeOperation};
use crate::mir::printer_helpers::format_call_target;
use crate::mir::ValueId;
use std::fmt;

impl fmt::Display for MirInstruction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MirInstruction::Invoke {
                operation,
                fault_frame,
                normal_landing,
                fault_landing,
            } => {
                match operation {
                    InvokeOperation::String(StringInvokeOperation::Substring {
                        value, start, end: Some(end),
                    }) => write!(f, "invoke String(Substring {{ value: {value:?}, start: {start:?}, end: {end:?} }})")?,
                    InvokeOperation::Map(MapInvokeOperation::New { placement: MapPlacementV1::Local }) => {
                        write!(f, "invoke Map(New)")?;
                    }
                    InvokeOperation::IntrinsicArrayNew { placement: MapPlacementV1::Local } => {
                        write!(f, "invoke IntrinsicArrayNew")?;
                    }
                    _ => write!(f, "invoke {operation:?}")?,
                }
                write!(f, " frame={fault_frame} normal={normal_landing:?} fault={fault_landing:?}")
            }
            MirInstruction::InvokeNormalResult { invoke_block, dst } => {
                write!(f, "{} = invoke.normal {:?}", dst, invoke_block)
            }
            MirInstruction::FaultFrameEnter { dst, mode } => {
                write!(f, "{} = fault.frame.enter {:?}", dst, mode)
            }
            MirInstruction::ReturnFault { fault_frame } => {
                write!(f, "return.fault {}", fault_frame)
            }
            MirInstruction::Const { dst, value } => {
                write!(f, "{} = const {}", dst, value)
            }
            MirInstruction::BinOp { dst, op, lhs, rhs } => {
                write!(f, "{} = {} {:?} {}", dst, lhs, op, rhs)
            }
            MirInstruction::UnaryOp { dst, op, operand } => {
                write!(f, "{} = {:?} {}", dst, op, operand)
            }
            MirInstruction::Compare { dst, op, lhs, rhs } => {
                write!(f, "{} = {} {:?} {}", dst, lhs, op, rhs)
            }
            MirInstruction::NullCompare { dst, op, lhs, rhs } => {
                write!(f, "{} = null_compare {:?} {}, {}", dst, op, lhs, rhs)
            }
            MirInstruction::Load { dst, ptr } => {
                write!(f, "{} = load {}", dst, ptr)
            }
            MirInstruction::Store { value, ptr } => {
                write!(f, "store {} -> {}", value, ptr)
            }
            MirInstruction::ObjectFieldGet { dst, base, field } => {
                write!(f, "{} = object.field.get {} {:?}", dst, base, field)
            }
            MirInstruction::FieldGet {
                dst, base, field, ..
            } => {
                write!(f, "{} = field.get {} .{}", dst, base, field)
            }
            MirInstruction::FieldSet {
                base, field, value, ..
            } => {
                write!(f, "field.set {} .{} = {}", base, field, value)
            }
            MirInstruction::VariantMake {
                dst,
                enum_name,
                variant,
                tag,
                payload,
                ..
            } => {
                if let Some(payload) = payload {
                    write!(
                        f,
                        "{} = variant.make {}::{} tag={} payload={}",
                        dst, enum_name, variant, tag, payload
                    )
                } else {
                    write!(
                        f,
                        "{} = variant.make {}::{} tag={}",
                        dst, enum_name, variant, tag
                    )
                }
            }
            MirInstruction::VariantTag {
                dst,
                value,
                enum_name,
            } => write!(f, "{} = variant.tag {} as {}", dst, value, enum_name),
            MirInstruction::VariantProject {
                dst,
                value,
                enum_name,
                variant,
                tag,
                ..
            } => write!(
                f,
                "{} = variant.project {} as {}::{} tag={}",
                dst, value, enum_name, variant, tag
            ),
            MirInstruction::Call(call) => {
                let call_display =
                    format_call_target(Some(&call.callee), ValueId::INVALID, &call.args);
                if let Some(dst) = call.dst {
                    write!(f, "{} = {}; effects: {}", dst, call_display, call.effects)
                } else {
                    write!(f, "{}; effects: {}", call_display, call.effects)
                }
            }

            MirInstruction::Return { value } => {
                if let Some(value) = value {
                    write!(f, "ret {}", value)
                } else {
                    write!(f, "ret void")
                }
            }
            MirInstruction::CheckedCallOutEnd {
                site_id,
                lease_slot,
            } => write!(
                f,
                "checked_callout.end site={} lease={}",
                site_id.as_u32(),
                lease_slot.as_u32()
            ),
            MirInstruction::CheckedCallOutFault { site_id } => {
                write!(f, "checked_callout.fault site={}", site_id.as_u32())
            }
            // Phase 287: Lifecycle management
            MirInstruction::KeepAlive { values } => {
                write!(f, "keepalive")?;
                for v in values {
                    write!(f, " {}", v)?;
                }
                Ok(())
            }
            MirInstruction::CopyOwned { dst, src } => {
                write!(f, "{} = copy_owned {}", dst, src)
            }
            MirInstruction::StringLength { dst, value } => write!(f, "{} = string_length {:?}", dst, value),
            MirInstruction::StringIndexOf { dst, value, needle } => write!(f, "{} = string_index_of {:?}, {:?}", dst, value, needle),
            MirInstruction::StringSearch { dst, value, needle, search } => {
                write!(f, "{} = {} {:?}, {:?}", dst, search.wire_op(), value, needle)?;
                if let Some(from) = search.from() { write!(f, ", {}", from)?; }
                Ok(())
            }
            MirInstruction::StringCompare { dst, op, left, right } => write!(f, "{} = string_compare {:?} {:?}, {:?}", dst, op, left, right),
            MirInstruction::StringResidenceInstall { value, replaces, returning } => {
                write!(f, "string_residence_install {}", value)?;
                if *returning { write!(f, " returning")?; }
                if let Some(previous) = replaces { write!(f, " replaces {}", previous)?; }
                Ok(())
            }
            MirInstruction::ArrayResidenceRelease { value } => {
                write!(f, "array_residence_release {}", value)
            }
            MirInstruction::DestroyOwned { value } => {
                write!(f, "destroy_owned {}", value)
            }
            MirInstruction::ReleaseStrong { values } => {
                write!(f, "release_strong")?;
                for v in values {
                    write!(f, " {}", v)?;
                }
                Ok(())
            }
            MirInstruction::MemOp {
                region,
                kind,
                dst,
                operands,
                access,
                effects,
            } => {
                if let Some(dst) = dst {
                    write!(f, "{} = memop {} r{}", dst, kind.display_name(), region.0)?;
                } else {
                    write!(f, "memop {} r{}", kind.display_name(), region.0)?;
                }
                write!(f, "(")?;
                for (idx, operand) in operands.iter().enumerate() {
                    if idx > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", operand)?;
                }
                if let Some(access) = access {
                    if let Some(table_id) = &access.table_id {
                        write!(f, " table={}", table_id)?;
                    }
                    if let Some(layout_id) = &access.layout_id {
                        write!(f, " layout={}", layout_id)?;
                    }
                    if let Some(field_id) = &access.field_id {
                        write!(f, " field={}", field_id)?;
                    }
                }
                write!(f, "); effects: {}", effects)
            }
            _ => write!(f, "{:?}", self), // Fallback for other instructions
        }
    }
}
