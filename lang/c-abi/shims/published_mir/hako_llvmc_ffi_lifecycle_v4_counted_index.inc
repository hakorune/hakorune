static int lv4_counted_class(const hako_lv4_value* value, uint32_t object, int nullable, hako_counted_target target) {
  return value && value->kind == LV4_COUNTED && value->counted_target == target &&
      (target != HAKO_COUNTED_OBJECT || value->object_id == object) &&
      value->counted_nullable == nullable;
}

static int lv4_counted_mark(hako_lv4_function_index* fn, hako_lv4_value* value,
    uint32_t object, int nullable, hako_counted_target target) {
  if (value->kind == LV4_COUNTED) return lv4_counted_class(value, object, nullable, target);
  if ((value->kind != LV4_HANDLE && !(target == HAKO_COUNTED_MAP && value->kind == LV4_SLOT_BORROW)) ||
      fn->block_count + (size_t)(value - fn->values) > INT_MAX) return 0;
  value->kind = LV4_COUNTED;
  value->origin = (int)(fn->block_count + (size_t)(value - fn->values));
  value->counted_target = target;
  value->object_id_set = target == HAKO_COUNTED_OBJECT;
  value->object_id = object;
  value->counted_nullable = nullable;
  return 1;
}

/* An independent lease is created by Retain and moved by Phi. Ordinary
 * handle-kind unification runs first; it gives these slots no alias identity. */
static int lv4_counted_index(const hako_lv4_input* in, hako_lv4_function_index* fn) {
  for (size_t i = 0; i < fn->value_count; i++) {
    hako_lv4_value* value = &fn->values[i];
    if (!lv4_is(value->instruction, "op", "invoke_normal_result") || value->origin < 0) continue;
    yyjson_val* op = yyjson_obj_get(lv4_term(lv4_block_at(fn, (size_t)value->origin)), "operation");
    hako_counted_target target = hako_physical_counted_map_new(op) ? HAKO_COUNTED_MAP :
        hako_physical_counted_array_new(op) ? HAKO_COUNTED_ARRAY : HAKO_COUNTED_OBJECT;
    if (target == HAKO_COUNTED_OBJECT) continue;
    int origin = value->origin;
    if (!lv4_counted_mark(fn, value, 0, 0, target)) return 0;
    value->origin = origin;
    fn->has_counted = 1;
  }
  for (size_t i = 0; i < fn->block_count; i++) {
    yyjson_val* block = fn->blocks[i].block;
    yyjson_val* op = yyjson_obj_get(lv4_term(block), "operation");
    if (!hako_physical_counted_kind(yyjson_get_str(yyjson_obj_get(op, "kind")))) continue;
    fn->has_counted = 1;
    hako_counted_target target = hako_physical_counted_target(op);
    uint32_t object = lv4_u(op, "object_id");
    if (target == HAKO_COUNTED_MAP) {
      if (!in->counted_map) return 0;
    } else if (target == HAKO_COUNTED_ARRAY) {
      if (!in->counted_array) return 0;
    } else {
      yyjson_val* layout = lv4_layout(in, object);
      yyjson_val* placement = yyjson_obj_get(layout, "placement");
      if (!in->direct || in->dispatch || !placement || !hako_physical_direct_layout(layout) ||
          yyjson_arr_size(yyjson_obj_get(placement, "end")) != 1) return 0;
    }
    if (!(lv4_is(fn->function, "role", "root_i64") || hako_physical_unit_root(fn->function) ||
          lv4_is(fn->function, "role", "ordinary_i64") ||
          lv4_is(fn->function, "role", "ordinary_bool") || lv4_is(fn->function, "role", "ordinary_unit"))) return 0;
    if (lv4_is(op, "kind", "counted_box_retain")) {
      hako_lv4_value* value = lv4_index_value(fn, lv4_u(op, "value"));
      if (!value || !lv4_is(value->instruction, "op", "copy") ||
          !lv4_counted_mark(fn, value, object, yyjson_is_true(yyjson_obj_get(op, "nullable")), target)) return 0;
    }
  }
  if (!fn->has_counted) return 1;
  int changed;
  do {
    changed = 0;
    for (size_t i = 0; i < fn->value_count; i++) {
      hako_lv4_value* dest = &fn->values[i];
      if (dest->kind == LV4_COUNTED || !lv4_is(dest->instruction, "op", "phi")) continue;
      yyjson_val* inputs = yyjson_obj_get(dest->instruction, "inputs");
      for (size_t j = 0; j < yyjson_arr_size(inputs); j++) {
        hako_lv4_value* from = lv4_index_value(fn, lv4_u(yyjson_arr_get(inputs, j), "value"));
        if (!from || from->kind != LV4_COUNTED) continue;
        if (!lv4_counted_mark(fn, dest, from->object_id, from->counted_nullable, from->counted_target)) return 0;
        changed = 1;
        break;
      }
    }
  } while (changed);
  /* Birth binding may have resolved structural aliases before kind closure. */
  for (size_t i = 0; i < fn->value_count; i++) fn->values[i].alias_state = 0;
  return 1;
}

/* A write whose element is not Text: its Array ends by its handle. */
static int lv4_array_value_write(yyjson_val* op) {
  return lv4_is(op, "representation", "i64") || lv4_is(op, "representation", "dynamic") ||
      lv4_is(op, "representation", "bool") || lv4_is(op, "representation", "null") ||
      lv4_is(op, "representation", "f64");
}

/* A Bool, Float or null element is exactly the value its representation names;
 * none may reach an integer write. */
static int lv4_array_scalar_element(yyjson_val* op, const hako_lv4_value* value) {
  if (!value) return 0;
  if (lv4_is(op, "representation", "bool")) return value->kind == LV4_BOOL;
  if (lv4_is(op, "representation", "f64")) return value->kind == LV4_F64;
  if (lv4_is(op, "representation", "null")) return lv4_is(value->instruction, "op", "const_null");
  return lv4_is(op, "representation", "i64") && value->kind == LV4_I64;
}

/* All usable direct Array references are acquisitions or moved PHI slots.
 * Assign a conservative End to each allocation over every possible writer.
 * The indexed flow separately proves which share is live on each edge. */
static int lv4_counted_array_ends(hako_lv4_function_index* fn) {
  for (size_t bi = 0; bi < fn->block_count; bi++) {
    yyjson_val* op = yyjson_obj_get(lv4_term(fn->blocks[bi].block), "operation");
    /* A child slot operation names its holder's End, through any share. */
    if ((!lv4_is(op, "kind", "array_owned_claim") && !lv4_is(op, "kind", "array_owned_append")) ||
        hako_physical_counted_target(op) != HAKO_COUNTED_ARRAY) continue;
    hako_lv4_value* array = lv4_index_value(fn, lv4_u(op, "array"));
    if (!lv4_counted_class(array, 0, 0, HAKO_COUNTED_ARRAY)) return 0;
    array->array_end = LV4_ARRAY_END_NESTED;
  }
  for (size_t bi = 0; bi < fn->block_count; bi++) {
    yyjson_val* op = yyjson_obj_get(lv4_term(fn->blocks[bi].block), "operation");
    int indexed = lv4_is(op, "kind", "array_indexed_write");
    if (!indexed && !lv4_is(op, "kind", "array_append")) continue;
    hako_lv4_value* array = lv4_index_value(fn, lv4_u(op, "array"));
    if (!lv4_counted_class(array, 0, 0, HAKO_COUNTED_ARRAY)) continue;
    if (array->array_end == LV4_ARRAY_END_NESTED) return 0;
    lv4_array_end end;
    if (hako_physical_array_text_write(op)) end = LV4_ARRAY_END_TEXT;
    else if (indexed || lv4_array_value_write(op))
      end = LV4_ARRAY_END_MIXED;
    else return 0;
    if (array->array_end < end) array->array_end = end;
  }
  int changed;
  do {
    changed = 0;
    for (size_t i = 0; i < fn->value_count; i++) {
      hako_lv4_value* value = &fn->values[i];
      if (!lv4_counted_class(value, 0, 0, HAKO_COUNTED_ARRAY)) continue;
      yyjson_val* ins = value->instruction;
      if (lv4_is(ins, "op", "invoke_normal_result")) {
        if (value->origin < 0 || (size_t)value->origin >= fn->block_count) return 0;
        yyjson_val* born = lv4_block_at(fn, (size_t)value->origin);
        lv4_index_block(fn, lv4_u(born, "id"))->array_end = value->array_end;
        continue;
      }
      int copy = lv4_is(ins, "op", "copy");
      if (!copy && !lv4_is(ins, "op", "phi")) return 0;
      yyjson_val* inputs = yyjson_obj_get(ins, "inputs");
      size_t count = copy ? 1 : yyjson_arr_size(inputs);
      if (!count) return 0;
      for (size_t j = 0; j < count; j++) {
        uint32_t id = copy ? lv4_u(ins, "src") : lv4_u(yyjson_arr_get(inputs, j), "value");
        hako_lv4_value* source = lv4_index_value(fn, id);
        if (!lv4_counted_class(source, 0, 0, HAKO_COUNTED_ARRAY)) return 0;
        if (source->array_end < value->array_end) {
          source->array_end = value->array_end;
          changed = 1;
        }
      }
    }
  } while (changed);
  return 1;
}
