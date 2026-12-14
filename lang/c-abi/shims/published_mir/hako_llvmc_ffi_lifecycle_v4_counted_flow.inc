static int lv4_counted_support(const hako_lv4_input* in, hako_lv4_function_index* fn,
    hako_lv4_value* source, const hako_lv4_value* dest, const hako_lv4_state* state, uint32_t use) {
  if (!source) return 0;
  if (source->kind == LV4_COUNTED)
    return source->counted_target == dest->counted_target &&
        (dest->counted_target != HAKO_COUNTED_OBJECT || source->object_id == dest->object_id) &&
        (!source->counted_nullable || dest->counted_nullable) &&
        state[source->origin] == LV4_LIVE;
  hako_lv4_value* root = lv4_value_alias_root(fn, source);
  if (dest->counted_target == HAKO_COUNTED_ARRAY) return 0;
  if (dest->counted_target == HAKO_COUNTED_MAP) return root && root->counted_target == HAKO_COUNTED_MAP &&
      (!root->counted_nullable || dest->counted_nullable) &&
      lv4_slot_borrow_readable(in, fn, root, state, use);
  if (!root || root->kind != LV4_HANDLE) return 0;
  if (lv4_is(root->instruction, "op", "const_null")) return dest->counted_nullable;
  if (!root->object_id_set || root->object_id != dest->object_id || root->origin < 0 ||
      state[root->origin] != LV4_LIVE || !lv4_is(root->instruction, "op", "invoke_normal_result")) return 0;
  hako_lv4_block* allocation = lv4_index_block(fn, lv4_u(root->instruction, "invoke_block"));
  return allocation && lv4_is(yyjson_obj_get(lv4_term(allocation->block), "operation"), "kind", "new_box") &&
      lv4_direct_initialized(in, fn, root, use);
}

static int lv4_counted_array_live(hako_lv4_function_index* fn, uint32_t id,
    const hako_lv4_state* state) {
  hako_lv4_value* value = lv4_index_value(fn, id);
  return lv4_counted_class(value, 0, 0, HAKO_COUNTED_ARRAY) && state[value->origin] == LV4_LIVE;
}

static int lv4_counted_step(const hako_lv4_input* in, hako_lv4_function_index* fn,
    yyjson_val* op, uint32_t block, int faulted, hako_lv4_state* state, hako_lv4_state* normal) {
  hako_lv4_value* value = lv4_index_value(fn, lv4_u(op, "value"));
  if (!lv4_counted_class(value, lv4_u(op, "object_id"), yyjson_is_true(yyjson_obj_get(op, "nullable")),
      hako_physical_counted_target(op))) return 0;
  if (lv4_is(op, "kind", "counted_box_retain")) {
    hako_lv4_value* source = lv4_index_value(fn, lv4_u(value->instruction, "src"));
    /* The SSA pointer is captured locally while its checked support is live. */
    if (faulted || lv4_u(value->definition_block, "id") != block || state[value->origin] ||
        !lv4_counted_support(in, fn, source, value, state, block)) return 0;
    normal[value->origin] = LV4_LIVE;
  } else {
    if (state[value->origin] != LV4_LIVE || (value->counted_target == HAKO_COUNTED_OBJECT && !lv4_complete_end_body(in, op))) return 0;
    normal[value->origin] = state[value->origin] = 0;
  }
  return 1;
}
