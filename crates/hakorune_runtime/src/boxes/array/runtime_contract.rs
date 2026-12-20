use super::{ArrayBox, ArrayStorage};
use crate::runtime::exact_numeric_contract::validate_dynamic_integer;
use crate::typed_array_contract_spec::ArrayElementContractSpec;

/// Physical primitive-write rejection, retained before compatibility bool projection.
/// Allocation failure is not represented by the current storage substrate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArrayPrimitiveWriteError {
    InvalidIndex,
    UnsupportedStorage,
    ElementContract { reason: &'static str },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedArrayRuntimeContractError {
    StateConflict,
    ExistingElementMismatch { index: usize, reason: &'static str },
}

impl ArrayBox {
    /// Runtime claim/adoption: validates the existing contents before installation.
    pub fn claim_element_contract(
        &self,
        requested: ArrayElementContractSpec,
    ) -> Result<(), TypedArrayRuntimeContractError> {
        let mut payload = self.items.state.write();
        match payload.element_contract {
            Some(existing) if existing == requested => return Ok(()),
            Some(_) => return Err(TypedArrayRuntimeContractError::StateConflict),
            None => {}
        }
        audit_storage(&payload.storage, requested)?;
        payload.element_contract = Some(requested);
        Ok(())
    }

    pub(crate) fn validate_element_for_active_contract(
        &self,
        value: &dyn crate::box_trait::NyashBox,
    ) -> Result<(), &'static str> {
        let payload = self.items.state.read();
        validate_boxed_element(payload.element_contract, value)
    }

    #[cfg(test)]
    pub(crate) fn active_element_contract(&self) -> Option<ArrayElementContractSpec> {
        self.items.element_contract()
    }
}

fn audit_storage(
    storage: &ArrayStorage,
    requested: ArrayElementContractSpec,
) -> Result<(), TypedArrayRuntimeContractError> {
    let declared = requested.element.source_name();
    match storage {
        ArrayStorage::InlineI64(values) => audit_i64(values.iter().copied(), declared),
        ArrayStorage::Boxed(values) => {
            for (index, value) in values.iter().enumerate() {
                let Some(integer) = value.as_i64_fast() else {
                    return Err(TypedArrayRuntimeContractError::ExistingElementMismatch {
                        index,
                        reason: "runtime-type-mismatch",
                    });
                };
                validate_dynamic_integer(integer, declared).map_err(|reason| {
                    TypedArrayRuntimeContractError::ExistingElementMismatch { index, reason }
                })?;
            }
            Ok(())
        }
        ArrayStorage::Text(_)
        | ArrayStorage::InlineBool(_)
        | ArrayStorage::InlineF64(_)
        | ArrayStorage::InlineRecord(_)
        | ArrayStorage::OwnedSlots(_) => {
            Err(TypedArrayRuntimeContractError::ExistingElementMismatch {
                index: 0,
                reason: "runtime-type-mismatch",
            })
        }
    }
}

fn audit_i64(
    values: impl Iterator<Item = i64>,
    declared: &str,
) -> Result<(), TypedArrayRuntimeContractError> {
    for (index, value) in values.enumerate() {
        validate_dynamic_integer(value, declared).map_err(|reason| {
            TypedArrayRuntimeContractError::ExistingElementMismatch { index, reason }
        })?;
    }
    Ok(())
}

pub(super) fn validate_boxed_element(
    contract: Option<ArrayElementContractSpec>,
    value: &dyn crate::box_trait::NyashBox,
) -> Result<(), &'static str> {
    let Some(contract) = contract else {
        return Ok(());
    };
    let Some(integer) = value.as_i64_fast() else {
        return Err("runtime-type-mismatch");
    };
    validate_dynamic_integer(integer, contract.element.source_name())
}

pub(super) fn validate_i64_element(
    contract: Option<ArrayElementContractSpec>,
    value: i64,
) -> Result<(), &'static str> {
    let Some(contract) = contract else {
        return Ok(());
    };
    validate_dynamic_integer(value, contract.element.source_name())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::box_trait::{IntegerBox, NyashBox};
    use crate::boxes::array::{ArrayOwnedSlotDescriptor, ArrayOwnedSlotError};
    use crate::typed_array_contract_spec::{ArrayElementContractSpec, ExactArrayElementType};

    fn spec(element: ExactArrayElementType) -> ArrayElementContractSpec {
        ArrayElementContractSpec { element }
    }

    #[test]
    fn owned_slots_preserve_commit_identity_and_terminal_state() {
        let key = ArrayOwnedSlotDescriptor {
            identity: 1,
            profile: 1,
            type_id: 91,
            end_address: 2,
            nullable: true,
        };
        let foreign = ArrayOwnedSlotDescriptor { identity: 3, ..key };
        let array = ArrayBox::new();
        array.claim_owned_slots(key).unwrap();
        assert!(matches!(
            array.invoke_surface(super::super::ArrayMethodId::Length, vec![]),
            Err(super::super::ArraySurfaceInvokeError::OwnedSlotsRequireCheckedOperation)
        ));
        assert_eq!(array.append_owned_slot(key, -1), Ok(1));
        assert_eq!(array.append_owned_slot(key, 0), Ok(2));
        assert_eq!(
            array.append_owned_slot(foreign, -2),
            Err(ArrayOwnedSlotError::InvalidContract)
        );
        assert_eq!(
            array.append_owned_slot(key, -1),
            Err(ArrayOwnedSlotError::InvalidContract)
        );
        assert_eq!(
            array.append_owned_slot(key, 9),
            Err(ArrayOwnedSlotError::InvalidContract)
        );
        assert_eq!(array.borrow_owned_slot(key, 0), Ok(-1));
        assert_eq!(array.borrow_owned_slot(key, 1), Ok(0));
        assert_eq!(array.borrow_owned_slot(key, 2), Ok(0));
        assert_eq!(
            array.borrow_owned_slot(foreign, 2),
            Err(ArrayOwnedSlotError::InvalidContract)
        );
        assert_eq!(
            array.slot_append_i64_result(7),
            Err(ArrayPrimitiveWriteError::UnsupportedStorage)
        );
        assert!(!array.slot_store_box_raw(0, Box::new(IntegerBox::new(7))));
        assert!(!array.slot_insert_box_raw(0, Box::new(IntegerBox::new(7))));
        for idx in [-1, 0, 3] {
            assert_eq!(
                array.slot_insert_i64_result(idx, 7),
                Err(ArrayPrimitiveWriteError::UnsupportedStorage)
            );
        }
        assert!(!array.slot_reserve_capacity_raw(5));
        assert!(array
            .clear()
            .to_string_box()
            .value
            .contains("mutation-denied"));
        assert!(array
            .get_index_i64(0)
            .to_string_box()
            .value
            .contains("generic-access-denied"));
        assert_eq!(array.slot_load_i64_raw(0), None);
        assert!(array
            .claim_element_contract(spec(ExactArrayElementType::I64))
            .is_err());
        assert_eq!(array.detach_owned_slots_for_end(key), Ok(vec![-1, 0]));
        for operation in [
            array.borrow_owned_slot(key, 0).map(|_| ()),
            array.claim_owned_slots(key),
            array.append_owned_slot(key, -2).map(|_| ()),
        ] {
            assert_eq!(operation, Err(ArrayOwnedSlotError::InvalidContract));
        }
        array.finish_owned_slots_end(key).unwrap();
        assert_eq!(
            array.claim_owned_slots(key),
            Err(ArrayOwnedSlotError::InvalidContract)
        );
        assert_eq!(
            array.detach_owned_slots_for_end(key),
            Err(ArrayOwnedSlotError::InvalidContract)
        );
        assert_eq!(
            array.finish_owned_slots_end(key),
            Err(ArrayOwnedSlotError::InvalidContract)
        );
    }

    #[test]
    fn adopts_only_after_a_complete_existing_element_audit() {
        let array = ArrayBox::new_with_elements(vec![
            Box::new(IntegerBox::new(0)),
            Box::new(IntegerBox::new(255)),
        ]);
        assert_eq!(
            array.claim_element_contract(spec(ExactArrayElementType::U8)),
            Ok(())
        );
        assert_eq!(
            array.active_element_contract(),
            Some(spec(ExactArrayElementType::U8))
        );

        let invalid = ArrayBox::new_with_elements(vec![
            Box::new(IntegerBox::new(0)),
            Box::new(IntegerBox::new(256)),
        ]);
        assert_eq!(
            invalid.claim_element_contract(spec(ExactArrayElementType::U8)),
            Err(TypedArrayRuntimeContractError::ExistingElementMismatch {
                index: 1,
                reason: "out-of-range",
            })
        );
        assert_eq!(invalid.active_element_contract(), None);
    }

    #[test]
    fn same_claim_is_idempotent_and_different_claim_conflicts() {
        let array = ArrayBox::new();
        let u8_spec = spec(ExactArrayElementType::U8);
        assert_eq!(array.claim_element_contract(u8_spec), Ok(()));
        assert_eq!(array.claim_element_contract(u8_spec), Ok(()));
        assert_eq!(
            array.claim_element_contract(spec(ExactArrayElementType::U16)),
            Err(TypedArrayRuntimeContractError::StateConflict)
        );
    }

    #[test]
    fn share_preserves_identity_while_clone_and_slice_copy_contract_to_fresh_state() {
        let array = ArrayBox::new_with_elements(vec![Box::new(IntegerBox::new(7))]);
        let u8_spec = spec(ExactArrayElementType::U8);
        array.claim_element_contract(u8_spec).unwrap();

        let shared = array.share_box();
        let shared = shared.as_any().downcast_ref::<ArrayBox>().unwrap();
        assert_eq!(array.state_identity(), shared.state_identity());
        assert_eq!(shared.active_element_contract(), Some(u8_spec));

        let cloned = array.clone();
        assert_ne!(array.state_identity(), cloned.state_identity());
        assert_eq!(cloned.active_element_contract(), Some(u8_spec));

        let sliced = array.slice(Box::new(IntegerBox::new(0)), Box::new(IntegerBox::new(1)));
        let sliced = sliced.as_any().downcast_ref::<ArrayBox>().unwrap();
        assert_ne!(array.state_identity(), sliced.state_identity());
        assert_eq!(sliced.active_element_contract(), Some(u8_spec));
    }

    #[test]
    fn contracted_raw_mutations_check_before_commit() {
        let array = ArrayBox::new();
        array
            .claim_element_contract(spec(ExactArrayElementType::U8))
            .unwrap();

        assert_eq!(array.slot_append_box_raw(Box::new(IntegerBox::new(255))), 1);
        assert_eq!(
            array.slot_append_box_raw(Box::new(IntegerBox::new(256))),
            -1
        );
        assert_eq!(array.len(), 1);

        assert!(!array.slot_store_i64_raw(0, 256));
        assert!(!array.slot_insert_box_raw(0, Box::new(IntegerBox::new(-1))));
        assert_eq!(array.slot_rmw_add1_i64_raw(0), None);
        assert_eq!(array.slot_load_i64_raw(0), Some(255));
        check_insert_shifts_the_suffix_and_preserves_rejected_state();
    }

    fn check_insert_shifts_the_suffix_and_preserves_rejected_state() {
        let array = ArrayBox::new();
        let contract = spec(ExactArrayElementType::U8);
        array.claim_element_contract(contract).unwrap();
        for (index, value, expected) in [
            (0, 10, &[10][..]),
            (0, 5, &[5, 10][..]),
            (1, 7, &[5, 7, 10][..]),
            (3, 12, &[5, 7, 10, 12][..]),
        ] {
            assert_eq!(array.slot_insert_i64_result(index, value), Ok(()));
            assert_eq!(array.len(), expected.len());
            for (index, value) in expected.iter().enumerate() {
                assert_eq!(array.slot_load_i64_raw(index as i64), Some(*value));
            }
        }
        for (index, value, error) in [
            (-1, 7, ArrayPrimitiveWriteError::InvalidIndex),
            (5, 7, ArrayPrimitiveWriteError::InvalidIndex),
            (2, 256, ArrayPrimitiveWriteError::ElementContract { reason: "out-of-range" }),
        ] {
            assert_eq!(array.slot_insert_i64_result(index, value), Err(error));
            assert_eq!(array.active_element_contract(), Some(contract));
            assert_eq!(array.len(), 4);
            assert_eq!(
                (0..4).map(|index| array.slot_load_i64_raw(index)).collect::<Vec<_>>(),
                [Some(5), Some(7), Some(10), Some(12)]
            );
        }
    }
}
