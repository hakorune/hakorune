use super::super::super::runtime_contract::ArrayPrimitiveWriteError;
use super::super::super::{ArrayBox, ArrayStatePayload, ArrayStorage, ArrayTextCell};
use crate::box_trait::{BoolBox, IntegerBox, NyashBox};
use crate::boxes::FloatBox;

impl ArrayBox {

    /// インデックス(i64)で要素を設定し、成功可否を返す（FFI/Kernel hot path 用）
    pub fn try_set_index_i64(&self, idx: i64, value: Box<dyn NyashBox>) -> bool {
        self.slot_store_box_raw(idx, value)
    }

    /// Raw store helper for substrate/plugin routes.
    /// Keeps the current append-at-end and OOB policy while visible `set()` stays above this seam.
    pub fn slot_store_box_raw(&self, idx: i64, value: Box<dyn NyashBox>) -> bool {
        self.slot_store_box_result(idx, value).is_ok()
    }

    /// The same store with the refusal reason; nothing changes on an error.
    pub fn slot_store_box_result(
        &self,
        idx: i64,
        value: Box<dyn NyashBox>,
    ) -> Result<(), ArrayPrimitiveWriteError> {
        if idx < 0 {
            if Self::oob_strict_enabled() {
                crate::runtime::observe::mark_oob();
            }
            return Err(ArrayPrimitiveWriteError::InvalidIndex);
        }
        let idx = idx as usize;
        let mut state = self.items.state.write();
        if matches!(
            &state.storage,
            ArrayStorage::InlineRecord(_) | ArrayStorage::OwnedSlots(_)
        ) {
            return Err(ArrayPrimitiveWriteError::UnsupportedStorage);
        }
        if idx > state.storage.len() {
            return Err(ArrayPrimitiveWriteError::InvalidIndex);
        }
        super::super::runtime_contract::validate_boxed_element(
            state.element_contract,
            value.as_ref(),
        )
        .map_err(|reason| ArrayPrimitiveWriteError::ElementContract { reason })?;
        let mut items = &mut state.storage;
        if let Some(text_value) = value.as_str_fast() {
            if let ArrayStorage::Text(values) = &mut *items {
                let text_value = text_value.to_owned();
                if idx < values.len() {
                    values[idx] = ArrayTextCell::from(text_value);
                    return Ok(());
                } else if idx == values.len() {
                    values.push(ArrayTextCell::from(text_value));
                    return Ok(());
                } else {
                    if Self::oob_strict_enabled() {
                        crate::runtime::observe::mark_oob();
                    }
                    return Err(ArrayPrimitiveWriteError::InvalidIndex);
                }
            }
        }
        if let Some(bool_value) = value.as_bool_fast() {
            if let Some(values) = Self::ensure_inline_bool(&mut items) {
                if idx < values.len() {
                    values[idx] = bool_value;
                    return Ok(());
                } else if idx == values.len() {
                    values.push(bool_value);
                    return Ok(());
                } else {
                    if Self::oob_strict_enabled() {
                        crate::runtime::observe::mark_oob();
                    }
                    return Err(ArrayPrimitiveWriteError::InvalidIndex);
                }
            }
        }
        if let Some(float_value) = value.as_f64_fast() {
            if let Some(values) = Self::ensure_inline_f64(&mut items) {
                if idx < values.len() {
                    values[idx] = float_value;
                    return Ok(());
                } else if idx == values.len() {
                    values.push(float_value);
                    return Ok(());
                } else {
                    if Self::oob_strict_enabled() {
                        crate::runtime::observe::mark_oob();
                    }
                    return Err(ArrayPrimitiveWriteError::InvalidIndex);
                }
            }
        }
        let boxed = Self::ensure_boxed(&mut items);
        if idx < boxed.len() {
            boxed[idx] = value;
            Ok(())
        } else if idx == boxed.len() {
            // Pragmatic semantics: allow set at exact end to append
            boxed.push(value);
            Ok(())
        } else {
            if Self::oob_strict_enabled() {
                crate::runtime::observe::mark_oob();
            }
            Err(ArrayPrimitiveWriteError::InvalidIndex)
        }
    }

    /// Raw integer store helper for substrate/plugin routes.
    /// Keeps the current append-at-end / rebox policy while visible `set()` stays above this seam.
    #[inline(always)]
    pub fn slot_store_i64_raw(&self, idx: i64, value: i64) -> bool {
        self.slot_store_i64_result(idx, value).is_ok()
    }

    /// Check and mutation share one state lock. Only the raw wrapper erases errors.
    #[inline(always)]
    pub fn slot_store_i64_result(
        &self,
        idx: i64,
        value: i64,
    ) -> Result<(), ArrayPrimitiveWriteError> {
        if idx < 0 {
            if Self::oob_strict_enabled() {
                crate::runtime::observe::mark_oob();
            }
            return Err(ArrayPrimitiveWriteError::InvalidIndex);
        }
        let idx = idx as usize;
        let mut state = self.items.state.write();
        Self::store_i64_locked(&mut state, idx, value)
    }

    /// Append and return the committed length while holding the same state lock.
    pub fn slot_append_i64_result(&self, value: i64) -> Result<usize, ArrayPrimitiveWriteError> {
        let mut state = self.items.state.write();
        let idx = state.storage.len();
        Self::store_i64_locked(&mut state, idx, value)?;
        Ok(state.storage.len())
    }

    /// Kernel compatibility projection: committed length, or zero on rejection.
    #[inline(always)]
    pub fn slot_append_i64_raw(&self, value: i64) -> i64 {
        self.slot_append_i64_result(value)
            .map_or(0, |len| len as i64)
    }

    fn store_i64_locked(
        state: &mut ArrayStatePayload,
        idx: usize,
        value: i64,
    ) -> Result<(), ArrayPrimitiveWriteError> {
        if idx > state.storage.len() {
            return Err(ArrayPrimitiveWriteError::InvalidIndex);
        }
        if matches!(
            &state.storage,
            ArrayStorage::InlineRecord(_) | ArrayStorage::OwnedSlots(_)
        ) {
            return Err(ArrayPrimitiveWriteError::UnsupportedStorage);
        }
        super::super::runtime_contract::validate_i64_element(state.element_contract, value)
            .map_err(|reason| ArrayPrimitiveWriteError::ElementContract { reason })?;
        let mut items = &mut state.storage;
        if let Some(values) = Self::ensure_inline_i64(&mut items) {
            if idx < values.len() {
                values[idx] = value;
                Ok(())
            } else if idx == values.len() {
                values.push(value);
                Ok(())
            } else {
                if Self::oob_strict_enabled() {
                    crate::runtime::observe::mark_oob();
                }
                Err(ArrayPrimitiveWriteError::InvalidIndex)
            }
        } else {
            let boxed = Self::ensure_boxed(&mut items);
            if idx < boxed.len() {
                if let Some(slot) = boxed[idx].i64_slot_mut() {
                    *slot = value;
                } else {
                    boxed[idx] = Box::new(IntegerBox::new(value));
                }
                Ok(())
            } else if idx == boxed.len() {
                boxed.push(Box::new(IntegerBox::new(value)));
                Ok(())
            } else {
                if Self::oob_strict_enabled() {
                    crate::runtime::observe::mark_oob();
                }
                Err(ArrayPrimitiveWriteError::InvalidIndex)
            }
        }
    }

    /// Raw boolean store helper for substrate/plugin routes.
    #[inline(always)]
    pub fn slot_store_bool_raw(&self, idx: i64, value: bool) -> bool {
        self.slot_store_bool_result(idx, value).is_ok()
    }

    /// Check and mutation share one state lock. Only the raw wrapper erases errors.
    #[inline(always)]
    pub(crate) fn slot_store_bool_result(
        &self,
        idx: i64,
        value: bool,
    ) -> Result<(), ArrayPrimitiveWriteError> {
        if idx < 0 {
            if Self::oob_strict_enabled() {
                crate::runtime::observe::mark_oob();
            }
            return Err(ArrayPrimitiveWriteError::InvalidIndex);
        }
        let idx = idx as usize;
        let mut state = self.items.state.write();
        Self::store_bool_locked(&mut state, idx, value)
    }

    /// Append and return the committed length while holding the same state lock.
    pub fn slot_append_bool_result(&self, value: bool) -> Result<usize, ArrayPrimitiveWriteError> {
        let mut state = self.items.state.write();
        let idx = state.storage.len();
        Self::store_bool_locked(&mut state, idx, value)?;
        Ok(state.storage.len())
    }

    /// Kernel compatibility projection: committed length, or zero on rejection.
    #[inline(always)]
    pub fn slot_append_bool_raw(&self, value: bool) -> i64 {
        self.slot_append_bool_result(value)
            .map_or(0, |len| len as i64)
    }

    fn store_bool_locked(
        state: &mut ArrayStatePayload,
        idx: usize,
        value: bool,
    ) -> Result<(), ArrayPrimitiveWriteError> {
        if idx > state.storage.len() {
            return Err(ArrayPrimitiveWriteError::InvalidIndex);
        }
        if matches!(
            &state.storage,
            ArrayStorage::InlineRecord(_) | ArrayStorage::OwnedSlots(_)
        ) {
            return Err(ArrayPrimitiveWriteError::UnsupportedStorage);
        }
        if state.element_contract.is_some() {
            return Err(ArrayPrimitiveWriteError::ElementContract {
                reason: "runtime-type-mismatch",
            });
        }
        let mut items = &mut state.storage;
        if let Some(values) = Self::ensure_inline_bool(&mut items) {
            if idx < values.len() {
                values[idx] = value;
                Ok(())
            } else if idx == values.len() {
                values.push(value);
                Ok(())
            } else {
                if Self::oob_strict_enabled() {
                    crate::runtime::observe::mark_oob();
                }
                Err(ArrayPrimitiveWriteError::InvalidIndex)
            }
        } else {
            let boxed = Self::ensure_boxed(&mut items);
            if idx < boxed.len() {
                boxed[idx] = Box::new(BoolBox::new(value));
                Ok(())
            } else if idx == boxed.len() {
                boxed.push(Box::new(BoolBox::new(value)));
                Ok(())
            } else {
                if Self::oob_strict_enabled() {
                    crate::runtime::observe::mark_oob();
                }
                Err(ArrayPrimitiveWriteError::InvalidIndex)
            }
        }
    }

    /// Raw float store helper for substrate/plugin routes.
    #[inline(always)]
    pub fn slot_store_f64_raw(&self, idx: i64, value: f64) -> bool {
        self.slot_store_f64_result(idx, value).is_ok()
    }

    /// Check and mutation share one state lock. Only the raw wrapper erases errors.
    #[inline(always)]
    pub(crate) fn slot_store_f64_result(
        &self,
        idx: i64,
        value: f64,
    ) -> Result<(), ArrayPrimitiveWriteError> {
        if idx < 0 {
            if Self::oob_strict_enabled() {
                crate::runtime::observe::mark_oob();
            }
            return Err(ArrayPrimitiveWriteError::InvalidIndex);
        }
        let idx = idx as usize;
        let mut state = self.items.state.write();
        Self::store_f64_locked(&mut state, idx, value)
    }

    /// Append and return the committed length while holding the same state lock.
    pub fn slot_append_f64_result(&self, value: f64) -> Result<usize, ArrayPrimitiveWriteError> {
        let mut state = self.items.state.write();
        let idx = state.storage.len();
        Self::store_f64_locked(&mut state, idx, value)?;
        Ok(state.storage.len())
    }

    /// Kernel compatibility projection: committed length, or zero on rejection.
    #[inline(always)]
    pub fn slot_append_f64_raw(&self, value: f64) -> i64 {
        self.slot_append_f64_result(value)
            .map_or(0, |len| len as i64)
    }

    fn store_f64_locked(
        state: &mut ArrayStatePayload,
        idx: usize,
        value: f64,
    ) -> Result<(), ArrayPrimitiveWriteError> {
        if idx > state.storage.len() {
            return Err(ArrayPrimitiveWriteError::InvalidIndex);
        }
        if matches!(
            &state.storage,
            ArrayStorage::InlineRecord(_) | ArrayStorage::OwnedSlots(_)
        ) {
            return Err(ArrayPrimitiveWriteError::UnsupportedStorage);
        }
        if state.element_contract.is_some() {
            return Err(ArrayPrimitiveWriteError::ElementContract {
                reason: "runtime-type-mismatch",
            });
        }
        let mut items = &mut state.storage;
        if let Some(values) = Self::ensure_inline_f64(&mut items) {
            if idx < values.len() {
                values[idx] = value;
                Ok(())
            } else if idx == values.len() {
                values.push(value);
                Ok(())
            } else {
                if Self::oob_strict_enabled() {
                    crate::runtime::observe::mark_oob();
                }
                Err(ArrayPrimitiveWriteError::InvalidIndex)
            }
        } else {
            let boxed = Self::ensure_boxed(&mut items);
            if idx < boxed.len() {
                boxed[idx] = Box::new(FloatBox::new(value));
                Ok(())
            } else if idx == boxed.len() {
                boxed.push(Box::new(FloatBox::new(value)));
                Ok(())
            } else {
                if Self::oob_strict_enabled() {
                    crate::runtime::observe::mark_oob();
                }
                Err(ArrayPrimitiveWriteError::InvalidIndex)
            }
        }
    }

    /// Raw integer read-modify-write helper for substrate/plugin routes.
    /// Returns the updated value when the slot exists and can be treated as `i64`.
    #[inline(always)]
    pub fn slot_rmw_add1_i64_raw(&self, idx: i64) -> Option<i64> {
        if idx < 0 {
            if Self::oob_strict_enabled() {
                crate::runtime::observe::mark_oob();
            }
            return None;
        }
        let idx = idx as usize;
        let mut state = self.items.state.write();
        if matches!(
            &state.storage,
            ArrayStorage::InlineRecord(_) | ArrayStorage::OwnedSlots(_)
        ) {
            return None;
        }
        let contract = state.element_contract;
        let mut items = &mut state.storage;
        if let Some(values) = Self::ensure_inline_i64(&mut items) {
            let slot = values.get_mut(idx)?;
            let next = slot.checked_add(1)?;
            super::super::runtime_contract::validate_i64_element(contract, next).ok()?;
            *slot = next;
            return Some(*slot);
        }
        let boxed = Self::ensure_boxed(&mut items);
        let item = boxed.get_mut(idx)?;
        if let Some(slot) = item.i64_slot_mut() {
            let next = slot.checked_add(1)?;
            super::super::runtime_contract::validate_i64_element(contract, next).ok()?;
            *slot = next;
            return Some(*slot);
        }
        let next = item.as_i64_fast()?.checked_add(1)?;
        super::super::runtime_contract::validate_i64_element(contract, next).ok()?;
        *item = Box::new(IntegerBox::new(next));
        Some(next)
    }
}
