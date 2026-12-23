//! Stored binding state, branch equality, and the observation conversions.
use super::*;
use super::super::{CheckedInitializerExpressionFrameV1, FieldWritePlanV1, MapFieldGetLocalV1};

#[derive(Clone)]
pub(super) enum StoredLocal {
    /// A Float Local: carried and displayed only, with no obligation.
    Float,
    StaticText {
        definition: SourceExprSiteV1,
    },
    Text {
        root: BindingRefV1,
        acquisition: TextResidenceAcquisitionV1,
    },
    /// Exact mutually-exclusive Text result of one source If. The branch
    /// source carries both ordered producers; neither arm is selected here.
    TextBranch {
        source: std::rc::Rc<BranchNormalTextSourceV1>,
    },
    /// A Text carrier after a verified Loop. The exact product owns the
    /// Static/Owned predecessor choice; this state grants no independent Home.
    LoopText {
        product: std::rc::Rc<crate::mir::loop_recipe_contract::VerifiedSourceLoopRecipeProductV2>,
    },
    NamedArrayHolder(crate::mir::resolved_semantics::NamedArrayHolderSourceLoanV1),
    Home {
        acquisition: OwnedExprSiteV1,
        construction_origin: Option<(BindingRefV1, OwnedExprSiteV1)>,
        /// Immutable declaration source; branch-local readiness is not shared here.
        construction_source: Option<
            std::rc::Rc<
                crate::mir::normal_callable_semantic_package::ConstructionSourceStructureV1,
            >,
        >,
        ready: BTreeMap<hakorune_mir_defs::CanonicalFieldRefV1, FieldWritePlanV1>,
    },
    /// An independently owned Shared handle, not the payload's New Home.
    Shared {
        acquisition: OwnedExprSiteV1,
        payload_acquisition: OwnedExprSiteV1,
        construction_source: std::rc::Rc<crate::mir::normal_callable_semantic_package::ConstructionSourceStructureV1>,
        ready: BTreeMap<hakorune_mir_defs::CanonicalFieldRefV1, FieldWritePlanV1>,
    },
    /// A call-result handle the caller received as an owned Home. It owes
    /// the caller's exit exactly one release like a `Home`, but its
    /// acquisition is a call site — never a `new` site — so the
    /// home-acquisition lookups must not surface it.
    ReceivedHandle {
        acquisition: OwnedExprSiteV1,
    },
    /// A nullable receiver-call result the caller owns only when non-null.
    /// It owes the caller's exit a checked release and must never satisfy
    /// a `Handle`-only probe — the `Void` sentinel is a real outcome.
    ReceivedNullable {
        acquisition: OwnedExprSiteV1,
    },
    /// An opaque Dynamic invocation result retained with its exact source
    /// frame and lifecycle. It grants no read or move classification.
    DynamicInvocationResult {
        frame: std::rc::Rc<CheckedInitializerExpressionFrameV1>,
    },
    LexicalDynamic(SourceLoopDynamicProducerV1),
    /// Original call result and borrowed root remain distinct, owning nothing.
    BorrowedNullable(borrowed_nullable::BorrowedNullableStateV1),
    StoredMapGet(std::rc::Rc<MapFieldGetLocalV1>),
    ReceivedMixed(Box<crate::mir::normal_callable_semantic_package::MixedLocalCallSourceLoanV1>),
    Map { origin: Option<OwnedExprSiteV1> },
    CountedSlotMap { acquisition: OwnedExprSiteV1, nullable: bool },
    /// A `: MapBox` declared formal — caller-owned map storage borrowed
    /// read-only for the call. It reads like a live map but owns nothing:
    /// no End obligation, no ownership transfer back, no map-local return.
    BorrowedMap,
    Consumed,
    /// Explicit source move, distinct from the legacy implicit take path.
    MovedOut,
    Handle(BindingRefV1),
    /// A local bound to a proven `receiver.field` read whose declared type
    /// is an ordinary box — a borrowed alias into the receiver's storage.
    /// It joins no Home set, owes no release, and is never observable as a
    /// movable value: `observe` returns `None` so selected-`new` argument
    /// observation cannot silently transfer the root's lease. The stored
    /// class is the field's declared type name — the receiver-class
    /// authority for a later `alias.<field>` read.
    FieldAlias {
        class: Box<str>,
        root: BindingRefV1,
        borrow: Option<FieldAliasPathV1>,
    },
    BorrowedArray {
        source: super::super::field_read::BorrowedArrayFieldSourceV1,
        root: BindingRefV1,
    },
    Trivial(Option<SourceScalarKind>),
    /// A binding produced by an inventoried call expression. The value
    /// exists at later sites but carries no scalar/rooted-storage class —
    /// it is neither a trivial local nor a Home/Map/Handle root.
    BoundValue,
    /// A binding or site holding the exact source `null` literal. It is
    /// neither a trivial scalar nor a handle root — only its own fact.
    Null,
    /// A local whose complete original source SUM is the tagged Dynamic
    /// carrier. The source-point proof remains required at each read.
    TaggedDynamic,
    Uninitialized,
}

impl OrdinaryObservation {
    pub(in crate::mir::resolved_semantics::home_new_prefix) fn is_trivial(&self) -> bool {
        match self {
            Self::Integer(_) | Self::Bool(_) | Self::TrivialLocal(..) => true,
            Self::Null | Self::Float | Self::Handle(_) | Self::TaggedDynamicLocal(_) | Self::BoundValue(_) => false,
        }
    }

    pub(in crate::mir::resolved_semantics::home_new_prefix) fn into_selected_argument(self) -> Option<SelectedNewArgumentKindV1> {
        match self {
            Self::Integer(value) => Some(SelectedNewArgumentKindV1::Integer(value)),
            Self::Bool(value) => Some(SelectedNewArgumentKindV1::Bool(value)),
            Self::Null => Some(SelectedNewArgumentKindV1::Null),
            Self::Float => None,
            Self::TrivialLocal(binding, _) => Some(SelectedNewArgumentKindV1::Local { binding }),
            Self::Handle(root) => Some(SelectedNewArgumentKindV1::Handle { binding: root }),
            Self::TaggedDynamicLocal(binding) => {
                Some(SelectedNewArgumentKindV1::BoundValue { binding })
            }
            Self::BoundValue(binding) => Some(SelectedNewArgumentKindV1::BoundValue { binding }),
        }
    }
}

pub(in crate::mir::resolved_semantics::home_new_prefix) fn stored_local_same(left: &StoredLocal, right: &StoredLocal) -> bool {
    match (left, right) {
        (StoredLocal::StaticText { definition: a }, StoredLocal::StaticText { definition: b }) => {
            a == b
        }
        (
            StoredLocal::Text {
                root: a,
                acquisition: ap,
            },
            StoredLocal::Text {
                root: b,
                acquisition: bp,
            },
        ) => a == b && ap.same_source(bp),
        (StoredLocal::LoopText { product: a }, StoredLocal::LoopText { product: b }) => {
            std::rc::Rc::ptr_eq(a, b)
        }
        (StoredLocal::TextBranch { source: a }, StoredLocal::TextBranch { source: b }) => {
            std::rc::Rc::ptr_eq(a, b)
        }
        (StoredLocal::NamedArrayHolder(a), StoredLocal::NamedArrayHolder(b)) => a == b,
        (
            StoredLocal::BorrowedArray {
                source: a,
                root: ar,
            },
            StoredLocal::BorrowedArray {
                source: b,
                root: br,
            },
        ) => a == b && ar == br,
        (
            StoredLocal::Home {
                acquisition: a,
                construction_origin: ao,
                construction_source: ac,
                ready: ar,
            },
            StoredLocal::Home {
                acquisition: b,
                construction_origin: bo,
                construction_source: bc,
                ready: br,
            },
        ) => {
            a == b
                && ao == bo
                && ar.len() == br.len()
                && ar.iter().all(|(field, frame)| {
                    br.get(field).is_some_and(|other| frame.same_source(other))
                })
                && match (ac, bc) {
                    (None, None) => true,
                    (Some(a), Some(b)) => std::rc::Rc::ptr_eq(a, b),
                    _ => false,
                }
        }
        (
            StoredLocal::ReceivedHandle { acquisition: a },
            StoredLocal::ReceivedHandle { acquisition: b },
        ) => a == b,
        (
            StoredLocal::ReceivedNullable { acquisition: a },
            StoredLocal::ReceivedNullable { acquisition: b },
        ) => a == b,
        (
            StoredLocal::DynamicInvocationResult { frame: a },
            StoredLocal::DynamicInvocationResult { frame: b },
        ) => std::rc::Rc::ptr_eq(a, b),
        (StoredLocal::LexicalDynamic(a), StoredLocal::LexicalDynamic(b)) => a == b,
        (StoredLocal::Map { origin: a }, StoredLocal::Map { origin: b }) => a == b,
        (StoredLocal::CountedSlotMap { acquisition: a, nullable: n }, StoredLocal::CountedSlotMap { acquisition: b, nullable: m }) => a == b && n == m,
        (StoredLocal::BorrowedNullable(a), StoredLocal::BorrowedNullable(b)) => a == b,
        (StoredLocal::StoredMapGet(a), StoredLocal::StoredMapGet(b)) => std::rc::Rc::ptr_eq(a, b),
        (StoredLocal::ReceivedMixed(a), StoredLocal::ReceivedMixed(b)) => a == b,
        (StoredLocal::BorrowedMap, StoredLocal::BorrowedMap) => true,
        (StoredLocal::Consumed, StoredLocal::Consumed) => true,
        (StoredLocal::MovedOut, StoredLocal::MovedOut) => true,
        (StoredLocal::Shared { acquisition: a, payload_acquisition: ap, construction_source: ac, ready: ar },
         StoredLocal::Shared { acquisition: b, payload_acquisition: bp, construction_source: bc, ready: br }) =>
            a == b && ap == bp && std::rc::Rc::ptr_eq(ac, bc) && ar.len() == br.len()
                && ar.iter().all(|(field, frame)| br.get(field).is_some_and(|other| frame.same_source(other))),
        (StoredLocal::Handle(a), StoredLocal::Handle(b)) => a == b,
        (
            StoredLocal::FieldAlias {
                class: a,
                root: ar,
                borrow: ab,
            },
            StoredLocal::FieldAlias {
                class: b,
                root: br,
                borrow: bb,
            },
        ) => a == b && ar == br && ab == bb,
        (StoredLocal::Trivial(a), StoredLocal::Trivial(b)) => a == b,
        (StoredLocal::BoundValue, StoredLocal::BoundValue) => true,
        (StoredLocal::TaggedDynamic, StoredLocal::TaggedDynamic) => true,
        (StoredLocal::Null, StoredLocal::Null) => true,
        (StoredLocal::Float, StoredLocal::Float) => true,
        (StoredLocal::Uninitialized, StoredLocal::Uninitialized) => true,
        _ => false,
    }
}

pub(in crate::mir::resolved_semantics::home_new_prefix) fn stored_local_kind(local: Option<&StoredLocal>) -> &'static str {
    match local {
        Some(StoredLocal::Text { .. }) => "Text",
        Some(StoredLocal::TextBranch { .. }) => "TextBranch",
        Some(StoredLocal::LoopText { .. }) => "LoopText",
        Some(StoredLocal::StaticText { .. }) => "StaticText",
        Some(_) => "Other",
        None => "Absent",
    }
}
