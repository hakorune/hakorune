use super::super::super::runtime_contract::{
    validate_boxed_element, validate_i64_element, ArrayPrimitiveWriteError,
};
use super::super::super::{ArrayBox, ArrayStorage, ArrayTextCell};
use crate::box_trait::{IntegerBox, NyashBox, StringBox};

enum InsertValue {
    Integer(i64),
    Boxed(Box<dyn NyashBox>),
}

impl ArrayBox {
    /// Insert a value at a visible ArrayBox index.
    pub fn insert(&self, index: Box<dyn NyashBox>, value: Box<dyn NyashBox>) -> Box<dyn NyashBox> {
        if let Some(idx_box) = index.as_any().downcast_ref::<IntegerBox>() {
            self.insert_index_i64(idx_box.value, value)
        } else {
            Box::new(StringBox::new("Error: insert() requires integer index"))
        }
    }

    /// Insert a value at an i64 index.
    pub fn insert_index_i64(&self, idx: i64, value: Box<dyn NyashBox>) -> Box<dyn NyashBox> {
        if self.slot_insert_box_raw(idx, value) {
            Box::new(StringBox::new("ok"))
        } else if Self::oob_strict_enabled() {
            Box::new(StringBox::new("[oob/array/insert] index out of bounds"))
        } else {
            Box::new(StringBox::new("Error: index out of bounds"))
        }
    }

    /// Raw insert helper for substrate/plugin routes.
    /// Visible `insert()` semantics stay above this seam.
    pub fn slot_insert_box_raw(&self, idx: i64, value: Box<dyn NyashBox>) -> bool {
        let result = self.insert_result(idx, InsertValue::Boxed(value));
        if result == Err(ArrayPrimitiveWriteError::InvalidIndex) && Self::oob_strict_enabled() {
            crate::runtime::observe::mark_oob();
        }
        result.is_ok()
    }

    /// Validate and insert under one state lock. The value is an integer payload.
    pub fn slot_insert_i64_result(
        &self,
        idx: i64,
        value: i64,
    ) -> Result<(), ArrayPrimitiveWriteError> {
        self.insert_result(idx, InsertValue::Integer(value))
    }

    fn insert_result(&self, idx: i64, value: InsertValue) -> Result<(), ArrayPrimitiveWriteError> {
        let mut state = self.items.state.write();
        let (index, checked) = match value {
            InsertValue::Integer(_) => (usize::try_from(idx).ok(), true),
            // Keep the legacy conversion on targets with a narrower usize.
            InsertValue::Boxed(_) => ((idx >= 0).then_some(idx as usize), false),
        };
        let idx = index.filter(|&idx| idx <= state.storage.len());
        // Checked calls reject an unsupported residence even with a bad index.
        // The legacy boxed entry still observes bounds before storage rejection.
        if matches!(
            &state.storage,
            ArrayStorage::InlineRecord(_) | ArrayStorage::OwnedSlots(_)
        ) && (idx.is_some() || checked)
        {
            return Err(ArrayPrimitiveWriteError::UnsupportedStorage);
        }
        let idx = idx.ok_or(ArrayPrimitiveWriteError::InvalidIndex)?;
        match &value {
            InsertValue::Integer(value) => validate_i64_element(state.element_contract, *value),
            InsertValue::Boxed(value) => validate_boxed_element(state.element_contract, value.as_ref()),
        }
        .map_err(|reason| ArrayPrimitiveWriteError::ElementContract { reason })?;
        let mut items = &mut state.storage;

        if let InsertValue::Boxed(value) = &value {
            if let Some(text_value) = value.as_str_fast() {
                if let ArrayStorage::Text(values) = &mut *items {
                    values.insert(idx, ArrayTextCell::from(text_value.to_owned()));
                    return Ok(());
                }
            }
        }

        let integer = match &value {
            InsertValue::Integer(value) => Some(*value),
            InsertValue::Boxed(value) => value.as_i64_fast(),
        };
        if let Some(int_value) = integer {
            if let Some(values) = Self::ensure_inline_i64(&mut items) {
                values.insert(idx, int_value);
                return Ok(());
            }
        }

        let value = match value {
            InsertValue::Integer(value) => Box::new(IntegerBox::new(value)),
            InsertValue::Boxed(value) => value,
        };
        if let Some(bool_value) = value.as_bool_fast() {
            if let Some(values) = Self::ensure_inline_bool(&mut items) {
                values.insert(idx, bool_value);
                return Ok(());
            }
        }

        if let Some(float_value) = value.as_f64_fast() {
            if let Some(values) = Self::ensure_inline_f64(&mut items) {
                values.insert(idx, float_value);
                return Ok(());
            }
        }

        let boxed = Self::ensure_boxed(&mut items);
        boxed.insert(idx, value);
        Ok(())
    }
}
