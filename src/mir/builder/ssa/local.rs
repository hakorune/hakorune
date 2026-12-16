use crate::mir::builder::MirBuilder;
use crate::mir::ValueId;

pub(in crate::mir::builder) mod checked_compare;
pub(in crate::mir::builder) mod checked_mul;
pub(in crate::mir::builder) mod correspondence;
pub(in crate::mir) use correspondence::{LocalSsaPhysicalIndexV1, LocalSsaPhysicalRelationV1};
mod copy_type;
mod error;
mod finalize;
pub(in crate::mir::builder) use finalize::finalize_compare_with_carriers;
mod materialize;
mod post_success;
use error::{LocalSsaFailurePolicyV1, LocalSsaMaterializationErrorV1};
pub use finalize::{finalize_args, finalize_branch_cond};

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum LocalKind {
    Recv,
    Arg,
    CompareOperand,
    Cond,
    FieldBase,
    Other(u8),
}

impl LocalKind {
    #[inline]
    fn can_forward_same_block_call_result_to_compare_operand(self) -> bool {
        matches!(self, LocalKind::CompareOperand)
    }

    #[inline]
    fn can_forward_same_block_field_get_to_consumer(self) -> bool {
        matches!(self, LocalKind::Arg | LocalKind::CompareOperand)
    }

    #[inline]
    fn can_forward_same_block_copy_to_receiver(self) -> bool {
        matches!(self, LocalKind::Recv)
    }

    #[inline]
    fn can_forward_same_block_copy_root_to_receiver(self) -> bool {
        matches!(self, LocalKind::Recv)
    }

    #[inline]
    fn can_forward_field_get_alias_to_consumer(self) -> bool {
        matches!(
            self,
            LocalKind::Arg | LocalKind::CompareOperand | LocalKind::FieldBase
        )
    }
}

impl LocalKind {
    #[inline]
    fn tag(self) -> u8 {
        match self {
            LocalKind::Recv => 0,
            LocalKind::Arg => 1,
            LocalKind::CompareOperand => 2,
            LocalKind::Cond => 4,
            LocalKind::FieldBase => 0, // share recv slot for bases
            LocalKind::Other(k) => k,
        }
    }
}

#[path = "analysis.rs"]
mod analysis;
use analysis::format_value_ids;
pub(crate) use analysis::strict_planner_required;

/// Ensure a value has an in-block definition and cache it per (bb, orig, kind).
/// Always emits a Copy in the current block when not cached.
pub fn ensure(builder: &mut MirBuilder, v: ValueId, kind: LocalKind) -> ValueId {
    ensure_inner(builder, v, kind, false).unwrap_or(v)
}

pub fn try_ensure(
    builder: &mut MirBuilder,
    v: ValueId,
    kind: LocalKind,
) -> Result<ValueId, String> {
    let forbid_non_pure = crate::config::env::joinir_dev::strict_planner_required_debug_enabled()
        && kind == LocalKind::Arg;
    if reaches_reused_producer(builder, v)? {
        return ensure_inner_with_policy(builder, v, kind, forbid_non_pure, true, false);
    }
    ensure_inner(builder, v, kind, forbid_non_pure)
}

fn ensure_inner(
    builder: &mut MirBuilder,
    v: ValueId,
    kind: LocalKind,
    forbid_non_pure: bool,
) -> Result<ValueId, String> {
    ensure_inner_with_policy(builder, v, kind, forbid_non_pure, false, false)
}

fn ensure_inner_with_policy(
    builder: &mut MirBuilder,
    v: ValueId,
    kind: LocalKind,
    forbid_non_pure: bool,
    require_checked: bool,
    selected_scalar: bool,
) -> Result<ValueId, String> {
    let checked = require_checked
        || builder.function_state.checked_compare_reuse.contains(&builder.function_state.local_ssa_correspondence, v);
    let result = materialize::materialize_local_v1(
        builder,
        v,
        kind,
        forbid_non_pure,
        if selected_scalar {
            LocalSsaFailurePolicyV1::CheckedScalar
        } else if checked {
            LocalSsaFailurePolicyV1::Checked
        } else {
            LocalSsaFailurePolicyV1::LegacyFacade
        },
    );

    // A successfully materialized value is already local to this block.  Keep
    // an identity entry for the returned value so a later consumer does not
    // re-enter definition discovery for the same `(block, value, kind)`.
    // Failed materialization must not publish any cache state.
    if let (Some(bb), Ok(value)) = (builder.function_state.current_block, result.as_ref()) {
        builder
            .function_state
            .local_ssa_map
            .insert((bb, *value, kind.tag()), *value);
    }

    match result {
        Ok(value) => Ok(value),
        Err(LocalSsaMaterializationErrorV1::Contract(error)) => Err(error),
        Err(LocalSsaMaterializationErrorV1::BlockCreation(error))
        | Err(LocalSsaMaterializationErrorV1::InstructionEmission(error))
            if checked =>
        {
            Err(error)
        }
        Err(LocalSsaMaterializationErrorV1::BlockCreation(_))
        | Err(LocalSsaMaterializationErrorV1::InstructionEmission(_)) => unreachable!(
            "legacy LocalSSA materialization must resolve recoverable failures before returning"
        ),
    }
}

#[inline]
pub fn recv(builder: &mut MirBuilder, v: ValueId) -> ValueId {
    ensure(builder, v, LocalKind::Recv)
}

#[inline]
pub fn arg(builder: &mut MirBuilder, v: ValueId) -> ValueId {
    ensure(builder, v, LocalKind::Arg)
}

/// Selected scalar reuse propagates failure through existing fallible consumers.
pub(in crate::mir::builder) fn try_arg(
    builder: &mut MirBuilder,
    value: ValueId,
) -> Result<ValueId, String> {
    if builder
        .function_state
        .local_ssa_correspondence
        .selects_scalar(value)
    {
        checked_scalar_arg(builder, value).map(|(value, _)| value)
    } else if reaches_reused_producer(builder, value)? {
        ensure_inner_with_policy(builder, value, LocalKind::Arg, false, true, false)
    } else {
        Ok(arg(builder, value))
    }
}

/// The selected Mul source cannot inherit the legacy facade's recovery to
/// the raw operand when LocalSSA fails to emit its required Copy.
pub(in crate::mir::builder) fn checked_mul_arg(
    builder: &mut MirBuilder,
    value: ValueId,
) -> Result<ValueId, String> {
    let function = builder
        .function_state
        .current_function
        .as_ref()
        .ok_or_else(|| "[freeze:contract][borrowed-mul/operand-function]".to_owned())?;
    let block = builder
        .function_state
        .current_block
        .ok_or_else(|| "[freeze:contract][borrowed-mul/operand-block]".to_owned())?;
    if checked_mul::reuse_same_block_operand(function, block, value)? {
        return Ok(value);
    }
    ensure_inner_with_policy(builder, value, LocalKind::Arg, false, true, false)
}

/// Selected scalar source operands propagate materialization failures.
/// This borrows source selection from the caller; it issues no operation proof.
pub(in crate::mir::builder) fn checked_scalar_arg(
    builder: &mut MirBuilder,
    value: ValueId,
) -> Result<(ValueId, std::rc::Rc<LocalSsaPhysicalRelationV1>), String> {
    let function = builder
        .function_state
        .current_function
        .as_ref()
        .ok_or_else(|| "[freeze:contract][scalar-original/function-missing]".to_owned())?;
    let block = builder
        .function_state
        .current_block
        .ok_or_else(|| "[freeze:contract][scalar-original/block-missing]".to_owned())?;
    if checked_mul::reuse_same_block_operand(function, block, value)? {
        let relation = builder
            .function_state
            .local_ssa_correspondence
            .loan(function, value, value)
            .ok_or_else(|| {
                "[freeze:contract][scalar-original/operand-correspondence]".to_owned()
            })?;
        relation.verify(function)?;
        return Ok((value, relation));
    }
    let returned = ensure_inner_with_policy(builder, value, LocalKind::Arg, false, true, true)?;
    let function = builder
        .function_state
        .current_function
        .as_ref()
        .ok_or_else(|| "[freeze:contract][scalar-original/function-missing]".to_owned())?;
    let relation = builder
        .function_state
        .local_ssa_correspondence
        .loan(function, value, returned)
        .ok_or_else(|| "[freeze:contract][scalar-original/operand-correspondence]".to_owned())?;
    relation.verify(function)?;
    Ok((returned, relation))
}

/// Materialize a source-proved positive divisor through the same exact
/// LocalSSA correspondence. Copy inputs retain their original child proof.
pub(in crate::mir::builder) fn checked_positive_divisor_arg(
    builder: &mut MirBuilder,
    value: ValueId,
    expected: i64,
) -> Result<(ValueId, std::rc::Rc<LocalSsaPhysicalRelationV1>), String> {
    let reject = || "[freeze:contract][scalar-original/divisor-correspondence]".to_owned();
    if expected <= 0 {
        return Err(reject());
    }
    let chain = {
        let function = builder
            .function_state
            .current_function
            .as_ref()
            .ok_or_else(reject)?;
        let block = builder.function_state.current_block.ok_or_else(reject)?;
        let end = function
            .blocks
            .get(&block)
            .ok_or_else(reject)?
            .all_instructions()
            .count();
        crate::mir::verification::utils::exact_integer_operand_chain_at(
            &crate::mir::verification::geometry::FunctionVerificationGeometry::new(function),
            value,
            block,
            end,
            expected,
        )
        .ok_or_else(reject)?
    };
    let leaf = chain
        .last()
        .and_then(|(_, row)| row.dst_value())
        .ok_or_else(reject)?;
    let (mut target, mut relation) = checked_scalar_arg(builder, leaf)?;
    for original in chain.into_iter().rev().skip(1) {
        let crate::mir::MirInstruction::Copy { dst, src } = original.1 else {
            return Err(reject());
        };
        let child = target;
        let block = builder.function_state.current_block.ok_or_else(reject)?;
        target = crate::mir::builder::emission::constant::emit_integer(builder, expected)?;
        let function = builder
            .function_state
            .current_function
            .as_ref()
            .ok_or_else(reject)?;
        builder
            .function_state
            .local_ssa_correspondence
            .record_append(
                function,
                dst,
                Some(original),
                target,
                block,
                Some(vec![(src, child)]),
            );
        relation = builder
            .function_state
            .local_ssa_correspondence
            .loan(function, dst, target)
            .ok_or_else(reject)?;
    }
    relation.verify(
        builder
            .function_state
            .current_function
            .as_ref()
            .ok_or_else(reject)?,
    )?;
    Ok((target, relation))
}

/// Selected checked Bool failures always propagate; unselected conditions keep
/// their existing facade behavior.
pub(in crate::mir::builder) fn try_cond(
    builder: &mut MirBuilder,
    v: ValueId,
) -> Result<ValueId, String> {
    if builder.function_state.checked_compare_reuse.contains(&builder.function_state.local_ssa_correspondence, v) {
        ensure_inner(builder, v, LocalKind::Cond, false)
    } else {
        Ok(cond(builder, v))
    }
}

#[inline]
pub fn cond(builder: &mut MirBuilder, v: ValueId) -> ValueId {
    ensure(builder, v, LocalKind::Cond)
}

#[inline]
pub fn field_base(builder: &mut MirBuilder, v: ValueId) -> ValueId {
    ensure(builder, v, LocalKind::FieldBase)
}

#[inline]
pub fn cmp_operand(builder: &mut MirBuilder, v: ValueId) -> ValueId {
    ensure(builder, v, LocalKind::CompareOperand)
}

pub(in crate::mir::builder) fn try_cmp_operand(
    builder: &mut MirBuilder,
    v: ValueId,
) -> Result<ValueId, String> {
    if builder
        .function_state
        .checked_compare_reuse
        .contains(&builder.function_state.local_ssa_correspondence, v)
    {
        ensure_inner(builder, v, LocalKind::CompareOperand, false)
    } else if reaches_reused_producer(builder, v)? {
        ensure_inner_with_policy(builder, v, LocalKind::CompareOperand, false, true, false)
    } else {
        Ok(cmp_operand(builder, v))
    }
}

/// A reused producer, entered directly or through plain Copies, is read with
/// `require_checked`: its materialization failure returns to the caller and
/// no success is cached, instead of the legacy facade's raw value.
fn reaches_reused_producer(builder: &MirBuilder, value: ValueId) -> Result<bool, String> {
    match builder.function_state.current_function.as_ref() {
        Some(function) => builder
            .function_state
            .local_ssa_correspondence
            .reaches_reused_producer_v1(function, value),
        None => Ok(false),
    }
}

impl MirBuilder {
    /// Borrow the current function's physical evidence; it confers no source authority.
    pub(in crate::mir) fn local_ssa_physical_correspondence_v1(&self) -> &LocalSsaPhysicalIndexV1 {
        &self.function_state.local_ssa_correspondence
    }
}
