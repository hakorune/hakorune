//! Connect the ordinary checked condition writer to the two loop successors.
use crate::mir::builder::condition_materialization::ConditionMaterializationCaptureV1;
use crate::mir::builder::raw_invocation_source_transport::RawInvocationSourceContextV1;
use crate::mir::builder::raw_structured_child_scope::PreparedRawChildSourceV1;
use crate::mir::builder::recursive_child_lowering::{
    RawInvocationChildPortV1, RecursiveChildLoweringPortV1,
};
use crate::mir::builder::MirBuilder;
use crate::mir::loop_recipe_contract::VerifiedSourceLoopProductV2 as Product;
use crate::mir::{BasicBlockId, MirInstruction};
use std::rc::Rc;

pub(super) fn emit_source_condition_v1(
    builder: &mut MirBuilder,
    port: &mut RawInvocationChildPortV1<'_, '_>,
    product: &Rc<Product>,
    condition: crate::ast::ASTNode,
    source: RawInvocationSourceContextV1,
    targets: (BasicBlockId, BasicBlockId),
) -> Result<(BasicBlockId, MirInstruction), String> {
    if targets.0 == targets.1 {
        return Err(freeze("condition-targets"));
    }
    let mut lowered =
        port.with_prepared_child_source_v1(PreparedRawChildSourceV1::Exact(source), |port| {
            port.lower_checked_bool_condition_v1(
                builder,
                Rc::clone(&product.source.condition),
                condition,
            )
        })?;
    let capture = ConditionMaterializationCaptureV1::begin(builder, lowered.value())?;
    let mut value = crate::mir::builder::ssa::local::try_cond(builder, lowered.value())?;
    crate::mir::builder::ssa::local::finalize_branch_cond(builder, &mut value)?;
    let from = builder
        .function_state
        .current_block
        .ok_or_else(|| freeze("condition-block"))?;
    let materialization = capture.finish(builder, from, value)?;
    let function = builder
        .function_state
        .current_function
        .as_ref()
        .ok_or_else(|| freeze("function-missing"))?;
    lowered.prepare_source_loop_branch_v2(
        function,
        Rc::clone(product),
        Rc::clone(&materialization),
        targets,
    )?;
    let empty = crate::mir::EdgeArgs {
        layout: crate::mir::edge_args::JumpArgsLayout::CarriersOnly,
        values: Vec::new(),
    };
    crate::mir::builder::emission::branch::emit_conditional(
        builder,
        from,
        value,
        targets,
        (Some(empty.clone()), Some(empty)),
    )?;
    let function = builder
        .function_state
        .current_function
        .as_ref()
        .ok_or_else(|| freeze("function-missing"))?;
    let branch = function
        .blocks
        .get(&from)
        .and_then(|body| body.terminator.clone())
        .ok_or_else(|| freeze("condition-branch-missing"))?;
    lowered.seal_source_loop_branch_v2(function, &materialization, (from, branch.clone()))?;
    Ok((from, branch))
}

fn freeze(reason: &str) -> String {
    format!("[freeze:contract][source-loop/frame-writer/{reason}]")
}
