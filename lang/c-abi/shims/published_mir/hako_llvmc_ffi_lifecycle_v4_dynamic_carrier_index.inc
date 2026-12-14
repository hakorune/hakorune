/* A carrier Phi lends or moves only what its independently checked Bool
 * counterpart says. Discover the pair from the existing guarded strict End. */
static hako_lv4_value* lv4_carrier_root(hako_lv4_function_index* fn, hako_lv4_value* value) {
  size_t limit = fn->value_count;
  while (value) {
    if (!limit--) return NULL;
    if (value->carrier_alias != SIZE_MAX) {
      value = &fn->values[value->carrier_alias];
    } else if (lv4_is(value->instruction, "op", "copy")) {
      value = lv4_index_value(fn, lv4_u(value->instruction, "src"));
    } else {
      return value;
    }
  }
  return NULL;
}
/* The carrier root of the value an instruction names under `key`. */
static hako_lv4_value* lv4_carrier_root_at(hako_lv4_function_index* fn, yyjson_val* object, const char* key) {
  return lv4_carrier_root(fn, lv4_index_value(fn, lv4_u(object, key)));
}
static int lv4_is_carrier_phi(const hako_lv4_value* value) {
  return value && value->kind == LV4_DYNAMIC_CARRIER && lv4_is(value->instruction, "op", "phi");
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
  hako_lv4_value* carrier = lv4_carrier_root_at(fn, op, "carrier");
  hako_lv4_value* flag = lv4_carrier_root_at(fn, branch, "condition");
  if (!lv4_is_carrier_phi(carrier) ||
      !flag || flag->kind != LV4_BOOL || !lv4_is(flag->instruction, "op", "phi") ||
      carrier->definition_block != flag->definition_block) return NULL;
  if (flag_out) *flag_out = flag;
  else if (carrier->carrier_flag != (size_t)(flag - fn->values)) return NULL;
  return carrier;
}

static hako_lv4_value* lv4_carrier_phi_input(hako_lv4_function_index* fn,
    const hako_lv4_value* phi, uint32_t pred) {
  return lv4_carrier_root(fn, lv4_indexed_phi_input(fn, phi->instruction, pred));
}

static int lv4_carrier_flag_loans(const hako_lv4_value* flag) {
  return lv4_is(flag->instruction, "op", "const_bool") &&
      !yyjson_is_true(yyjson_obj_get(flag->instruction, "value"));
}

/* Follow ownership that moves through another Phi before any End. Only
 * the corresponding carrier/flag pair on the same edge can supply it. */
static int lv4_index_upstream_carrier_flags(hako_lv4_function_index* fn) {
  int changed;
  do {
    changed = 0;
    for (size_t i = 0; i < fn->value_count; i++) {
      hako_lv4_value* carrier = &fn->values[i];
      if (carrier->carrier_flag == SIZE_MAX) continue;
      hako_lv4_value* flags = &fn->values[carrier->carrier_flag];
      yyjson_val* inputs = yyjson_obj_get(carrier->instruction, "inputs");
      for (size_t j = 0; j < yyjson_arr_size(inputs); j++) {
        uint32_t pred = lv4_u(yyjson_arr_get(inputs, j), "block");
        hako_lv4_value* flag = lv4_carrier_phi_input(fn, flags, pred);
        if (!flag) return 0;
        if (!lv4_is(flag->instruction, "op", "phi")) continue;
        hako_lv4_value* source = lv4_carrier_phi_input(fn, carrier, pred);
        if (!lv4_is_carrier_phi(source) ||
            flag->kind != LV4_BOOL || flag->definition_block != source->definition_block) return 0;
        size_t witness = (size_t)(flag - fn->values);
        if (source->carrier_flag == witness) continue;
        if (source->carrier_flag != SIZE_MAX) return 0;
        source->carrier_flag = witness;
        changed = 1;
      }
    }
  } while (changed);
  return 1;
}

/* An unpaired Phi can preserve an existing origin. Check its exact
 * predecessor census and require one original token on every input. */
static int lv4_index_carrier_aliases(hako_lv4_function_index* fn) {
  int changed;
  do {
    changed = 0;
    for (size_t i = 0; i < fn->value_count; i++) {
      hako_lv4_value* value = &fn->values[i];
      if (!lv4_is_carrier_phi(value) ||
          value->carrier_flag != SIZE_MAX || value->carrier_alias != SIZE_MAX) continue;
      yyjson_val* inputs = yyjson_obj_get(value->instruction, "inputs");
      if (!yyjson_arr_size(inputs) || !hako_physical_phi_predecessors_exact(
          fn->function, lv4_u(value->definition_block, "id"), inputs)) return 0;
      hako_lv4_value* original = NULL;
      for (size_t j = 0; j < yyjson_arr_size(inputs); j++) {
        yyjson_val* row = yyjson_arr_get(inputs, j);
        hako_lv4_value* input = lv4_carrier_root_at(fn, row, "value");
        if (!input || input->kind != LV4_DYNAMIC_CARRIER || input == value) return 0;
        if (original && original != input) {
          original = NULL;
          break;
        }
        original = input;
      }
      if (!original) continue;
      value->carrier_alias = (size_t)(original - fn->values);
      changed = 1;
    }
  } while (changed);
  return 1;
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
  if (!lv4_index_upstream_carrier_flags(fn) || !lv4_index_carrier_aliases(fn)) return 0;
  int changed;
  do {
    changed = 0;
    for (size_t i = 0; i < fn->value_count; i++) {
      hako_lv4_value* dest = &fn->values[i];
      if (!lv4_is_carrier_phi(dest)) continue;
      if (dest->carrier_alias != SIZE_MAX) continue;
      if (dest->carrier_flag == SIZE_MAX) return 0;
      hako_lv4_value* flag = &fn->values[dest->carrier_flag];
      yyjson_val* inputs = yyjson_obj_get(dest->instruction, "inputs");
      uint32_t block = lv4_u(dest->definition_block, "id");
      if (!hako_physical_phi_predecessors_exact(fn->function, block, inputs) ||
          !hako_physical_phi_predecessors_exact(fn->function, block, yyjson_obj_get(flag->instruction, "inputs"))) return 0;
      for (size_t j = 0; j < yyjson_arr_size(inputs); j++) {
        yyjson_val* row = yyjson_arr_get(inputs, j);
        hako_lv4_value* from = lv4_carrier_root_at(fn, row, "value");
        hako_lv4_value* bit = lv4_carrier_phi_input(fn, flag, lv4_u(row, "block"));
        if (!from || from->kind != LV4_DYNAMIC_CARRIER || from->origin < 0 || !bit) return 0;
        size_t support = SIZE_MAX;
        if (lv4_is(bit->instruction, "op", "const_bool")) {
          if (lv4_carrier_flag_loans(bit)) support = (size_t)(from - fn->values);
          else if (from->carrier_flag != SIZE_MAX) return 0;
        } else {
          if (from->carrier_flag != (size_t)(bit - fn->values)) return 0;
          support = from->carrier_support;
        }
        if (support == SIZE_MAX) continue;
        if (dest->carrier_support != SIZE_MAX && dest->carrier_support != support) return 0;
        if (dest->carrier_support == SIZE_MAX) {
          dest->carrier_support = support;
          changed = 1;
        }
      }
    }
  } while (changed);
  for (size_t i = 0; i < fn->value_count; i++) {
    size_t support = fn->values[i].carrier_support;
    if (support == SIZE_MAX || fn->values[support].carrier_flag == SIZE_MAX) continue;
    fn->has_nested_carrier_loans = 1;
    for (size_t remaining = fn->value_count; support != SIZE_MAX; remaining--) {
      if (!remaining) return 0;
      support = fn->values[support].carrier_support;
    }
  }
  return 1;
}
