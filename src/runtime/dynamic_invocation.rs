//! Runtime owner for ordinary source-bound Dynamic invocation.
//!
//! Source admission supplies the exact selector and arity. This module joins
//! those values with the receiver's runtime class through one immutable
//! provider table, freezes one plan, invokes it once, and publishes one
//! representation-neutral carrier that must be ended exactly once.

use crate::box_trait::{BoolBox, IntegerBox, NyashBox, StringBox};
use crate::boxes::string_ops::{self, StringIndexMode};
use crate::boxes::NullBox;
use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::num::NonZeroU64;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};

const CARRIER_TOKEN_BRAND: u64 = 1 << 63;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicInvocationFailureV1 {
    InvalidCarrier,
    MissingProvider,
    AmbiguousProvider,
    ArgumentTypeMismatch,
    CarrierSpaceExhausted,
}

/// Opaque lifecycle identity for one published Dynamic result.
///
/// The raw word is the transport representation only. It grants no payload
/// interpretation, and a second `end` is rejected by the owner.
#[derive(Debug, PartialEq, Eq)]
pub struct DynamicCarrierTokenV1(NonZeroU64);

/// The currently supported payloads of a caller-owned synchronous borrow.
pub enum DynamicCarrierBorrowV1 {
    Null,
    Integer(i64),
    Bool(bool),
    Text(DynamicCarrierTextBorrowV1),
    Unsupported,
}

/// Keep the exact StringBox alive after releasing the carrier registry lock.
pub struct DynamicCarrierTextBorrowV1(Arc<dyn NyashBox>);

impl DynamicCarrierTextBorrowV1 {
    pub fn as_str(&self) -> &str {
        &self.0.as_any().downcast_ref::<StringBox>()
            .expect("carrier Text borrow was checked at admission").value
    }
}

impl DynamicCarrierTokenV1 {
    pub fn from_raw_v1(raw: u64) -> Result<Self, DynamicInvocationFailureV1> {
        if raw & CARRIER_TOKEN_BRAND == 0 {
            return Err(DynamicInvocationFailureV1::InvalidCarrier);
        }
        NonZeroU64::new(raw)
            .map(Self)
            .ok_or(DynamicInvocationFailureV1::InvalidCarrier)
    }

    pub const fn raw_v1(&self) -> u64 {
        self.0.get()
    }

    /// Read the live caller-owned carrier without transferring its End obligation.
    pub fn borrow_sync_v1(&self) -> Result<DynamicCarrierBorrowV1, DynamicInvocationFailureV1> {
        use DynamicCarrierBorrowV1 as Borrow;
        self.with_payload_v1(|payload| match payload {
            CarrierPayloadV1::Null => Borrow::Null,
            CarrierPayloadV1::Integer(value) => Borrow::Integer(*value),
            CarrierPayloadV1::Bool(value) => Borrow::Bool(*value),
            CarrierPayloadV1::Object(value) if value.as_any().is::<StringBox>() => {
                Borrow::Text(DynamicCarrierTextBorrowV1(Arc::clone(value)))
            }
            CarrierPayloadV1::Object(_) | CarrierPayloadV1::Weak(_) => Borrow::Unsupported,
        })
    }

    /// Read an integer payload for a separately admitted Dynamic operator.
    /// This does not end, copy, or reclassify the carrier.
    pub fn integer_payload_v1(&self) -> Result<i64, DynamicInvocationFailureV1> {
        match self.snapshot_v1()? {
            CarrierPayloadV1::Integer(value) => Ok(value),
            _ => Err(DynamicInvocationFailureV1::ArgumentTypeMismatch),
        }
    }

    /// Borrow the scalar view under the existing caller-owned token check.
    pub fn scalar_equality_operand_v1(
        &self,
    ) -> Result<Option<DynamicEqualityScalarV1>, DynamicInvocationFailureV1> {
        self.with_payload_v1(|payload| match payload {
            CarrierPayloadV1::Integer(value) => Some(DynamicEqualityScalarV1::Integer(*value)),
            CarrierPayloadV1::Bool(value) => Some(DynamicEqualityScalarV1::Bool(*value)),
            _ => None,
        })
    }

    /// Whether this live carrier holds the null value; it is not consumed.
    pub fn is_null_v1(&self) -> Result<bool, DynamicInvocationFailureV1> {
        Ok(matches!(self.snapshot_v1()?, CarrierPayloadV1::Null))
    }

    /// Copy an exact StringBox payload while borrowing the carrier. The token
    /// remains live and keeps its caller-owned End obligation.
    pub fn text_snapshot_v1(&self) -> Result<String, DynamicInvocationFailureV1> {
        let DynamicCarrierBorrowV1::Text(value) = self.borrow_sync_v1()? else {
            return Err(DynamicInvocationFailureV1::ArgumentTypeMismatch);
        };
        Ok(value.as_str().to_owned())
    }

    /// Borrow this carrier with the language's `String + Dynamic` display
    /// rule. The token remains live and keeps its caller-owned End obligation.
    pub fn string_add_suffix_v1(&self) -> Result<String, DynamicInvocationFailureV1> {
        use crate::runtime::semantics::{display_string_add_value, StringAddDisplayValue as Display};
        let snapshot = self.snapshot_v1()?;
        let value = match &snapshot {
            CarrierPayloadV1::Null => Display::Null,
            CarrierPayloadV1::Integer(value) => Display::Integer(*value),
            CarrierPayloadV1::Bool(value) => Display::Bool(*value),
            CarrierPayloadV1::Object(value) => Display::BoxRef(value.as_ref()),
            CarrierPayloadV1::Weak(value) => Display::WeakBox { usable_target: value.upgrade().is_some() },
        };
        display_string_add_value(value).map_err(|_| DynamicInvocationFailureV1::ArgumentTypeMismatch)
    }

    /// Subtract one source-qualified I64 while borrowing this carrier. The
    /// original token remains caller-owned; Normal publishes a fresh carrier
    /// and Fault publishes none.
    pub fn subtract_i64_v1(
        &self,
        rhs: i64,
    ) -> Result<Self, DynamicInvocationFailureV1> {
        let lhs = self.integer_payload_v1()?;
        publish_carrier_v1(CarrierPayloadV1::Integer(lhs.wrapping_sub(rhs)))
    }

    /// End the exact opaque carrier once. Forwarding keeps the same token and
    /// does not call this method at the forwarding point.
    pub fn end_v1(self) -> Result<(), DynamicInvocationFailureV1> {
        let payload = {
            let mut carriers = carriers().lock().expect("Dynamic carrier mutex poisoned");
            match carriers.get(&self.0) {
                Some(carrier) if carrier.owner == CarrierOwnerV1::Caller => {}
                _ => return Err(DynamicInvocationFailureV1::InvalidCarrier),
            }
            carriers
                .remove(&self.0)
                .map(|carrier| carrier.payload)
                .ok_or(DynamicInvocationFailureV1::InvalidCarrier)?
        };
        drop(payload);
        Ok(())
    }

    /// Transfer the caller's single End obligation to one Array residence.
    /// The registry transition is atomic, so two arrays cannot adopt one token.
    pub fn attach_to_array_v1(
        self,
        owner_identity: usize,
    ) -> Result<(), DynamicInvocationFailureV1> {
        if owner_identity == 0 {
            return Err(DynamicInvocationFailureV1::InvalidCarrier);
        }
        let mut carriers = carriers().lock().expect("Dynamic carrier mutex poisoned");
        let carrier = carriers
            .get_mut(&self.0)
            .ok_or(DynamicInvocationFailureV1::InvalidCarrier)?;
        if carrier.owner != CarrierOwnerV1::Caller {
            return Err(DynamicInvocationFailureV1::InvalidCarrier);
        }
        carrier.owner = CarrierOwnerV1::Array(owner_identity);
        Ok(())
    }

    /// End a token only when called by the Array residence that adopted it.
    pub fn end_array_slot_v1(
        self,
        owner_identity: usize,
    ) -> Result<(), DynamicInvocationFailureV1> {
        if owner_identity == 0 {
            return Err(DynamicInvocationFailureV1::InvalidCarrier);
        }
        let payload = {
            let mut carriers = carriers().lock().expect("Dynamic carrier mutex poisoned");
            match carriers.get(&self.0) {
                Some(carrier) if carrier.owner == CarrierOwnerV1::Array(owner_identity) => {}
                _ => return Err(DynamicInvocationFailureV1::InvalidCarrier),
            }
            carriers
                .remove(&self.0)
                .map(|carrier| carrier.payload)
                .ok_or(DynamicInvocationFailureV1::InvalidCarrier)?
        };
        drop(payload);
        Ok(())
    }

    fn with_payload_v1<R>(
        &self,
        read: impl FnOnce(&CarrierPayloadV1) -> R,
    ) -> Result<R, DynamicInvocationFailureV1> {
        carriers()
            .lock()
            .expect("Dynamic carrier mutex poisoned")
            .get(&self.0)
            .filter(|carrier| carrier.owner == CarrierOwnerV1::Caller)
            .map(|carrier| read(&carrier.payload))
            .ok_or(DynamicInvocationFailureV1::InvalidCarrier)
    }

    fn snapshot_v1(&self) -> Result<CarrierPayloadV1, DynamicInvocationFailureV1> {
        self.with_payload_v1(Clone::clone)
    }
}

/// The exact scalar kinds admitted by decision 30. Distinct variants preserve
/// the language's Bool/integer distinction even when their bits coincide.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DynamicEqualityScalarV1 {
    Integer(i64),
    Bool(bool),
}

/// Runtime values accepted at an ordinary Dynamic invocation boundary.
///
/// A carrier is borrowed by the invocation and remains live for the caller to
/// forward or end. Provider functions receive only a private resolved view.
#[derive(Debug)]
pub enum DynamicInvocationValueV1 {
    Null,
    Integer(i64),
    Bool(bool),
    Object(Arc<dyn NyashBox>),
    Weak(Weak<dyn NyashBox>),
    Carrier(DynamicCarrierTokenV1),
}

#[derive(Debug, Clone)]
enum CarrierPayloadV1 {
    Null,
    Integer(i64),
    Bool(bool),
    Object(Arc<dyn NyashBox>),
    Weak(Weak<dyn NyashBox>),
}

impl DynamicInvocationValueV1 {
    fn resolve(self) -> Result<CarrierPayloadV1, DynamicInvocationFailureV1> {
        match self {
            Self::Null => Ok(CarrierPayloadV1::Null),
            Self::Integer(value) => Ok(CarrierPayloadV1::Integer(value)),
            Self::Bool(value) => Ok(CarrierPayloadV1::Bool(value)),
            Self::Object(value) => Ok(CarrierPayloadV1::Object(value)),
            Self::Weak(value) => Ok(CarrierPayloadV1::Weak(value)),
            Self::Carrier(token) => token.snapshot_v1(),
        }
    }
}

/// Publish the already evaluated result of the source-selected ArrayBox Get.
/// The narrow API keeps arbitrary carrier publication inside this owner.
pub fn publish_array_get_v1(
    value: Box<dyn NyashBox>,
) -> Result<DynamicCarrierTokenV1, DynamicInvocationFailureV1> {
    let immediate = if let Some(integer) = value.as_any().downcast_ref::<IntegerBox>() {
        DynamicInvocationValueV1::Integer(integer.value)
    } else if let Some(boolean) = value.as_any().downcast_ref::<BoolBox>() {
        DynamicInvocationValueV1::Bool(boolean.value)
    } else if value.as_any().is::<NullBox>() {
        DynamicInvocationValueV1::Null
    } else {
        return publish_carrier_v1(CarrierPayloadV1::Object(Arc::from(value)));
    };
    publish_immediate_v1(immediate)
}

/// Publish an owned Text value as an independent opaque carrier.
pub fn publish_string_v1(
    text: String,
) -> Result<DynamicCarrierTokenV1, DynamicInvocationFailureV1> {
    let value: Box<dyn NyashBox> = Box::new(StringBox::new(text));
    publish_carrier_v1(CarrierPayloadV1::Object(Arc::from(value)))
}

/// Publish a copied immediate, preserving its language kind.
pub fn publish_immediate_v1(
    value: DynamicInvocationValueV1,
) -> Result<DynamicCarrierTokenV1, DynamicInvocationFailureV1> {
    let payload = match value {
        DynamicInvocationValueV1::Null => CarrierPayloadV1::Null,
        DynamicInvocationValueV1::Integer(value) => CarrierPayloadV1::Integer(value),
        DynamicInvocationValueV1::Bool(value) => CarrierPayloadV1::Bool(value),
        _ => return Err(DynamicInvocationFailureV1::InvalidCarrier),
    };
    publish_carrier_v1(payload)
}

/// Publish the language `null` as an independent opaque carrier.
pub fn publish_null_v1() -> Result<DynamicCarrierTokenV1, DynamicInvocationFailureV1> {
    publish_carrier_v1(CarrierPayloadV1::Null)
}

type ProviderV1 = fn(
    &CarrierPayloadV1,
    &[CarrierPayloadV1],
) -> Result<CarrierPayloadV1, DynamicInvocationFailureV1>;
type RuntimeClassMatchV1 = fn(&dyn NyashBox) -> bool;

struct ProviderEntryV1 {
    matches_runtime_class: RuntimeClassMatchV1,
    selector: &'static str,
    arity: usize,
    invoke: ProviderV1,
}

fn is_string_box_v1(value: &dyn NyashBox) -> bool {
    value.as_any().is::<StringBox>()
}

/// Provider behavior is registered as immutable data. Selection uses only
/// the exact runtime class, source selector, and source arity.
static PROVIDERS_V1: &[ProviderEntryV1] = &[
    ProviderEntryV1 {
        matches_runtime_class: is_string_box_v1,
        selector: "length",
        arity: 0,
        invoke: string_length_v1,
    },
    ProviderEntryV1 {
        matches_runtime_class: is_string_box_v1,
        selector: "substring",
        arity: 2,
        invoke: string_substring_v1,
    },
];

/// A frozen provider selection. Its fields are private and execution consumes
/// the plan, so callers cannot replace the selected provider or invoke twice.
pub struct DynamicInvocationPlanV1 {
    provider: &'static ProviderEntryV1,
    receiver: CarrierPayloadV1,
    arguments: Box<[CarrierPayloadV1]>,
}

impl DynamicInvocationPlanV1 {
    pub fn execute_once_v1(self) -> Result<DynamicCarrierTokenV1, DynamicInvocationFailureV1> {
        let result = (self.provider.invoke)(&self.receiver, &self.arguments)?;
        publish_carrier_v1(result)
    }
}

/// Admit one exact source message against the runtime receiver class and
/// freeze the unique matching provider before any provider effect occurs.
pub fn plan_dynamic_invocation_v1(
    receiver: DynamicInvocationValueV1,
    selector: &str,
    arguments: Vec<DynamicInvocationValueV1>,
) -> Result<DynamicInvocationPlanV1, DynamicInvocationFailureV1> {
    let receiver = receiver.resolve()?;
    let runtime_object = match &receiver {
        CarrierPayloadV1::Object(value) => Some(value.as_ref()),
        CarrierPayloadV1::Weak(_) | CarrierPayloadV1::Null
        | CarrierPayloadV1::Integer(_) | CarrierPayloadV1::Bool(_) => None,
    };
    let provider = select_unique_provider_v1(PROVIDERS_V1.iter().filter(|entry| {
        runtime_object.is_some_and(|value| (entry.matches_runtime_class)(value))
            && entry.selector == selector
            && entry.arity == arguments.len()
    }))?;
    let arguments = arguments
        .into_iter()
        .map(DynamicInvocationValueV1::resolve)
        .collect::<Result<Vec<_>, _>>()?
        .into_boxed_slice();
    Ok(DynamicInvocationPlanV1 {
        provider,
        receiver,
        arguments,
    })
}

/// Both host and per-program tables require one exact match.
pub fn select_unique_provider_v1<T>(
    mut matches: impl Iterator<Item = T>,
) -> Result<T, DynamicInvocationFailureV1> {
    let provider = matches.next().ok_or(DynamicInvocationFailureV1::MissingProvider)?;
    if matches.next().is_some() {
        return Err(DynamicInvocationFailureV1::AmbiguousProvider);
    }
    Ok(provider)
}

static NEXT_CARRIER: AtomicU64 = AtomicU64::new(1);
static CARRIERS: OnceLock<Mutex<HashMap<NonZeroU64, PublishedCarrierV1>>> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CarrierOwnerV1 {
    Reserved,
    Caller,
    Array(usize),
}

struct PublishedCarrierV1 {
    payload: CarrierPayloadV1,
    owner: CarrierOwnerV1,
}

fn carriers() -> &'static Mutex<HashMap<NonZeroU64, PublishedCarrierV1>> {
    CARRIERS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// A private vacant result slot. The token cannot be read, transferred or
/// ended by a caller until Normal publication consumes this reservation.
pub struct DynamicCarrierReservationV1(Option<NonZeroU64>);

impl DynamicCarrierReservationV1 {
    pub fn reserve_v1() -> Result<Self, DynamicInvocationFailureV1> {
        let raw = NEXT_CARRIER
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
                current.checked_add(1).filter(|next| *next < CARRIER_TOKEN_BRAND)
            })
            .map_err(|_| DynamicInvocationFailureV1::CarrierSpaceExhausted)?;
        let token = NonZeroU64::new(CARRIER_TOKEN_BRAND | raw)
            .ok_or(DynamicInvocationFailureV1::CarrierSpaceExhausted)?;
        let mut table = carriers().lock().expect("Dynamic carrier mutex poisoned");
        table.try_reserve(1).map_err(|_| DynamicInvocationFailureV1::CarrierSpaceExhausted)?;
        match table.entry(token) {
            Entry::Vacant(entry) => {
                entry.insert(PublishedCarrierV1 {
                    payload: CarrierPayloadV1::Null,
                    owner: CarrierOwnerV1::Reserved,
                });
                Ok(Self(Some(token)))
            }
            Entry::Occupied(_) => Err(DynamicInvocationFailureV1::CarrierSpaceExhausted),
        }
    }

    fn publish(mut self, payload: CarrierPayloadV1) -> DynamicCarrierTokenV1 {
        let token = self.0.take().expect("affine Dynamic carrier reservation");
        let mut table = carriers().lock().expect("Dynamic carrier mutex poisoned");
        let slot = table.get_mut(&token).expect("reserved Dynamic carrier slot");
        assert_eq!(slot.owner, CarrierOwnerV1::Reserved);
        slot.payload = payload;
        slot.owner = CarrierOwnerV1::Caller;
        DynamicCarrierTokenV1(token)
    }

    pub fn publish_integer_v1(self, result: i64) -> DynamicCarrierTokenV1 {
        self.publish(CarrierPayloadV1::Integer(result))
    }
}

impl Drop for DynamicCarrierReservationV1 {
    fn drop(&mut self) {
        if let Some(token) = self.0.take() {
            let mut table = carriers().lock().expect("Dynamic carrier mutex poisoned");
            if table.get(&token).is_some_and(|slot| slot.owner == CarrierOwnerV1::Reserved) {
                table.remove(&token);
            }
        }
    }
}

fn publish_carrier_v1(
    payload: CarrierPayloadV1,
) -> Result<DynamicCarrierTokenV1, DynamicInvocationFailureV1> {
    Ok(DynamicCarrierReservationV1::reserve_v1()?.publish(payload))
}

fn string_length_v1(
    receiver: &CarrierPayloadV1,
    arguments: &[CarrierPayloadV1],
) -> Result<CarrierPayloadV1, DynamicInvocationFailureV1> {
    if !arguments.is_empty() {
        return Err(DynamicInvocationFailureV1::ArgumentTypeMismatch);
    }
    let CarrierPayloadV1::Object(receiver) = receiver else {
        return Err(DynamicInvocationFailureV1::ArgumentTypeMismatch);
    };
    let string = receiver
        .as_any()
        .downcast_ref::<StringBox>()
        .ok_or(DynamicInvocationFailureV1::ArgumentTypeMismatch)?;
    Ok(CarrierPayloadV1::Integer(
        string.value.chars().count() as i64
    ))
}

fn string_substring_v1(
    receiver: &CarrierPayloadV1,
    arguments: &[CarrierPayloadV1],
) -> Result<CarrierPayloadV1, DynamicInvocationFailureV1> {
    let [CarrierPayloadV1::Integer(start), CarrierPayloadV1::Integer(end)] = arguments else {
        return Err(DynamicInvocationFailureV1::ArgumentTypeMismatch);
    };
    let CarrierPayloadV1::Object(receiver) = receiver else {
        return Err(DynamicInvocationFailureV1::ArgumentTypeMismatch);
    };
    let string = receiver
        .as_any()
        .downcast_ref::<StringBox>()
        .ok_or(DynamicInvocationFailureV1::ArgumentTypeMismatch)?;
    let result = string_ops::substring(
        &string.value,
        *start,
        Some(*end),
        StringIndexMode::CodePoint,
    );
    Ok(CarrierPayloadV1::Object(Arc::new(StringBox::new(result))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_string_provider_plan_publishes_end_authorized_results() {
        let receiver = DynamicInvocationValueV1::Object(Arc::new(StringBox::new("猫🐾")));
        let length = plan_dynamic_invocation_v1(receiver, "length", vec![])
            .expect("StringBox.length/0 provider")
            .execute_once_v1()
            .expect("Dynamic carrier");
        let length_value = length.snapshot_v1().expect("live length carrier");
        assert!(matches!(length_value, CarrierPayloadV1::Integer(2)));

        let receiver = DynamicInvocationValueV1::Object(Arc::new(StringBox::new("猫🐾")));
        let substring = plan_dynamic_invocation_v1(
            receiver,
            "substring",
            vec![
                DynamicInvocationValueV1::Integer(0),
                DynamicInvocationValueV1::Integer(1),
            ],
        )
        .expect("StringBox.substring/2 provider")
        .execute_once_v1()
        .expect("Dynamic carrier");
        let CarrierPayloadV1::Object(value) =
            substring.snapshot_v1().expect("live substring carrier")
        else {
            panic!("substring publishes an owner-bearing Dynamic carrier");
        };
        assert_eq!(
            value.as_any().downcast_ref::<StringBox>().unwrap().value,
            "猫"
        );
        length.end_v1().expect("end trivial carrier");
        substring.end_v1().expect("end owner-bearing carrier");
    }

    #[test]
    fn missing_provider_and_repeated_end_are_terminal() {
        let receiver = DynamicInvocationValueV1::Object(Arc::new(StringBox::new("x")));
        assert!(matches!(
            plan_dynamic_invocation_v1(receiver, "substring", vec![]),
            Err(DynamicInvocationFailureV1::MissingProvider)
        ));

        let receiver = DynamicInvocationValueV1::Object(Arc::new(StringBox::new("x")));
        let carrier = plan_dynamic_invocation_v1(receiver, "length", vec![])
            .unwrap()
            .execute_once_v1()
            .unwrap();
        let raw = carrier.raw_v1();
        carrier.end_v1().unwrap();
        assert!(matches!(
            DynamicCarrierTokenV1::from_raw_v1(raw).unwrap().end_v1(),
            Err(DynamicInvocationFailureV1::InvalidCarrier)
        ));
    }
}
