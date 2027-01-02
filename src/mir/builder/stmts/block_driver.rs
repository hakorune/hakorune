//! Behavior-neutral orchestration for legacy block descent.
//!
//! Source navigation and statement lowering remain caller-owned. This driver
//! owns only scope lifetime, suffix-step sequencing, termination, last-value,
//! and projection of the requested body result.

use crate::mir::builder::vars::lexical_scope::try_with_lexical_scope;
use crate::mir::builder::MirBuilder;
use crate::mir::utils::is_current_block_terminated;
use crate::mir::{BasicBlockId, ValueId};

pub(in crate::mir::builder) fn draft_point(builder: &MirBuilder) -> Option<(BasicBlockId, usize)> {
    let id = builder.function_state.current_block?;
    let block = builder.function_state.current_function.as_ref()?.blocks.get(&id)?;
    Some((id, block.draft_instruction_count()))
}

pub(in crate::mir::builder) trait LegacyBlockDescentPortV1 {
    fn len(&self) -> usize;

    fn statement_boundary(&mut self, _index: usize, _point: (BasicBlockId, usize)) -> Result<(), String> { Ok(()) }

    fn finish_before_result(&mut self, _builder: &mut MirBuilder, _last: Option<ValueId>) -> Result<(), String> {
        Ok(())
    }

    /// The located source owner may finish its real body before scope close.
    /// Reference and nested callers keep the existing fallthrough behavior.
    fn finish_fallthrough(&mut self, _builder: &mut MirBuilder, _end: usize) -> Result<(), String> {
        Ok(())
    }

    fn lower_statement(
        &mut self,
        builder: &mut MirBuilder,
        index: usize,
    ) -> Result<Option<ValueId>, String>;
}

pub(in crate::mir::builder) fn legacy_block_value_v1(
    builder: &mut MirBuilder,
    last: Option<ValueId>,
) -> Result<Option<ValueId>, String> {
    match last {
        None if !builder.is_current_block_terminated() => {
            crate::mir::builder::emission::constant::emit_void(builder).map(Some)
        }
        _ => Ok(last),
    }
}

pub(in crate::mir::builder) fn drive_legacy_block_with_result_v1<Port, T>(
    builder: &mut MirBuilder,
    port: &mut Port,
    result_index: Option<usize>,
    result: impl FnOnce(&mut MirBuilder, &mut Port, Option<ValueId>) -> Result<T, String>,
) -> Result<T, String>
where
    Port: LegacyBlockDescentPortV1,
    T: std::fmt::Debug,
{
    let trace = crate::mir::builder::control_flow::joinir::trace::trace();
    let scope_id = builder
        .function_state
        .current_block
        .map(|bb| bb.as_u32())
        .unwrap_or(0);
    builder.hint_scope_enter(scope_id);
    try_with_lexical_scope(builder, |builder| -> Result<T, String> {
        let mut result_value = None;
        let total = port.len();
        if result_index.is_some_and(|index| index >= total) {
            return Err("[freeze:contract][mir/block-result/index-out-of-range]".to_owned());
        }

        trace.emit_if(
            "debug",
            "build_block",
            &format!("Processing {} statements", total),
            trace.is_enabled(),
        );

        let mut index = 0;
        loop {
            if let Some(point) = draft_point(builder) {
                port.statement_boundary(index, point)?;
            }
            if index == total {
                if total != 0 && !builder.is_current_block_terminated() {
                    port.finish_before_result(builder, result_value)?;
                }
                break;
            }
            trace.emit_if(
                "debug",
                "build_block",
                &format!(
                    "Statement {}/{}  current_block={:?}  current_function={}",
                    index + 1,
                    total,
                    builder.function_state.current_block,
                    builder
                        .function_state
                        .current_function
                        .as_ref()
                        .map(|function| function.signature.name.as_str())
                        .unwrap_or("none")
                ),
                trace.is_enabled(),
            );
            let value = port.lower_statement(builder, index)?;
            if result_index.is_none_or(|result_index| result_index == index) {
                result_value = value;
            }
            index += 1;

            if is_current_block_terminated(builder)? {
                result_value = value;
                trace.emit_if(
                    "debug",
                    "build_block",
                    &format!("Block terminated after statement {}", index),
                    trace.is_enabled(),
                );
                break;
            }
        }

        let output = result(builder, port, result_value)?;
        if index == total && !builder.is_current_block_terminated() {
            port.finish_fallthrough(builder, total)?;
        }
        if !builder.is_current_block_terminated() {
            builder.hint_scope_leave(scope_id);
        }
        trace.emit_if(
            "debug",
            "build_block",
            &format!("Completed, returning value {:?}", output),
            trace.is_enabled(),
        );
        Ok(output)
    })
    .map_err(|error| error.to_string())
}
