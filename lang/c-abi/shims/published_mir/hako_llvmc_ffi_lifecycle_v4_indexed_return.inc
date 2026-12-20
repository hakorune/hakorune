/* Exact Return/Fault lease completion for the existing indexed flow owner.
 * This child borrows the caller's checked state; it issues no identity or role. */
static int lv4_indexed_return(const hako_lv4_input* in,
    hako_lv4_function_index* fn, yyjson_val* term, hako_lv4_state* state, int faulted) {
  size_t count = lv4_state_count(fn);
  uint32_t return_block = 0;
  for (size_t bi = 0; bi < fn->block_count; bi++)
    if (lv4_term(fn->blocks[bi].block) == term) return_block = fn->blocks[bi].id;
  int birth = lv4_is(fn->function, "role", "birth_unit");
  int ordinary_bool = lv4_is(fn->function, "role", "ordinary_bool");
  int ordinary_map = lv4_is(fn->function, "role", "ordinary_map");
  int nullable_text = lv4_is(fn->function, "role", "ordinary_nullable_text");
  int ordinary_text = lv4_is(fn->function, "role", "ordinary_text") || nullable_text;
  int ordinary_handle = lv4_is(fn->function, "role", "ordinary_handle");
  int ordinary_nullable = lv4_is(fn->function, "role", "ordinary_nullable_handle");
  /* This lane owns only local keys temporaries; no array result/handoff
   * contract has been selected at an ordinary object Return boundary. */
  if (lv4_is(term, "op", "return") &&
      lv4_array_result_root(fn, lv4_u(term, "value"), "map_field_keys")) return 0;
  if (ordinary_text && lv4_is(term, "op", "return")) {
    hako_lv4_value* result = lv4_index_value(fn, lv4_u(term, "value"));
    int null_return = nullable_text && !faulted && result && result->kind == LV4_HANDLE && result->origin < 0 &&
        lv4_is(result->instruction, "op", "const_null");
    /* The source return transfers the SAME installed residence after all
       Normal cleanup. Pending replacements and Fault never publish a pair.
       A nullable-text null return owns nothing and transfers nothing. */
    if (null_return) {
      /* Every Home was already ended by the Normal cleanup; the state scan below checks it. */
    } else if (faulted || !result || result->kind != LV4_OWNED_STRING || result->origin < 0 ||
        (size_t)result->origin >= count || lv4_string_pending(state, count) ||
        lv4_string_rank(state[result->origin]) <= LV4_STRING_HOME_BASE ||
        lv4_string_rank(state[result->origin]) >= LV4_STRING_LIMIT ||
        (lv4_string_held(state, count) && !(state[result->origin] & LV4_STRING_RETURN)))
      return 0;
    else state[result->origin] = 0;
  }
  int ordinary_dynamic = lv4_is(fn->function, "role", "ordinary_dynamic_carrier");
  if (ordinary_dynamic && lv4_is(term, "op", "return")) {
    hako_lv4_value* result = lv4_index_value(fn, lv4_u(term, "value"));
    if (faulted || !result || result->kind != LV4_DYNAMIC_CARRIER || result->origin < 0 ||
        (size_t)result->origin >= count || state[result->origin] != LV4_DYNAMIC_CARRIER_LIVE) return 0;
    state[result->origin] = 0;
  }
  if (ordinary_map && lv4_is(term, "op", "return")) {
    hako_lv4_value* result = lv4_index_value(fn, lv4_u(term, "value"));
    /* A live LV4_MAP lease transfers into caller-owned storage. A spent
       lease or any other value is not a valid ordinary_map result. */
    if (faulted || !result || result->kind != LV4_MAP || result->origin < 0 ||
        state[result->origin] != LV4_LIVE ||
        !lv4_map_support_allowed(fn, state, result->id, NULL, NULL, 1)) return 0;
    state[result->origin] = 0;
    for (size_t i = 0; i < count; i++)
      if (state[i] == lv4_map_transfer(result->origin)) state[i] = 0;
  }
  if (ordinary_handle && lv4_is(term, "op", "return")) {
    hako_lv4_value* result = lv4_index_value(fn, lv4_u(term, "value"));
    hako_lv4_value* carrier_array = result ? lv4_value_alias_root(fn, result) : NULL;
    if (carrier_array && carrier_array->origin >= 0 &&
        lv4_carrier_array_claim(fn, carrier_array)) {
      /* Return transfers this exact claimed Array residence to the caller.
         The source/result verifier owns the ArrayBox result contract; this
         physical lane only discharges its local affine state. */
      if (faulted || state[carrier_array->origin] != LV4_CARRIER_ARRAY_LIVE) return 0;
      state[carrier_array->origin] = 0;
    } else {
    /* Identity is independently checked; only an owned LIVE lease transfers.
     * Null and borrowed handles never satisfy this nonnullable result role. */
    if (faulted || !result || result->kind != LV4_HANDLE || !result->object_id_set ||
        fn->return_object_state != 2 || result->object_id != fn->return_object ||
        result->origin < 0 || (size_t)result->origin >= count ||
        state[result->origin] != LV4_LIVE ||
        !lv4_direct_initialized(in, fn, result, return_block)) return 0;
    state[result->origin] = 0;
    }
  }
  if (ordinary_nullable && lv4_is(term, "op", "return")) {
    hako_lv4_value* result = lv4_index_value(fn, lv4_u(term, "value"));
    /* A live handle result transfers the lease to the caller; the Void
       sentinel (or any borrowed value) owns nothing and hands over
       cleanly. A spent or non-handle value is not a valid result. */
    if (faulted || !result || result->kind != LV4_HANDLE ||
        result->origin == LV4_OWNED_FIELD_BORROW) return 0;
    if (result->origin >= 0) {
      if (state[result->origin] != LV4_LIVE) return 0;
      state[result->origin] = 0;
    }
  }
  if (lv4_is(fn->function, "role", "ordinary_mixed_handle") && lv4_is(term, "op", "return")) {
    hako_lv4_value* result = lv4_index_value(fn, lv4_u(term, "value"));
    yyjson_val* origin = yyjson_obj_get(term, "result_origin");
    if (faulted || !result) return 0;
    if (lv4_is(origin, "kind", "fresh") || lv4_is(origin, "kind", "owned_call")) {
      if (result->kind != LV4_HANDLE || result->origin < 0 ||
          (size_t)result->origin >= count || state[result->origin] != LV4_LIVE ||
          !lv4_object_field_dependencies_live(in, fn, result, state, return_block)) return 0;
      state[result->origin] = 0;
    } else if (lv4_is(origin, "kind", "borrowed_call")) {
      /* Forward has no owned state; still require its actual anchor now. */
      if (result->kind != LV4_BORROWED_OBJECT || !lv4_borrowed_result_forwardable(fn, result) ||
          !lv4_borrowed_result_readable(in, fn, result, state, return_block, SIZE_MAX)) return 0;
    } else if (!lv4_is(origin, "kind", "null")) return 0;
  }
  if (birth && lv4_is(term, "op", "return") &&
      (faulted || !lv4_birth_finish(in, fn, state, return_block))) return 0;
  if (birth && faulted && lv4_is(term, "op", "return_fault") &&
      !lv4_birth_drop_provided(in, fn, state)) return 0;
  if (!lv4_state_empty(state, count)) return 0;
  if (lv4_is(term, "op", "return_fault")) return faulted;
  if (lv4_is(fn->function, "role", "root_unit"))
    return !faulted && yyjson_is_null(yyjson_obj_get(term, "value"));
  if (lv4_is(fn->function, "role", "ordinary_unit")) {
    yyjson_val* value = yyjson_obj_get(term, "value");
    if (yyjson_is_null(value)) return !faulted;
    hako_lv4_value* unit = lv4_index_value(fn, lv4_u(term, "value"));
    return !faulted && unit && unit->kind == LV4_UNIT;
  }
  if (lv4_is(fn->function, "role", "ordinary_borrowed_nullable_handle")) {
    /* The complete original Return law was checked by the result index. No
       owned state was consumed above, and all other Homes must already end. */
    if (lv4_is(yyjson_obj_get(term, "result_origin"), "kind", "borrowed_call")) {
      hako_lv4_value* result = lv4_index_value(fn, lv4_u(term, "value"));
      if (!result || !lv4_borrowed_result_readable(in, fn, result, state, return_block, SIZE_MAX)) return 0;
    }
    return !faulted && lv4_borrowed_return_origin(in, fn, term);
  }
  if (lv4_is(fn->function, "role", "ordinary_mixed_handle")) return !faulted;
  hako_lv4_value* result = lv4_index_value(fn, lv4_u(term, "value"));
  /* Only the ordinary I64 result may read a borrowed tagged formal/Copy.
     Runtime tag1 is checked by the Return emitter before any payload store. */
  int tagged_i64 = lv4_is(fn->function, "role", "ordinary_i64") &&
      lv4_borrowed_tagged_formal(fn, result);
  return !faulted && result && (tagged_i64 ||
      result->kind == (birth ? LV4_UNIT : ordinary_bool ? LV4_BOOL : ordinary_map ? LV4_MAP :
          nullable_text ? (result->kind == LV4_HANDLE ? LV4_HANDLE : LV4_OWNED_STRING) :
          ordinary_text ? LV4_OWNED_STRING : ordinary_dynamic ? LV4_DYNAMIC_CARRIER :
          (ordinary_handle || ordinary_nullable) ? LV4_HANDLE : LV4_I64));
}
