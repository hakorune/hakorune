/* A carrier Phi lends or moves only what its independently checked Bool
 * counterpart says. Discover the pair from the existing guarded strict End. */
static hako_lv4_value* lv4_carrier_copy_root(hako_lv4_function_index* fn, hako_lv4_value* value) {
  size_t limit = fn->value_count;
  while (value && lv4_is(value->instruction, "op", "copy")) {
    if (!limit--) return NULL;
    value = lv4_index_value(fn, lv4_u(value->instruction, "src"));
  }
  return value;
}

static int lv4_carrier_normal_reaches(hako_lv4_function_index* fn, uint32_t normal, uint32_t target) {
  for (size_t i = 0; i < fn->block_count && normal != target; i++) {
    hako_lv4_block* landing = lv4_index_block(fn, normal);
    if (!landing || yyjson_arr_size(yyjson_obj_get(landing->block, "instructions"))) return 0;
    yyjson_val* jump = lv4_term(landing->block);
    if (!lv4_is(jump, "op", "jump") || !yyjson_is_null(yyjson_obj_get(jump, "args"))) return 0;
    normal = lv4_u(jump, "target");
  }
  return normal == target;
}

static hako_lv4_value* lv4_guarded_carrier_end(hako_lv4_function_index* fn,
    yyjson_val* branch, hako_lv4_value** flag_out) {
  if (!lv4_is(branch, "op", "branch") || lv4_u(branch, "then") == lv4_u(branch, "else")) return NULL;
  hako_lv4_block* owned = lv4_index_block(fn, lv4_u(branch, "then"));
  if (!owned || yyjson_arr_size(yyjson_obj_get(owned->block, "instructions"))) return NULL;
  yyjson_val* invoke = lv4_term(owned->block);
  yyjson_val* op = yyjson_obj_get(invoke, "operation");
  if (!lv4_is(invoke, "op", "invoke") || !lv4_is(op, "kind", "dynamic_carrier_end") ||
      !lv4_carrier_normal_reaches(fn, lv4_u(invoke, "normal"), lv4_u(branch, "else"))) return NULL;
  hako_lv4_value* carrier = lv4_carrier_copy_root(fn, lv4_index_value(fn, lv4_u(op, "carrier")));
  hako_lv4_value* flag = lv4_carrier_copy_root(fn, lv4_index_value(fn, lv4_u(branch, "condition")));
  if (!carrier || carrier->kind != LV4_DYNAMIC_CARRIER || !lv4_is(carrier->instruction, "op", "phi") ||
      !flag || flag->kind != LV4_BOOL || !lv4_is(flag->instruction, "op", "phi") ||
      carrier->definition_block != flag->definition_block) return NULL;
  if (flag_out) *flag_out = flag;
  else if (carrier->carrier_flag != (size_t)(flag - fn->values)) return NULL;
  return carrier;
}

static hako_lv4_value* lv4_carrier_phi_input(hako_lv4_function_index* fn,
    const hako_lv4_value* phi, uint32_t pred) {
  yyjson_val* rows = yyjson_obj_get(phi->instruction, "inputs");
  for (size_t i = 0; i < yyjson_arr_size(rows); i++) {
    yyjson_val* row = yyjson_arr_get(rows, i);
    if (lv4_u(row, "block") == pred)
      return lv4_carrier_copy_root(fn, lv4_index_value(fn, lv4_u(row, "value")));
  }
  return NULL;
}

/* Every forwarded flag names that precise input's paired Phi. A false
 * constant loans the exact existing origin, which remains independently live.
 * Propagate a single stable origin through the already paired Phi graph. */
static int lv4_index_carrier_ownership(hako_lv4_function_index* fn) {
  for (size_t b = 0; b < fn->block_count; b++) {
    hako_lv4_value* flag = NULL;
    hako_lv4_value* carrier = lv4_guarded_carrier_end(fn, lv4_term(fn->blocks[b].block), &flag);
    if (!carrier) continue;
    size_t index = (size_t)(flag - fn->values);
    if (carrier->carrier_flag != SIZE_MAX && carrier->carrier_flag != index) return 0;
    carrier->carrier_flag = index;
  }
  int changed;
  do {
    changed = 0;
    for (size_t i = 0; i < fn->value_count; i++) {
      hako_lv4_value* dest = &fn->values[i];
      if (dest->kind != LV4_DYNAMIC_CARRIER || !lv4_is(dest->instruction, "op", "phi")) continue;
      if (dest->carrier_flag == SIZE_MAX) return 0;
      hako_lv4_value* flag = &fn->values[dest->carrier_flag];
      yyjson_val* inputs = yyjson_obj_get(dest->instruction, "inputs");
      uint32_t block = lv4_u(dest->definition_block, "id");
      if (!hako_physical_phi_predecessors_exact(fn->function, block, inputs) ||
          !hako_physical_phi_predecessors_exact(fn->function, block, yyjson_obj_get(flag->instruction, "inputs"))) return 0;
      for (size_t j = 0; j < yyjson_arr_size(inputs); j++) {
        yyjson_val* row = yyjson_arr_get(inputs, j);
        hako_lv4_value* from = lv4_carrier_copy_root(fn, lv4_index_value(fn, lv4_u(row, "value")));
        hako_lv4_value* bit = lv4_carrier_phi_input(fn, flag, lv4_u(row, "block"));
        if (!from || from->kind != LV4_DYNAMIC_CARRIER || from->origin < 0 || !bit) return 0;
        int support = -1;
        if (lv4_is(bit->instruction, "op", "const_bool")) {
          if (from->carrier_flag != SIZE_MAX) return 0;
          if (!yyjson_is_true(yyjson_obj_get(bit->instruction, "value"))) support = from->origin;
        } else {
          if (from->carrier_flag != (size_t)(bit - fn->values)) return 0;
          support = from->carrier_support;
        }
        if (support < 0) continue;
        if (dest->carrier_support >= 0 && dest->carrier_support != support) return 0;
        if (dest->carrier_support < 0) {
          dest->carrier_support = support;
          changed = 1;
        }
      }
    }
  } while (changed);
  return 1;
}
