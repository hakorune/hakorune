static int lv4_counted_class(const hako_lv4_value* value, uint32_t object, int nullable, int map) {
  return value && value->kind == LV4_COUNTED && value->counted_map == map &&
      (map || value->object_id == object) &&
      value->counted_nullable == nullable;
}

static int lv4_counted_mark(hako_lv4_function_index* fn, hako_lv4_value* value,
    uint32_t object, int nullable, int map) {
  if (value->kind == LV4_COUNTED) return lv4_counted_class(value, object, nullable, map);
  if ((value->kind != LV4_HANDLE && !(map && value->kind == LV4_SLOT_BORROW)) ||
      fn->block_count + (size_t)(value - fn->values) > INT_MAX) return 0;
  value->kind = LV4_COUNTED;
  value->origin = (int)(fn->block_count + (size_t)(value - fn->values));
  value->counted_map = map;
  value->object_id_set = !map;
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
    yyjson_val* op = yyjson_obj_get(lv4_term(fn->blocks[value->origin].block), "operation");
    if (!hako_physical_counted_map_new(op)) continue;
    int origin = value->origin;
    if (!lv4_counted_mark(fn, value, 0, 0, 1)) return 0;
    value->origin = origin;
    fn->has_counted = 1;
  }
  for (size_t i = 0; i < fn->block_count; i++) {
    yyjson_val* block = fn->blocks[i].block;
    yyjson_val* op = yyjson_obj_get(lv4_term(block), "operation");
    if (!hako_physical_counted_kind(yyjson_get_str(yyjson_obj_get(op, "kind")))) continue;
    fn->has_counted = 1;
    int map = hako_physical_counted_map_target(op);
    uint32_t object = lv4_u(op, "object_id");
    if (map) {
      if (!in->counted_map) return 0;
    } else {
      yyjson_val* layout = lv4_layout(in, object);
      yyjson_val* placement = yyjson_obj_get(layout, "placement");
      if (!in->direct || in->dispatch || !placement || !hako_physical_direct_layout(layout) ||
          yyjson_arr_size(yyjson_obj_get(placement, "end")) != 1) return 0;
    }
    if (!(lv4_is(fn->function, "role", "root_i64") || lv4_is(fn->function, "role", "ordinary_i64") ||
          lv4_is(fn->function, "role", "ordinary_bool") || lv4_is(fn->function, "role", "ordinary_unit"))) return 0;
    if (lv4_is(op, "kind", "counted_box_retain")) {
      hako_lv4_value* value = lv4_index_value(fn, lv4_u(op, "value"));
      if (!value || !lv4_is(value->instruction, "op", "copy") ||
          !lv4_counted_mark(fn, value, object, yyjson_is_true(yyjson_obj_get(op, "nullable")), map)) return 0;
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
        if (!lv4_counted_mark(fn, dest, from->object_id, from->counted_nullable, from->counted_map)) return 0;
        changed = 1;
        break;
      }
    }
  } while (changed);
  /* Birth binding may have resolved structural aliases before kind closure. */
  for (size_t i = 0; i < fn->value_count; i++) fn->values[i].alias_state = 0;
  return 1;
}
