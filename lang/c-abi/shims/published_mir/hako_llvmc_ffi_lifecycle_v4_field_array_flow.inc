/* Field Array operations borrow the original residence, never an arbitrary
 * Integer payload. Reuse the object provider and lifetime consumers. */
static int lv4_field_array_readable(const hako_lv4_input* in,
    hako_lv4_function_index* fn, uint32_t id, const hako_lv4_state* state, uint32_t use) {
  hako_lv4_value* array = lv4_value_alias_root(fn, lv4_index_value(fn, id));
  if (!array || array->kind != LV4_I64 || !array->definition_block ||
      !lv4_is(array->instruction, "op", "object_field_get") ||
      lv4_is(fn->function, "role", "birth_unit")) return 0;
  yyjson_val* read = array->instruction;
  uint32_t object = lv4_u(read, "object_id"), field = lv4_u(read, "field_ordinal");
  yyjson_val* slots = yyjson_obj_get(lv4_layout(in, object), "owned_residences");
  size_t found = 0;
  for (size_t i = 0; i < yyjson_arr_size(slots); i++)
    found += yyjson_get_uint(yyjson_arr_get(slots, i)) == field;
  hako_lv4_value* base = lv4_value_alias_root(fn, lv4_index_value(fn, lv4_u(read, "base")));
  if (found != 1 || !base || !lv4_field_provider_writer(in, object, field, 0, 1) ||
      (!lv4_readable_object(in, fn, base->id, state, use, object, 1) &&
       !lv4_borrowed_object_formal(fn, base, object))) return 0;
  uint32_t born = lv4_u(fn->function, "entry");
  if (base->origin != -2 && !lv4_borrowed_object_formal(fn, base, object)) {
    hako_lv4_value* root = base;
    for (size_t depth = 0; root && root->origin == LV4_OWNED_FIELD_BORROW; depth++) {
      if (depth >= fn->value_count || !lv4_is(root->instruction, "op", "object_field_get")) return 0;
      root = lv4_value_alias_root(fn, lv4_index_value(fn, lv4_u(root->instruction, "base")));
    }
    if (!root || root->origin < 0) return 0;
    size_t births = 0;
    for (size_t bi = 0; bi < fn->block_count; bi++) {
      yyjson_val* term = lv4_term(fn->blocks[bi].block);
      yyjson_val* op = yyjson_obj_get(term, "operation");
      if (!lv4_is(op, "kind", "birth_call")) continue;
      yyjson_val* call = yyjson_obj_get(op, "call");
      if (lv4_value_alias_root(fn, lv4_index_value(fn, lv4_u(call, "receiver"))) != root) continue;
      uint32_t target = lv4_u(call, "target");
      if (++births != 1 || target >= in->index_count || !root->object_id_set ||
          !in->index[target].receiver_object_set || in->index[target].receiver_object != root->object_id) return 0;
      born = lv4_u(term, "normal");
    }
    if (births != 1 || lv4_pred_count(fn, born) != 1) return 0;
  }
  return lv4_field_borrow_suffix(fn, lv4_u(array->definition_block, "id"), born, base, object, field) &&
      lv4_field_borrow_suffix(fn, use, born, base, object, field);
}

/* Wrapper arguments and Map keys snapshots are ordinary Array handles.
 * Neither producer yields an indexed object, Map or owned-object descriptor. */
static hako_lv4_value* lv4_array_result_root(hako_lv4_function_index* fn, uint32_t id,
    const char* producer_kind) {
  hako_lv4_value* root = lv4_value_alias_root(fn, lv4_index_value(fn, id));
  if (!root || root->kind != LV4_HANDLE || root->origin < 0 ||
      !lv4_is(root->instruction, "op", "invoke_normal_result")) return NULL;
  hako_lv4_block* origin = lv4_index_block(fn, lv4_u(root->instruction, "invoke_block"));
  return origin && lv4_is(yyjson_obj_get(lv4_term(origin->block), "operation"),
      "kind", producer_kind) ? root : NULL;
}

/* A checked append or indexed write establishes the physical plain-array
 * profile at the exact allocation Life. A Dynamic or I64 element does not
 * imply Text-only End: such an Array ends by its handle. */
static int lv4_local_value_array_origin(hako_lv4_function_index* fn, ptrdiff_t origin,
    int text_only) {
  int text = 0;
  for (size_t bi = 0; bi < fn->block_count; bi++) {
    yyjson_val* op = yyjson_obj_get(lv4_term(fn->blocks[bi].block), "operation");
    int mixed = (lv4_is(op, "kind", "array_append") ||
        lv4_is(op, "kind", "array_indexed_write")) &&
        (lv4_is(op, "representation", "dynamic") || lv4_is(op, "representation", "i64"));
    if (!mixed && !hako_physical_array_text_write(op)) continue;
    hako_lv4_value* root = lv4_array_result_root(fn, lv4_u(op, "array"), "array_new");
    if (!root || root->origin != origin) continue;
    if (mixed) return !text_only;
    text = 1;
  }
  return text;
}

static int lv4_local_value_array_live(hako_lv4_function_index* fn, uint32_t id,
    const hako_lv4_state* state) {
  hako_lv4_value* root = lv4_array_result_root(fn, id, "array_new");
  return root && state[root->origin] == LV4_LOCAL_VALUE_ARRAY_LIVE;
}

static int lv4_plain_array_live(hako_lv4_function_index* fn, uint32_t id,
    const hako_lv4_state* state) {
  return lv4_local_value_array_live(fn, id, state) || lv4_counted_array_live(fn, id, state);
}

/* Set and Insert borrow the live local Array and a committed I64 index; the
 * value is an I64 payload, or for Set a borrowed Text pair or Dynamic carrier.
 * Both outcomes keep the Array and every outer obligation. */
static int lv4_array_indexed_write_valid(hako_lv4_function_index* fn, yyjson_val* op,
    const hako_lv4_state* state) {
  hako_lv4_value *index = lv4_index_value(fn, lv4_u(op, "index")),
      *value = lv4_index_value(fn, lv4_u(op, "value"));
  if (!lv4_plain_array_live(fn, lv4_u(op, "array"), state) ||
      !index || index->kind != LV4_I64) return 0;
  if (hako_physical_array_text_write(op))
    return lv4_string_indexed_operand(fn, yyjson_obj_get(op, "value"), state);
  if (lv4_is(op, "representation", "dynamic"))
    return lv4_dynamic_carrier_live(fn, value, state);
  return value && value->kind == LV4_I64;
}

static int lv4_array_append_valid(const hako_lv4_input* in, hako_lv4_function_index* fn,
    yyjson_val* op, const hako_lv4_state* state, uint32_t use) {
  uint32_t array = lv4_u(op, "array");
  int local = lv4_plain_array_live(fn, array, state);
  if (lv4_is(op, "representation", "dynamic"))
    return local && lv4_dynamic_carrier_live(fn, lv4_index_value(fn, lv4_u(op, "value")), state);
  int text = hako_physical_array_text_write(op);
  if (!local && !lv4_field_array_readable(in, fn, array, state, use)) return 0;
  if (text) return lv4_string_indexed_operand(fn, yyjson_obj_get(op, "value"), state);
  hako_lv4_value* value = lv4_index_value(fn, lv4_u(op, "value"));
  return lv4_is(op, "representation", "i64") && value && value->kind == LV4_I64;
}
