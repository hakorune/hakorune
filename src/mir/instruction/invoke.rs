//! Canonical fallible control reuses existing Call and allocation operands.
//! This enum is not a target resolver or an arbitrary instruction wrapper.

use std::path::PathBuf;
use std::sync::Arc;

use hakorune_runtime::box_callable::model::{PluginCallableDeclarationV1, PluginValueTypeV1};
use hakorune_runtime::box_callable::{BoxCallableKey, BoxCallableRegistry, BoxCallableRole};
use crate::mir::definitions::MirCall;
use crate::mir::{Effect, EffectMask, ValueId};

/// Checked field mutation semantics, selected by the retained source packet.
/// This mode is not a source capability or a runtime storage classifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldSetModeV1 {
    /// Unit on Normal; validation Fault leaves the slot unchanged.
    ExactSlot,
    /// Tagged dynamic payload with a separately selected source residence. The
    /// named contracts on `DynamicFieldSetContractV1` (`I64_REPLACE`,
    /// `I64_INITIALIZE`, `TEXT_INITIALIZE`, `MAP_INITIALIZE`) are the former
    /// special modes. Text Replace takes its candidate at operation entry: a
    /// precommit Fault ends it internally; after commit the slot owns it, even
    /// if old End faults.
    DynamicValue(DynamicFieldSetContractV1),
}

impl FieldSetModeV1 {
    pub(crate) const DYNAMIC_I64_REPLACE: Self = Self::DynamicValue(DynamicFieldSetContractV1::I64_REPLACE);
    pub(crate) const DYNAMIC_I64_INITIALIZE: Self = Self::DynamicValue(DynamicFieldSetContractV1::I64_INITIALIZE);
    pub(crate) const DYNAMIC_TEXT_INITIALIZE: Self = Self::DynamicValue(DynamicFieldSetContractV1::TEXT_INITIALIZE);
    pub(crate) const DYNAMIC_MAP_INITIALIZE: Self = Self::DynamicValue(DynamicFieldSetContractV1::MAP_INITIALIZE);

    /// The dynamic value tag this mode stores; `None` for an exact slot.
    pub(crate) fn stored_value_tag_v1(self) -> Option<DynamicFieldValueTagV1> {
        match self {
            Self::ExactSlot => None,
            Self::DynamicValue(contract) => Some(contract.value_tag()),
        }
    }

    pub(crate) fn has_owned_text_candidate_v1(self) -> bool {
        self == Self::DYNAMIC_TEXT_INITIALIZE || self.consumes_text_candidate_on_fault_v1()
    }
    pub(crate) fn consumes_text_candidate_on_fault_v1(self) -> bool {
        matches!(self, Self::DynamicValue(contract)
            if contract.intent() == DynamicFieldWriteIntentV1::Replace
                && contract.value_tag() == DynamicFieldValueTagV1::Text
                && contract.residence() == DynamicFieldResidenceV1::TextHome)
    }
}

/// Value tag stored in the dynamic slot. This does not select how the payload
/// is kept alive; that is the independent `DynamicFieldResidenceV1` below.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicFieldValueTagV1 {
    Null,
    I64,
    Text,
    /// A Map moved into stable Map storage (Birth first-write only).
    Map,
    Object,
    /// A nullable object payload in a typed Birth formal. The slot is Null
    /// or an Object of the residence's exact class; the same End descriptor
    /// handles both alternatives.
    NullableObject,
    Array,
}

/// Source-selected residence disposition for a tagged dynamic payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicFieldResidenceV1 {
    None,
    TextHome,
    /// The Map moved into the slot; validated empty before the move.
    MapHome,
    ObjectHome(hakorune_mir_defs::CanonicalObjectIdV1),
    /// An empty Array handle moved into a Dynamic slot. This is narrower than
    /// a general Array residence: the source issuer proves no element was
    /// installed before the transfer.
    EmptyArrayHome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicFieldWriteIntentV1 {
    Initialize,
    Replace,
}

/// The physical FieldSet contract carries the tag and residence independently.
/// Construction rejects combinations that have no ownership meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DynamicFieldSetContractV1 {
    intent: DynamicFieldWriteIntentV1,
    value_tag: DynamicFieldValueTagV1,
    residence: DynamicFieldResidenceV1,
}

impl DynamicFieldSetContractV1 {
    /// No-Home I64 candidate. Validation Fault leaves the slot unchanged; commit
    /// detaches the old residence, then End consumes it. An End Fault does not
    /// roll back the new slot. Both Faults unwind the same caller Homes.
    pub(crate) const I64_REPLACE: Self = Self {
        intent: DynamicFieldWriteIntentV1::Replace,
        value_tag: DynamicFieldValueTagV1::I64,
        residence: DynamicFieldResidenceV1::None,
    };
    /// Birth first-write: the runtime checks Empty before committing the scalar.
    pub(crate) const I64_INITIALIZE: Self = Self {
        intent: DynamicFieldWriteIntentV1::Initialize,
        value_tag: DynamicFieldValueTagV1::I64,
        residence: DynamicFieldResidenceV1::None,
    };
    /// Birth first-write of an independently materialized Text residence.
    pub(crate) const TEXT_INITIALIZE: Self = Self {
        intent: DynamicFieldWriteIntentV1::Initialize,
        value_tag: DynamicFieldValueTagV1::Text,
        residence: DynamicFieldResidenceV1::TextHome,
    };
    /// Birth first-write: Empty validation precedes a move into stable Map storage.
    pub(crate) const MAP_INITIALIZE: Self = Self {
        intent: DynamicFieldWriteIntentV1::Initialize,
        value_tag: DynamicFieldValueTagV1::Map,
        residence: DynamicFieldResidenceV1::MapHome,
    };

    pub(crate) fn issue(
        intent: DynamicFieldWriteIntentV1,
        value_tag: DynamicFieldValueTagV1,
        residence: DynamicFieldResidenceV1,
    ) -> Option<Self> {
        let paired = matches!(
            (value_tag, residence),
            (DynamicFieldValueTagV1::Null | DynamicFieldValueTagV1::I64,
                DynamicFieldResidenceV1::None)
                | (DynamicFieldValueTagV1::Text, DynamicFieldResidenceV1::TextHome)
                | (DynamicFieldValueTagV1::Map, DynamicFieldResidenceV1::MapHome)
                | (DynamicFieldValueTagV1::Object, DynamicFieldResidenceV1::ObjectHome(_))
                | (DynamicFieldValueTagV1::NullableObject, DynamicFieldResidenceV1::ObjectHome(_))
                | (DynamicFieldValueTagV1::Array, DynamicFieldResidenceV1::EmptyArrayHome)
        );
        paired.then_some(Self { intent, value_tag, residence })
    }

    pub(crate) fn intent(self) -> DynamicFieldWriteIntentV1 { self.intent }
    pub(crate) fn value_tag(self) -> DynamicFieldValueTagV1 { self.value_tag }
    pub(crate) fn residence(self) -> DynamicFieldResidenceV1 { self.residence }
}

/// Source-selected field End law; neither mode creates an owning child Home.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldResidenceEndModeV1 {
    ArrayResidence,
    /// Take the current slot to Empty, then consume/End/dispose the detached
    /// outcome. End Fault does not restore the slot and cleanup continues.
    DynamicResidence,
}

/// The source-approved complete End body, in execution order. Only the
/// enclosing operation carries an SSA value; these steps issue no ownership.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObjectEndStepV1 {
    FieldResidence {
        field: hakorune_mir_defs::CanonicalFieldRefV1,
        mode: FieldResidenceEndModeV1,
    },
    ObjectField {
        field: hakorune_mir_defs::CanonicalFieldRefV1,
        child: hakorune_mir_defs::CanonicalObjectIdV1,
    },
    ReleaseOuter,
}


#[path = "invoke_map.rs"]
mod map;
#[path = "invoke_owned_array.rs"]
mod owned_array;
pub use owned_array::{
    DynamicCarrierArrayInvokeOperation, OwnedArrayInvokeOperation, OwnedArraySlotDescriptorV1,
};
#[path = "invoke_shared.rs"]
mod shared;
pub use shared::{SharedDescriptorV1, SharedInvokeOperation};
#[path = "invoke_counted_box.rs"]
mod counted_box;
pub use counted_box::{CountedBoxInvokeOperation, CountedBoxTargetV1};
#[path = "invoke_string.rs"]
mod string;
pub use string::{StringInvokeOperand, StringInvokeOperation};
#[path = "invoke_dynamic.rs"]
mod dynamic;
pub(crate) use dynamic::DynamicCallOperandV1;
pub use dynamic::{DynamicInvocationOperandV1, DynamicInvocationOperationV1, DynamicMaterializationOperandV1};
pub use map::{InvokeNormalResultKind, MapInvokeOperation, MapPlacementV1, MapValueKind};

impl crate::mir::MirInstruction {
    /// Identifies physical sites needing retained lifecycle validation.
    /// Presence is an obligation, never source eligibility or permission.
    pub(crate) fn requires_lifecycle_validation(&self) -> bool {
        matches!(
            self,
            Self::Invoke { .. }
                | Self::InvokeNormalResult { .. }
                | Self::ReturnFault { .. }
                | Self::FaultFrameEnter { .. }
                | Self::ArrayResidenceRelease { .. }
                | Self::StringResidenceInstall { .. }
                | Self::StringLength { .. }
                | Self::StringIndexOf { .. } | Self::StringSearch { .. }
                | Self::StringCompare { .. }
        ) || matches!(self, Self::Call(call)
                if matches!(call.callee, crate::mir::Callee::BirthConstructor { .. }))
    }
}

/// Hidden physical entry role, never a source parameter or runtime box type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaultFrameMode {
    RootOwned,
    Borrowed,
}

/// Logical support for a non-owning object result. This descriptor contains
/// no runtime value, acquired Home, or source admission. The selected producer
/// and both physical consumers must independently prove the same relation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorrowedResultSupportV1 {
    /// The original non-owning instance receiver, never logical argument zero.
    Receiver,
    /// Null or the original logical non-receiver argument.
    Formal(u32),
    /// The receiver's exact Map field owns the payload at this Text-key
    /// argument. The key is not a payload formal; holder and payload differ.
    ReceiverFieldSlot {
        field: hakorune_mir_defs::CanonicalFieldRefV1,
        key_ordinal: u32,
        object: hakorune_mir_defs::CanonicalObjectIdV1,
    },
}
impl BorrowedResultSupportV1 {
    /// Formal-only consumers must explicitly decline storage-supported results.
    pub fn formal_ordinal(self) -> Option<u32> {
        match self { Self::Formal(ordinal) => Some(ordinal), Self::Receiver | Self::ReceiverFieldSlot { .. } => None }
    }
}

/// Access is independent of the payload representation and lifetime support.
/// Unqualified legacy results acquire no new read or mut authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorrowedResultAccessV1 { LegacyUnqualified, ReadOnly }

/// Physical result projection; never source admission or inferred from a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvokeCallResultKind {
    /// Owned checked String pair, acquired only on the Call Normal edge.
    OwnedString,
    /// The callee returns an owned String pair or the null sentinel pair; the
    /// physical Call publishes it as one fresh opaque Dynamic carrier the
    /// caller must forward or End exactly once.
    NullableText,
    /// A live opaque carrier the callee transfers unchanged only on Normal.
    OwnedDynamicCarrier,
    Unit,
    I64,
    /// Exact source Bool; machine storage does not grant Integer semantics.
    Bool,
    /// The callee transfers a live checked-Map lease into caller-owned storage.
    Map,
    /// The callee transfers an owned object across the Return edge; the
    /// projected ValueId is a `MirType::Box(class)` handle the caller owns
    /// and must release exactly once.
    Handle,
    /// The callee's sealed claim is `NullableObject(C)`: the Return edge
    /// carries `BoxRef` or the `Void` null sentinel. The caller owns the
    /// object when non-null and owes a checked release — never the
    /// unconditional `Handle` contract.
    NullableHandle,
    /// Non-owning payload with its independently retained lifetime support.
    /// This result creates no Home or lease.
    BorrowedNullableHandle { support: BorrowedResultSupportV1, access: BorrowedResultAccessV1 },
    /// Same Normal value carries a source-issued Null/Fresh/Forward outcome.
    /// Non-null does not establish ownership; Forward borrows this actual.
    MixedHandle { formal_ordinal: u32 },
}

impl InvokeCallResultKind {
    /// The result's spelling in both JSON documents.
    pub(crate) fn wire_name_v1(self) -> &'static str {
        match self {
            Self::BorrowedNullableHandle { .. } => "borrowed_nullable_handle",
            Self::MixedHandle { .. } => "mixed_handle",
            Self::Bool => "bool",
            Self::Map => "map",
            Self::OwnedString => "text",
            Self::NullableText => "nullable_text",
            Self::OwnedDynamicCarrier => "dynamic_carrier",
            Self::Handle => "handle",
            Self::NullableHandle => "nullable_handle",
            Self::I64 => "i64",
            Self::Unit => "unit",
        }
    }

    pub(crate) const fn yields_carrier(self) -> bool {
        matches!(self, Self::NullableText | Self::OwnedDynamicCarrier)
    }

}

pub use hakorune_mir_ir::ArrayElementWriteValueV1;

/// One logical Birth actual. Static Text has no invented SSA value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BirthArgumentV1 {
    Value(ValueId),
    Text(StringInvokeOperand),
}
impl BirthArgumentV1 {
    pub fn value(&self) -> Option<ValueId> {
        match self { Self::Value(value) => Some(*value), Self::Text(text) => text.value() }
    }
    pub fn rewrite_value(&mut self, rewrite: impl FnMut(&mut ValueId)) {
        match self { Self::Value(value) => { let mut rewrite = rewrite; rewrite(value); }, Self::Text(text) => text.rewrite_value(rewrite) }
    }
}

/// Checked Birth is Unit-only. Its ordered actuals are the sole operand census;
/// no ordinary Call destination, result classification or parallel argv exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BirthInvokeV1 {
    pub key: hakorune_mir_defs::CanonicalSameModuleCallableKeyV1,
    pub receiver: ValueId,
    pub arguments: Box<[BirthArgumentV1]>,
    pub effects: EffectMask,
}
impl BirthInvokeV1 {
    pub fn from_value_arguments(key: hakorune_mir_defs::CanonicalSameModuleCallableKeyV1,
        receiver: ValueId, arguments: Vec<ValueId>, effects: EffectMask) -> Self {
        Self { key, receiver, arguments: arguments.into_iter().map(BirthArgumentV1::Value).collect(), effects }
    }
}

/// An external checked call carries the selected declaration and an exact SSA
/// receiver, if any. A provider owns the handle representation; user Box
/// storage and layout identifiers never participate.
#[derive(Clone, PartialEq, Eq)]
pub struct PluginInvokeV1 {
    pub(crate) config: Arc<PathBuf>,
    pub(crate) registry: Arc<BoxCallableRegistry>,
    pub(crate) declaration: Arc<PluginCallableDeclarationV1>,
    pub(crate) receiver: Option<ValueId>,
}

impl std::fmt::Debug for PluginInvokeV1 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let row = &self.declaration;
        f.debug_struct("PluginInvokeV1")
            .field("provider", &row.provider)
            .field("box", &row.box_name)
            .field("abi", &row.abi_version)
            .field("type_id", &row.type_id)
            .field("role", &row.role)
            .field("selector", &row.selector)
            .field("method_id", &row.method_id)
            .field("arguments", &row.arguments)
            .field("result", &row.result)
            .field("receiver", &self.receiver)
            .finish()
    }
}

impl PluginInvokeV1 {
    pub(crate) fn matches_registry(&self) -> bool {
        let row = self.declaration.as_ref();
        let key = BoxCallableKey::new(row.box_name.as_str(), row.role, row.selector.as_str(), 0);
        self.registry.get_entry(&key).and_then(|entry| entry.plugin_declaration.as_ref()) == Some(row)
    }

    pub(crate) fn has_checked_signature(&self) -> bool {
        let row = &self.declaration;
        row.arguments.is_empty() && self.config.is_absolute() && row.library.is_absolute()
            && row.abi_version == 1
            && match row.role {
                BoxCallableRole::Birth => {
                    self.receiver.is_none() && row.selector == "birth"
                        && row.result == PluginValueTypeV1::OwnedHandle
                }
                BoxCallableRole::Method => {
                    self.receiver.is_some() && row.selector != "birth" && row.selector != "fini"
                        && row.result == PluginValueTypeV1::I64
                }
                BoxCallableRole::Fini => {
                    self.receiver.is_some() && row.selector == "fini"
                        && row.result == PluginValueTypeV1::Unit
                }
                _ => false,
            }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum InvokeOperation {
    PluginInvoke(PluginInvokeV1),
    Birth(BirthInvokeV1),
    /// The embedded destination must be absent; the Normal projection owns it.
    Call {
        call: MirCall,
        result: InvokeCallResultKind,
    },
    /// Allocation only; constructor arguments belong to the subsequent Birth.
    NewBox {
        object: hakorune_mir_defs::CanonicalObjectIdV1,
    },
    /// Intrinsic Array allocation; one value exists only on Normal.
    IntrinsicArrayNew { placement: MapPlacementV1 },
    /// Compiler-owned Main entry adapter. All immutable UTF-8 arguments are
    /// constructed before Normal publishes one owned Array residence.
    ScriptArgumentsNew { values: Box<[String]> },
    /// Checked non-host Map lifecycle; source obligations come from Completion.
    Map(MapInvokeOperation),
    /// Checked expression String operations; never an Object handle lane.
    String(StringInvokeOperation),
    /// Source-selected ordinary Dynamic invocation. The selector and
    /// ordered operands are issued from the exact source-call loan; Normal
    /// publishes one opaque carrier, Fault publishes none.
    DynamicInvocation(DynamicInvocationOperationV1),
    /// A source-selected ArrayBox Get. The checked runtime publishes its
    /// language value through the opaque carrier owner.
    DynamicArrayGet { array: ValueId, index: ValueId },
    /// Borrow an integer payload from the exact opaque carrier. The source
    /// operator owns the resulting type check; the carrier remains live.
    DynamicCarrierInteger { carrier: ValueId },
    /// Checked I64 read of the original borrowed tag/payload parameter.
    DynamicBorrowedInteger { tagged: ValueId },
    /// Own the selected value, publishing one carrier on Normal.
    DynamicMaterializeBorrowed { operand: DynamicMaterializationOperandV1 },
    /// Checked source subtraction over an integer-valued carrier. The input
    /// remains live; Normal publishes a fresh opaque carrier, Fault none.
    DynamicCarrierSubI64 { carrier: ValueId, rhs: ValueId },
    /// `+` over operands whose kinds are known only at run time. Both are
    /// borrowed; Normal publishes a fresh carrier, Fault none.
    DynamicAdd { left: StringInvokeOperand, right: StringInvokeOperand },
    /// Truth of a value whose kind is known only at run time, for a Boolean
    /// context. The carrier is borrowed; Normal publishes a Bool.
    DynamicTruthy { carrier: ValueId },
    /// End exactly one opaque Dynamic result carrier.
    DynamicCarrierEnd { carrier: ValueId },
    /// Source-owned object slots; distinct from numeric Array state.
    OwnedArray(OwnedArrayInvokeOperation),
    /// Source-backed, thread-confined shared ownership of one payload.
    Shared(SharedInvokeOperation),
    /// Ordinary Box references share the counter in direct object storage.
    CountedBox(CountedBoxInvokeOperation),
    /// Source-owned opaque Dynamic carrier slots; no object End thunk or Get.
    DynamicCarrierArray(DynamicCarrierArrayInvokeOperation),
    /// Adopt the source-issued numeric state contract; Unit on Normal.
    ArrayStateContractClaim { contract_id: String, array: ValueId },
    /// Checked mutation; Unit on Normal and no mutation on Fault.
    ArrayElementWrite {
        site_id: crate::mir::ArrayWriteSiteId,
        kind: crate::mir::ArrayElementWriteKind,
        producer: crate::mir::ArrayWriteProducerKind,
        receiver: ValueId,
        index: Option<ValueId>,
        value: ArrayElementWriteValueV1,
    },
    /// Exact received-object scalar field; I64 only on Normal, no value on Fault.
    FieldGet {
        field: hakorune_mir_defs::CanonicalFieldRefV1,
        base: ValueId,
    },
    /// Observe an exact Dynamic object slot while its parent remains live.
    /// Normal lends the checked child class, admitting Null only when selected
    /// by the source purpose. A nonnull receiver refinement acquires no Home.
    ObjectFieldBorrow {
        field: hakorune_mir_defs::CanonicalFieldRefV1,
        base: ValueId,
        child: hakorune_mir_defs::CanonicalObjectIdV1,
        nullable: bool,
    },
    /// Checked source-selected mutation; the mode defines its commit/Fault law.
    FieldSet {
        mode: FieldSetModeV1,
        field: hakorune_mir_defs::CanonicalFieldRefV1,
        base: ValueId,
        value: ValueId,
    },
    /// Store a proven user-object child handle into an exact field. The
    /// lease moves into the object slot on both edges — a faulted checked
    /// store leaves the in-flight child owned by this frame, so the
    /// emitted discharge releases it under the child's own type id.
    ObjectFieldSet {
        field: hakorune_mir_defs::CanonicalFieldRefV1,
        base: ValueId,
        value: ValueId,
        child: hakorune_mir_defs::CanonicalObjectIdV1,
    },
    /// Consume a completed Home; both outcomes continue the cleanup chain.
    HomeRelease {
        object: hakorune_mir_defs::CanonicalObjectIdV1,
        value: ValueId,
    },
    /// Release a nullable received handle only when the value is non-null:
    /// the `Void` sentinel skips the reclaim, a `BoxRef` releases once.
    HomeReleaseIfLive {
        object: hakorune_mir_defs::CanonicalObjectIdV1,
        value: ValueId,
    },
    /// Complete End, including all children, only for the SAME value's Fresh
    /// outcome. Null/Forward consume no owned storage or supporting anchor.
    ObjectEndIfOwned {
        object: hakorune_mir_defs::CanonicalObjectIdV1,
        value: ValueId,
        end: Box<[ObjectEndStepV1]>,
    },
    /// Reclaim only incomplete outer storage; never invoke the parent's fini.
    ReclaimUnpublished {
        object: hakorune_mir_defs::CanonicalObjectIdV1,
        value: ValueId,
    },
    /// Read the field's owned residence handle and release it when live.
    /// Slots are zero-initialized, so an unwritten field is skipped; the
    /// operation itself only runs for proven provider residences.
    OwnedFieldResidenceRelease {
        mode: FieldResidenceEndModeV1,
        field: hakorune_mir_defs::CanonicalFieldRefV1,
        base: ValueId,
    },
    /// Read the field's owned user-object handle and release it when live.
    /// The child must be `PlainI64NoHook` or a sealed
    /// `OwnedArrayFieldsNoHook` — the physical consumer walks the child's
    /// `owned_residences` layout mark newest-first before
    /// `home_release_plain_i64_v1` under the child's own type id. Deeper
    /// teardown stays unadmitted.
    OwnedObjectFieldRelease {
        field: hakorune_mir_defs::CanonicalFieldRefV1,
        base: ValueId,
        child: hakorune_mir_defs::CanonicalObjectIdV1,
    },
}

impl InvokeOperation {
    /// The text operands an operation borrows, as the source verifiers read
    /// them. A Dynamic `+` borrows its pair exactly like the String `+`.
    pub(crate) fn borrowed_text_operation_v1(&self) -> Option<std::borrow::Cow<'_, StringInvokeOperation>> {
        use std::borrow::Cow;
        match self {
            Self::String(operation) => Some(Cow::Borrowed(operation)),
            Self::DynamicAdd { left, right } => Some(Cow::Owned(StringInvokeOperation::Add {
                left: left.clone(), right: right.clone() })),
            _ => None,
        }
    }
    pub(crate) const RAW_ARRAY_NEW: Self = Self::IntrinsicArrayNew { placement: MapPlacementV1::Local };

    pub(crate) fn counted_container_new_target(&self) -> Option<CountedBoxTargetV1> {
        match self {
            Self::Map(MapInvokeOperation::New { placement: MapPlacementV1::DirectCounted }) =>
                Some(CountedBoxTargetV1::Map),
            Self::IntrinsicArrayNew { placement: MapPlacementV1::DirectCounted } =>
                Some(CountedBoxTargetV1::Array),
            _ => None,
        }
    }

    pub fn normal_result_kind(&self) -> Option<InvokeNormalResultKind> {
        match self {
            Self::PluginInvoke(call) => match call.declaration.result {
                PluginValueTypeV1::Unit => None,
                PluginValueTypeV1::I64 => Some(InvokeNormalResultKind::I64),
                PluginValueTypeV1::OwnedHandle => Some(InvokeNormalResultKind::Handle),
            },
            Self::IntrinsicArrayNew { placement: MapPlacementV1::DirectCounted } =>
                Some(InvokeNormalResultKind::Array),
            Self::NewBox { .. } | Self::IntrinsicArrayNew { .. } | Self::ScriptArgumentsNew { .. } =>
                Some(InvokeNormalResultKind::Handle),
            Self::FieldGet { .. } => Some(InvokeNormalResultKind::I64),
            Self::ObjectFieldBorrow { .. } => Some(InvokeNormalResultKind::BorrowedNullableHandle),
            Self::Map(operation) => operation.normal_result_kind(),
            Self::String(operation) => operation.normal_result_kind(),
            Self::DynamicInvocation(_) => Some(InvokeNormalResultKind::DynamicCarrier),
            Self::DynamicArrayGet { .. } | Self::DynamicMaterializeBorrowed { .. } =>
                Some(InvokeNormalResultKind::DynamicCarrier),
            Self::DynamicCarrierInteger { .. } | Self::DynamicBorrowedInteger { .. } =>
                Some(InvokeNormalResultKind::I64),
            Self::DynamicCarrierSubI64 { .. } | Self::DynamicAdd { .. } =>
                Some(InvokeNormalResultKind::DynamicCarrier),
            Self::DynamicTruthy { .. } => Some(InvokeNormalResultKind::Bool),
            Self::OwnedArray(operation) => operation.normal_result_kind(),
            Self::Shared(operation) => operation.normal_result_kind(),
            Self::CountedBox(_) => None,
            Self::DynamicCarrierArray(_) => None,
            Self::Call {
                result: InvokeCallResultKind::I64,
                ..
            } => Some(InvokeNormalResultKind::I64),
            Self::Call {
                result: InvokeCallResultKind::Bool,
                ..
            } => Some(InvokeNormalResultKind::Bool),
            Self::Call { result: InvokeCallResultKind::OwnedString, .. } => Some(InvokeNormalResultKind::OwnedString),
            Self::Call { result: InvokeCallResultKind::NullableText | InvokeCallResultKind::OwnedDynamicCarrier, .. } =>
                Some(InvokeNormalResultKind::DynamicCarrier),
            Self::Call {
                result: InvokeCallResultKind::Map,
                ..
            } => Some(InvokeNormalResultKind::Map),
            Self::Call {
                result: InvokeCallResultKind::Handle,
                ..
            } => Some(InvokeNormalResultKind::Handle),
            Self::Call {
                result: InvokeCallResultKind::NullableHandle,
                ..
            } => Some(InvokeNormalResultKind::NullableHandle),
            Self::Call {
                result: InvokeCallResultKind::BorrowedNullableHandle { .. },
                ..
            } => Some(InvokeNormalResultKind::BorrowedNullableHandle),
            Self::Call { result: InvokeCallResultKind::MixedHandle { .. }, .. } => {
                Some(InvokeNormalResultKind::MixedHandle)
            }
            Self::Call {
                result: InvokeCallResultKind::Unit,
                ..
            }
            | Self::Birth(_)
            | Self::DynamicCarrierEnd { .. }
            | Self::FieldSet { .. }
            | Self::ObjectFieldSet { .. }
            | Self::ArrayStateContractClaim { .. }
            | Self::ArrayElementWrite { .. }
            | Self::HomeRelease { .. }
            | Self::HomeReleaseIfLive { .. }
            | Self::ObjectEndIfOwned { .. }
            | Self::ReclaimUnpublished { .. }
            | Self::OwnedFieldResidenceRelease { .. }
            | Self::OwnedObjectFieldRelease { .. } => None,
        }
    }

    pub fn effects(&self) -> EffectMask {
        match self {
            Self::PluginInvoke(call) => {
                let effects = EffectMask::READ.union(EffectMask::WRITE)
                    .union(EffectMask::IO).add(Effect::Control);
                if call.declaration.role == BoxCallableRole::Birth {
                    effects.add(Effect::Alloc)
                } else {
                    effects
                }
            }
            Self::Map(operation) => operation.effects(),
            Self::String(operation) => operation.effects(),
            Self::DynamicInvocation(_) => EffectMask::READ.add(Effect::Control),
            Self::DynamicArrayGet { .. } => EffectMask::READ.add(Effect::Alloc).add(Effect::Control),
            Self::DynamicCarrierInteger { .. } | Self::DynamicBorrowedInteger { .. } =>
                EffectMask::READ.add(Effect::Control),
            Self::DynamicTruthy { .. } => EffectMask::READ.add(Effect::Control),
            Self::DynamicCarrierSubI64 { .. } | Self::DynamicAdd { .. } => {
                EffectMask::READ.add(Effect::Alloc).add(Effect::Control)
            }
            Self::DynamicMaterializeBorrowed { .. } => {
                EffectMask::READ.add(Effect::WriteHeap).add(Effect::Alloc).add(Effect::Control)
            }
            Self::DynamicCarrierEnd { .. } => EffectMask::WRITE.add(Effect::Control),
            Self::OwnedArray(operation) => operation.effects(),
            Self::Shared(operation) => operation.effects(),
            Self::CountedBox(operation) => operation.effects(),
            Self::DynamicCarrierArray(operation) => operation.effects(),
            Self::Birth(call) => call.effects.add(Effect::Control),
            Self::Call { call, .. } => call.effects.add(Effect::Control),
            Self::NewBox { .. } | Self::IntrinsicArrayNew { .. } | Self::ScriptArgumentsNew { .. } => {
                EffectMask::CONTROL.add(Effect::Alloc)
            }
            Self::FieldGet { .. } | Self::ObjectFieldBorrow { .. } => {
                EffectMask::READ.add(Effect::Control)
            }
            Self::ArrayElementWrite {
                value:
                    ArrayElementWriteValueV1::Text(_) | ArrayElementWriteValueV1::DynamicCarrier(_),
                ..
            } => EffectMask::WRITE.add(Effect::Alloc).add(Effect::Control),
            Self::FieldSet {
                mode: FieldSetModeV1::DYNAMIC_MAP_INITIALIZE,
                ..
            } => EffectMask::WRITE.add(Effect::Alloc).add(Effect::Control),
            Self::FieldSet { .. }
            | Self::ObjectFieldSet { .. }
            | Self::ArrayStateContractClaim { .. }
            | Self::ArrayElementWrite { .. } => EffectMask::WRITE.add(Effect::Control),
            Self::HomeRelease { .. }
            | Self::HomeReleaseIfLive { .. }
            | Self::ObjectEndIfOwned { .. }
            | Self::ReclaimUnpublished { .. }
            | Self::OwnedFieldResidenceRelease { .. }
            | Self::OwnedObjectFieldRelease { .. } => EffectMask::WRITE
                .union(EffectMask::MUT)
                .union(EffectMask::IO)
                .add(Effect::Control),
        }
    }

    pub fn used_values(&self) -> Vec<ValueId> {
        match self {
            Self::PluginInvoke(call) => call.receiver.into_iter().collect(),
            Self::Map(operation) => operation.used_values(),
            Self::String(operation) => operation.used_values(),
            Self::DynamicInvocation(operation) => operation.used_values(),
            Self::DynamicArrayGet { array, index } => vec![*array, *index],
            Self::DynamicCarrierInteger { carrier } | Self::DynamicCarrierEnd { carrier } => vec![*carrier],
            Self::DynamicBorrowedInteger { tagged } => vec![*tagged],
            Self::DynamicMaterializeBorrowed { operand } => vec![operand.value()],
            Self::DynamicCarrierSubI64 { carrier, rhs } => vec![*carrier, *rhs],
            Self::DynamicTruthy { carrier } => vec![*carrier],
            Self::DynamicAdd { left, right } =>
                [left, right].into_iter().filter_map(StringInvokeOperand::value).collect(),
            Self::OwnedArray(operation) => operation.used_values(),
            Self::Shared(operation) => operation.used_values(),
            Self::CountedBox(operation) => vec![operation.value()],
            Self::DynamicCarrierArray(operation) => operation.used_values(),
            Self::Birth(call) => std::iter::once(call.receiver).chain(call.arguments.iter().filter_map(BirthArgumentV1::value)).collect(),
            Self::Call { call, .. } => {
                let mut values = Vec::new();
                call.for_each_value_operand(|value| values.push(value));
                values
            }
            Self::NewBox { .. } | Self::IntrinsicArrayNew { .. } | Self::ScriptArgumentsNew { .. } => Vec::new(),
            Self::ArrayStateContractClaim { array, .. } => vec![*array],
            Self::ArrayElementWrite {
                receiver,
                index,
                value,
                ..
            } => {
                let mut values = vec![*receiver];
                values.extend(index.iter().copied());
                values.extend(value.used_values());
                values
            }
            Self::FieldSet { base, value, .. } | Self::ObjectFieldSet { base, value, .. } => {
                vec![*base, *value]
            }
            Self::FieldGet { base, .. }
            | Self::ObjectFieldBorrow { base, .. }
            | Self::OwnedFieldResidenceRelease { base, .. }
            | Self::OwnedObjectFieldRelease { base, .. } => vec![*base],
            Self::HomeRelease { value, .. }
            | Self::HomeReleaseIfLive { value, .. }
            | Self::ObjectEndIfOwned { value, .. }
            | Self::ReclaimUnpublished { value, .. } => {
                vec![*value]
            }
        }
    }

    pub fn rewrite_values(&mut self, mut rewrite: impl FnMut(&mut ValueId)) {
        match self {
            Self::PluginInvoke(call) => { if let Some(receiver) = &mut call.receiver { rewrite(receiver); } },
            Self::Map(operation) => operation.rewrite_values(rewrite),
            Self::String(operation) => operation.rewrite_values(rewrite),
            Self::DynamicInvocation(operation) => operation.rewrite_values(rewrite),
            Self::DynamicArrayGet { array, index } => { rewrite(array); rewrite(index); }
            Self::DynamicCarrierInteger { carrier } | Self::DynamicCarrierEnd { carrier } => rewrite(carrier),
            Self::DynamicBorrowedInteger { tagged } => rewrite(tagged),
            Self::DynamicMaterializeBorrowed { operand } => operand.rewrite_value(rewrite),
            Self::DynamicTruthy { carrier } => rewrite(carrier),
            Self::DynamicCarrierSubI64 { carrier, rhs } => {
                rewrite(carrier);
                rewrite(rhs);
            }
            Self::DynamicAdd { left, right } => {
                left.rewrite_value(&mut rewrite);
                right.rewrite_value(rewrite);
            }
            Self::OwnedArray(operation) => operation.rewrite_values(rewrite),
            Self::Shared(operation) => operation.rewrite_values(rewrite),
            Self::CountedBox(operation) => operation.rewrite_values(rewrite),
            Self::DynamicCarrierArray(operation) => operation.rewrite_values(rewrite),
            Self::Birth(call) => {
                rewrite(&mut call.receiver);
                for argument in &mut call.arguments { argument.rewrite_value(&mut rewrite); }
            }
            Self::Call { call, .. } => {
                call.rewrite_value_operands(rewrite);
            }
            Self::NewBox { .. } | Self::IntrinsicArrayNew { .. } | Self::ScriptArgumentsNew { .. } => {}
            Self::ArrayStateContractClaim { array, .. } => rewrite(array),
            Self::ArrayElementWrite {
                receiver,
                index,
                value,
                ..
            } => {
                rewrite(receiver);
                if let Some(index) = index {
                    rewrite(index);
                }
                value.rewrite_values(rewrite);
            }
            Self::FieldGet { base, .. }
            | Self::ObjectFieldBorrow { base, .. }
            | Self::OwnedFieldResidenceRelease { base, .. }
            | Self::OwnedObjectFieldRelease { base, .. } => rewrite(base),
            Self::HomeRelease { value, .. }
            | Self::HomeReleaseIfLive { value, .. }
            | Self::ObjectEndIfOwned { value, .. }
            | Self::ReclaimUnpublished { value, .. } => rewrite(value),
            Self::FieldSet { base, value, .. } | Self::ObjectFieldSet { base, value, .. } => {
                rewrite(base);
                rewrite(value);
            }
        }
    }
}


impl super::MirInstruction {
    pub(in crate::mir) fn invoke_normal_projection(&self) -> Option<(crate::mir::BasicBlockId, ValueId)> {
        match self {
            Self::InvokeNormalResult { invoke_block, dst } => Some((*invoke_block, *dst)),
            _ => None,
        }
    }
}
