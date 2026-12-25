/* Physical cohort admission only. Source names never participate. */
typedef struct {
  yyjson_val *root, *functions, *dispatch;
  uint32_t profile;
  int native;
  int direct;
  int counted_map, counted_map_residence, counted_array;
  int observe_objects;
  uint64_t result_site;
  /* The root names no frame and has no fault_frame_enter: the physical
     process entry initializes the frame once for its exit checks. */
  int root_frame_at_entry;
  struct hako_lv4_function_index* index;
  size_t index_count;
  struct hako_lv4_layout_index* layouts;
  size_t layout_count;
  hako_llvmc_lifecycle_measurement* measurement;
} hako_lv4_input;

/* Numeric JSON kind 3 is the existing proven typed-object actual. In a
 * program with a descriptor it becomes a typed-store pair on the ABI. */
static unsigned lv4_typed_store_tag(const hako_lv4_input* in) {
  return in->dispatch ? NYRT_DYNAMIC_TAG_TYPED_STORE_BORROW_V1 : NYRT_DYNAMIC_TAG_HANDLE_V1;
}

enum {
  LV4_BAD, LV4_I64, LV4_HANDLE, LV4_FRAME, LV4_UNIT, LV4_TEXT, LV4_BOOL,
  LV4_F64, LV4_TAGGED, LV4_MAP, LV4_KEY, LV4_OUTCOME, LV4_MAP_VIEW, LV4_TEXT_VIEW, LV4_OWNED_STRING, LV4_SLOT_BORROW, LV4_BORROWED_OBJECT, LV4_MIXED_OBJECT, LV4_DYNAMIC_CARRIER, LV4_TEXT_OPERAND, LV4_SHARED_HANDLE, LV4_SHARED_BORROW, LV4_COUNTED, LV4_PLUGIN_HANDLE
};

static uint32_t lv4_u(yyjson_val* object, const char* key) {
  return (uint32_t)yyjson_get_uint(yyjson_obj_get(object, key));
}
static int lv4_is(yyjson_val* object, const char* key, const char* text) {
  return hako_physical_string(yyjson_obj_get(object, key), text);
}
static int lv4_is_ordinary(yyjson_val* function) {
  return hako_physical_ordinary_function(function);
}
#include "hako_llvmc_ffi_lifecycle_v4_state.inc"
static yyjson_val* lv4_term(yyjson_val* block) {
  return yyjson_obj_get(yyjson_obj_get(block, "terminator"), "instruction");
}
static yyjson_val* lv4_def(yyjson_val* fn, uint32_t value) {
  yyjson_val* blocks = hako_physical_blocks(fn);
  yyjson_arr_iter block_iter = yyjson_arr_iter_with(blocks);
  for (size_t bi = 0; yyjson_arr_iter_has_next(&block_iter); bi++) {
    yyjson_val* rows = yyjson_obj_get(yyjson_arr_iter_next(&block_iter), "instructions");
    for (size_t i = 0; i < yyjson_arr_size(rows); i++) {
      yyjson_val* ins = yyjson_obj_get(yyjson_arr_get(rows, i), "instruction");
      yyjson_val* dst = hako_physical_instruction_dst(ins);
      if (dst && yyjson_get_uint(dst) == value) return ins;
    }
  }
  return NULL;
}
static int lv4_type(yyjson_val* fn, uint32_t value, size_t budget) {
  yyjson_val *params = yyjson_obj_get(fn, "params"), *def;
  if (!budget) return LV4_BAD;
  if (yyjson_is_uint(yyjson_obj_get(fn, "receiver")) && lv4_u(fn, "receiver") == value)
    return LV4_HANDLE;
  for (size_t i = 0; i < yyjson_arr_size(params); i++)
    if (lv4_u(yyjson_arr_get(params, i), "value") == value)
      return LV4_TAGGED;
  def = lv4_def(fn, value);
  if (!def) return LV4_BAD;
  if (lv4_is(def, "op", "string_compare") || lv4_is(def, "op", "string_contains")) return LV4_BOOL;
  if (lv4_is(def, "op", "const_i64") || lv4_is(def, "op", "add") ||
      lv4_is(def, "op", "mul") || lv4_is(def, "op", "sub") ||
      lv4_is(def, "op", "div") || lv4_is(def, "op", "mod") ||
      lv4_is(def, "op", "array_get") || lv4_is(def, "op", "array_length") || hako_physical_text_read_arity(def) ||
      lv4_is(def, "op", "object_field_get")) return LV4_I64;
  if (lv4_is(def, "op", "const_bool")) return LV4_BOOL;
  if (lv4_is(def, "op", "const_f64_bits")) return LV4_F64;
  if (lv4_is(def, "op", "invoke_normal_result")) {
    yyjson_val* origin = hako_physical_block_by_id(fn, lv4_u(def, "invoke_block"));
    yyjson_val* op = yyjson_obj_get(lv4_term(origin), "operation");
    if (lv4_is(op, "kind", "ordinary_call") && lv4_is(op, "result", "text"))
      return LV4_OWNED_STRING;
    if (lv4_is(op, "kind", "ordinary_call") && lv4_is(op, "result", "nullable_text"))
      return LV4_DYNAMIC_CARRIER;
    int result = hako_physical_string_result(yyjson_get_str(yyjson_obj_get(yyjson_obj_get(lv4_term(origin), "operation"), "kind")));
    return result == 1 ? LV4_OWNED_STRING : result == 3 ? LV4_BOOL : LV4_HANDLE;
  }
  if (lv4_is(def, "op", "fault_frame_enter")) return LV4_FRAME;
  if (lv4_is(def, "op", "const_unit")) return LV4_UNIT;
  if (lv4_is(def, "op", "const_string")) return LV4_TEXT;
  if (lv4_is(def, "op", "copy")) return lv4_type(fn, lv4_u(def, "src"), budget - 1);
  return LV4_BAD;
}
static size_t lv4_value_budget(yyjson_val* fn) {
  yyjson_val* blocks = hako_physical_blocks(fn);
  size_t count = yyjson_arr_size(yyjson_obj_get(fn, "params"));
  if (count == SIZE_MAX) return SIZE_MAX;
  count++;
  yyjson_arr_iter block_iter = yyjson_arr_iter_with(blocks);
  for (size_t bi = 0; yyjson_arr_iter_has_next(&block_iter); bi++) {
    size_t rows = yyjson_arr_size(yyjson_obj_get(yyjson_arr_iter_next(&block_iter), "instructions"));
    if (rows > SIZE_MAX - count) return SIZE_MAX;
    count += rows;
  }
  return count;
}

#include "hako_llvmc_ffi_lifecycle_v4_index.inc"
#include "hako_llvmc_ffi_lifecycle_v4_native_admission.inc"

/* Descriptor availability never creates a Home. Only Phi edge transfer may
 * move an existing obligation into its dedicated carrier slot. */
static int lv4_text_readable(hako_lv4_function_index* fn, hako_lv4_value* value,
    const hako_lv4_state* state) {
  if (!value || (value->kind != LV4_TEXT && value->kind != LV4_OWNED_STRING && value->kind != LV4_TEXT_OPERAND)) return 0;
  int origin = lv4_text_origin(fn, value);
  if (origin == -1) return 1;
  if (origin < 0 || (size_t)origin >= lv4_state_count(fn)) return 0;
  hako_lv4_state rank = lv4_string_rank(state[origin]);
  return rank > LV4_STRING_RANK_BASE && rank < LV4_STRING_LIMIT;
}

/* Formal read admission borrows the completed value index, independently of flow. */
static yyjson_val* lv4_borrowed_formal_parameter(hako_lv4_function_index* fn, hako_lv4_value* value) {
  if (!value || (value->kind != LV4_TAGGED && value->kind != LV4_I64 && value->kind != LV4_BOOL) || !(lv4_is_ordinary(fn->function) || lv4_is(fn->function, "role", "birth_unit"))) return NULL;
  hako_lv4_value* root = lv4_value_alias_root(fn, value);
  yyjson_val* params = yyjson_obj_get(fn->function, "params");
  for (size_t i = 0; root && i < yyjson_arr_size(params); i++) {
    yyjson_val* param = yyjson_arr_get(params, i);
    if (lv4_u(param, "value") == root->id && lv4_is(param, "representation", "borrowed_kind_payload_v1") &&
        (value->kind == LV4_TAGGED || (value->kind == LV4_I64 && yyjson_is_true(yyjson_obj_get(param, "integer_view"))) ||
         (value->kind == LV4_BOOL && yyjson_is_true(yyjson_obj_get(param, "bool_view"))))) return param;
  }
  return NULL;
}
/* Checked extraction and String Add use the original incoming pair. */
static yyjson_val* lv4_original_borrowed_formal_parameter(hako_lv4_function_index* fn, uint32_t id) {
  yyjson_val* param = lv4_borrowed_formal_parameter(fn, lv4_index_value(fn, id));
  return param && lv4_u(param, "value") == id ? param : NULL;
}

static int lv4_original_borrowed_formal(hako_lv4_function_index* fn, uint32_t id) {
  return lv4_original_borrowed_formal_parameter(fn, id) != NULL;
}

static int lv4_borrowed_formal_domain(hako_lv4_function_index* fn, hako_lv4_value* value, int text) {
  yyjson_val* param = lv4_borrowed_formal_parameter(fn, value);
  return value && value->kind == LV4_TAGGED && param && yyjson_is_true(yyjson_obj_get(param, "text_view")) == text;
}

static int lv4_borrowed_tagged_formal(hako_lv4_function_index* fn, hako_lv4_value* value) {
  return lv4_borrowed_formal_domain(fn, value, 0);
}
static int lv4_borrowed_text_formal(hako_lv4_function_index* fn, hako_lv4_value* value) {
  return lv4_borrowed_formal_domain(fn, value, 1);
}

/* A guarded `formal.field` read rides the same borrowed kind/payload
   formal: the copy root must be a borrowed param whose sealed `object_view`
   names exactly this canonical object. The emitted checked get re-validates
   type and slot at the site, so a null-state or foreign payload faults
   inside its own row instead of guessing a layout. */
static int lv4_borrowed_object_formal(hako_lv4_function_index* fn,
    hako_lv4_value* value, uint32_t object_id) {
  if (!lv4_borrowed_tagged_formal(fn, value)) return 0;
  hako_lv4_value* root = lv4_value_alias_root(fn, value);
  yyjson_val* params = yyjson_obj_get(fn->function, "params");
  for (size_t i = 0; root && i < yyjson_arr_size(params); i++) {
    yyjson_val* param = yyjson_arr_get(params, i);
    yyjson_val* view = yyjson_obj_get(param, "object_view");
    if (lv4_u(param, "value") == root->id)
      return yyjson_is_uint(view) && yyjson_get_uint(view) == object_id;
  }
  return 0;
}

static int lv4_nonnull_object_formal(hako_lv4_function_index* fn,
    hako_lv4_value* value, uint32_t object) {
  return lv4_borrowed_object_formal(fn, value, object) &&
      yyjson_is_true(yyjson_obj_get(lv4_borrowed_formal_parameter(fn, value), "object_nonnull_view"));
}

/* The null sentinel's other admitted lanes: the function carries at
   least one `borrowed_null_compare` row, or a call edge whose borrowed
   actual spells tag 0. These function-scope lanes preserve dead const
   projections. A materialization names its own exact const_null operand. */
static int lv4_null_lane_present(hako_lv4_function_index* fn, uint32_t value) {
  for (size_t i = 0; i < fn->value_count; i++)
    if (lv4_is(fn->values[i].instruction, "op", "borrowed_null_compare")) return 1;
  for (size_t bi = 0; bi < fn->block_count; bi++) {
    yyjson_val* op = yyjson_obj_get(lv4_term(fn->blocks[bi].block), "operation");
    yyjson_val* scalar = yyjson_obj_get(op, "scalar");
    if (lv4_is(op, "kind", "dynamic_materialize_borrowed") &&
        hako_physical_materialization_scalar_tag(scalar) == NYRT_DYNAMIC_TAG_NULL_V1 &&
        lv4_u(scalar, "value") == value) return 1;
    if (lv4_is(op, "kind", "counted_box_retain") &&
        yyjson_is_true(yyjson_obj_get(op, "nullable"))) return 1;
    if (op && lv4_is(op, "kind", "array_owned_append") &&
        yyjson_get_bool(yyjson_obj_get(op, "nullable"))) return 1;
    if (op && (lv4_is(op, "kind", "ordinary_call") ||
        lv4_is(op, "kind", "birth_call"))) {
      yyjson_val* args = yyjson_obj_get(yyjson_obj_get(op, "call"), "args");
      for (size_t i = 0; args && i < yyjson_arr_size(args); i++) {
        yyjson_val* kind = yyjson_obj_get(yyjson_arr_get(args, i), "kind");
        if (yyjson_is_uint(kind) && yyjson_get_uint(kind) == 0) return 1;
      }
    }
  }
  return 0;
}

/* A borrowed lane is live only while its exact chain ends at a live owner. */
static int lv4_dynamic_carrier_live(const hako_lv4_function_index* fn,
    const hako_lv4_value* value, const hako_lv4_state* state) {
  for (size_t remaining = fn->value_count; value && remaining; remaining--) {
    if (value->kind != LV4_DYNAMIC_CARRIER || value->origin < 0) return 0;
    hako_lv4_state mode = state[value->origin];
    if (mode == LV4_DYNAMIC_CARRIER_LIVE) return 1;
    if ((mode != LV4_DYNAMIC_CARRIER_BORROWED && mode != LV4_DYNAMIC_CARRIER_JOINED) ||
        value->carrier_support >= fn->value_count) return 0;
    value = &fn->values[value->carrier_support];
  }
  return 0;
}

static int lv4_dynamic_operand_live(hako_lv4_function_index* fn, yyjson_val* operand,
    const hako_lv4_state* state);

static int lv4_string_indexed_operand(hako_lv4_function_index* fn, yyjson_val* operand,
    const hako_lv4_state* state) {
  if (lv4_is(operand, "kind", "static_text")) return 1;
  if (lv4_is(operand, "kind", "dynamic_carrier")) return lv4_dynamic_operand_live(fn, operand, state);
  hako_lv4_value* value = lv4_index_value(fn, lv4_u(operand, "value"));
  if (lv4_is(operand, "kind", "text_operand")) return lv4_text_readable(fn, value, state);
  if (lv4_is(operand, "kind", "normal_integer")) return value && value->kind == LV4_I64;
  if (lv4_is(operand, "kind", "normal_bool")) return value && value->kind == LV4_BOOL;
  if (lv4_is(operand, "kind", "normal_float")) return value && value->kind == LV4_F64;
  if (lv4_is(operand, "kind", "borrowed_text")) return lv4_borrowed_text_formal(fn, value);
  if (lv4_is(operand, "kind", "tagged_dynamic"))
    return hako_physical_finite_domain(lv4_borrowed_formal_parameter(fn, value)) != 0;
  return value && value->kind == LV4_OWNED_STRING && value->origin >= 0 &&
      state[value->origin] > LV4_STRING_RANK_BASE;
}

static int lv4_string_indexed_integer_operand(hako_lv4_function_index* fn,
    yyjson_val* operand) {
  hako_lv4_value* value = lv4_index_value(fn, lv4_u(operand, "value"));
  if (lv4_is(operand, "kind", "normal_integer")) return value && value->kind == LV4_I64;
  return lv4_is(operand, "kind", "tagged_dynamic") && value &&
      value->kind == LV4_TAGGED && lv4_borrowed_tagged_formal(fn, value);
}

static int lv4_string_invoke_operands_live(hako_lv4_function_index* fn,
    yyjson_val* op, const hako_lv4_state* state) {
  for (size_t role = 0; role < hako_physical_string_operand_count(op); role++) {
    yyjson_val* operand = hako_physical_string_operand_at(op, role);
    int tagged = lv4_is(operand, "kind", "tagged_dynamic");
    int tagged_add = tagged && ((role == 1 && lv4_is(op, "kind", "string_add")) ||
        lv4_is(op, "kind", "dynamic_add"));
    /* A Text comparison reads an original formal of any admitted input. */
    if (tagged_add || (tagged && lv4_is(op, "kind", "string_compare"))) {
      yyjson_val* param = lv4_original_borrowed_formal_parameter(fn, lv4_u(operand, "value"));
      if (param && hako_physical_input_domain(param)) continue;
    }
    int original_tagged_read = tagged &&
        (tagged_add || lv4_is(op, "kind", "string_compare") || lv4_is(op, "kind", "string_materialize"));
    int integer_index = lv4_is(op, "kind", "string_substring") && role > 0;
    if (integer_index && role == 2 && yyjson_is_null(operand)) continue;
    if (integer_index || original_tagged_read) {
      if (!lv4_string_indexed_integer_operand(fn, operand)) return 0;
    } else if (!lv4_string_indexed_operand(fn, operand, state)) {
      return 0;
    }
  }
  return 1;
}

/* Admission checks the function role and indexed producer independently of the schema. */
static int lv4_materialization_operand(hako_lv4_function_index* fn, yyjson_val* op,
    int allows_local_scalar) {
  yyjson_val* scalar = yyjson_obj_get(op, "scalar");
  if (!(allows_local_scalar && scalar) &&
      !lv4_is(fn->function, "role", "ordinary_dynamic_carrier")) return 0;
  if (!scalar) {
    yyjson_val* origin = lv4_borrowed_formal_parameter(fn,
        lv4_index_value(fn, lv4_u(op, "tagged")));
    return origin && hako_physical_input_domain(origin);
  }
  hako_lv4_value* value = lv4_index_value(fn, lv4_u(scalar, "value"));
  int tag = hako_physical_materialization_scalar_tag(scalar);
  return value && ((tag == NYRT_DYNAMIC_TAG_I64_V1 && value->kind == LV4_I64) ||
      (tag == NYRT_DYNAMIC_TAG_BOOL_V1 && value->kind == LV4_BOOL) ||
      (tag == NYRT_DYNAMIC_TAG_NULL_V1 && value->kind == LV4_HANDLE &&
       lv4_is(value->instruction, "op", "const_null")) ||
      (tag == NYRT_DYNAMIC_TAG_TEXT_V1 && value->kind == LV4_TEXT &&
       lv4_is(value->instruction, "op", "const_string")));
}

static int lv4_dynamic_invoke_operands_live(const hako_lv4_input* in,
    hako_lv4_function_index* fn, yyjson_val* op, const hako_lv4_state* state);

/* A truth test may also read an original borrowed formal of the admitted
 * input domain: it has a tag and payload, and no carrier yet. */
static int lv4_truth_reads_formal(hako_lv4_function_index* fn, yyjson_val* op) {
  if (!lv4_is(op, "kind", "dynamic_truthy")) return 0;
  yyjson_val* origin = lv4_borrowed_formal_parameter(fn,
      lv4_index_value(fn, lv4_u(op, "carrier")));
  return origin && hako_physical_input_domain(origin);
}

#include "hako_llvmc_ffi_lifecycle_v4_indexed_flow.inc"

/* Only the exact owning Birth field formal receives a native child. The
 * existing Birth flow still checks live actuals, one commit and Fault owner. */
static int lv4_direct_birth_formal(const hako_lv4_input* in,
    hako_lv4_function_index* callee, size_t ordinal, uint32_t* child) {
  if (!lv4_is(callee->function, "role", "birth_unit") ||
      !callee->receiver_object_set || !lv4_direct_layout(in, callee->receiver_object)) return 0;
  yyjson_val* rows = yyjson_obj_get(lv4_layout(in, callee->receiver_object), "owned_object_residences");
  size_t matches = 0;
  for (size_t i = 0; i < yyjson_arr_size(rows); i++) {
    yyjson_val* row = yyjson_arr_get(rows, i);
    uint32_t object = lv4_u(row, "child_object_id");
    if (lv4_direct_layout(in, object) && lv4_field_dependency_store_tuple(callee,
        callee->receiver_object, lv4_u(row, "field_ordinal"), object, (uint32_t)ordinal)) {
      *child = object; matches++;
    }
  }
  return matches == 1;
}

static int lv4_direct_scalar_boundaries(const hako_lv4_input* in) {
  if (!in->direct) return 1;
  for (size_t fi = 0; fi < in->index_count; fi++) {
    hako_lv4_function_index* fn = &in->index[fi];
    yyjson_val* params = yyjson_obj_get(fn->function, "params");
    for (size_t pi = 0; pi < yyjson_arr_size(params); pi++) {
      yyjson_val* view = yyjson_obj_get(yyjson_arr_get(params, pi), "object_view");
      if (yyjson_is_uint(view) && lv4_direct_layout(in, (uint32_t)yyjson_get_uint(view))) return 0;
    }
    if (fn->return_object_state == 2 && lv4_direct_layout(in, fn->return_object) &&
        !lv4_is(fn->function, "role", "ordinary_handle")) return 0;
    for (size_t bi = 0; bi < fn->block_count; bi++) {
      yyjson_val* term = lv4_term(fn->blocks[bi].block);
      if (!lv4_is(term, "op", "invoke")) continue;
      yyjson_val* op = yyjson_obj_get(term, "operation");
      if (!(lv4_is(op, "kind", "new_box") || lv4_is(op, "kind", "birth_call") ||
          lv4_is(op, "kind", "ordinary_call") || lv4_is(op, "kind", "field_get") ||
          lv4_is(op, "kind", "field_set") || lv4_is(op, "kind", "home_release") ||
          lv4_is(op, "kind", "home_release_if_live") || lv4_is(op, "kind", "reclaim_unpublished") ||
          hako_physical_counted_kind(yyjson_get_str(yyjson_obj_get(op, "kind"))) ||
          (in->counted_map && hako_physical_map_kind(yyjson_get_str(yyjson_obj_get(op, "kind")))) ||
          lv4_is(op, "kind", "object_end_if_owned") || lv4_is(op, "kind", "object_field_set") ||
          lv4_is(op, "kind", "object_field_borrow") || lv4_is(op, "kind", "object_field_release") ||
          lv4_is(op, "kind", "string_add") || lv4_is(op, "kind", "string_print") ||
          lv4_is(op, "kind", "string_end") || lv4_is(op, "kind", "script_arguments_new"))) return 0;
      if (lv4_is(op, "kind", "field_set") && lv4_direct_layout(in, lv4_u(op, "object_id")) &&
          !lv4_is(yyjson_obj_get(op, "exact_numeric_runtime_check"), "kind", "none")) return 0;
      if (lv4_is(op, "kind", "ordinary_call") || lv4_is(op, "kind", "birth_call")) {
        yyjson_val* call = yyjson_obj_get(op, "call");
        yyjson_val* args = yyjson_obj_get(call, "args");
        uint32_t target = lv4_u(call, "target");
        if (!target || target >= in->index_count) return 0;
        for (size_t ai = 0; ai < yyjson_arr_size(args); ai++) {
          yyjson_val* arg = yyjson_arr_get(args, ai);
          hako_lv4_value* actual = lv4_value_alias_root(fn, lv4_index_value(fn, lv4_u(arg, "value")));
          uint32_t child = 0;
          if (lv4_is(op, "kind", "birth_call") && lv4_direct_birth_formal(in, &in->index[target], ai, &child)) {
            if (actual && actual->kind == LV4_HANDLE && yyjson_is_uint(yyjson_obj_get(arg, "kind")) && lv4_u(arg, "kind") == 0 &&
                lv4_is(actual->instruction, "op", "const_null")) continue;
            if (!actual || !actual->object_id_set || actual->object_id != child ||
                !lv4_direct_layout(in, child) || !yyjson_is_uint(yyjson_obj_get(arg, "kind")) ||
                lv4_u(arg, "kind") != 3 || !lv4_birth_actual_object(in, fn, target, ai, actual, 0) ||
                !lv4_direct_initialized(in, fn, actual, lv4_u(fn->blocks[bi].block, "id"))) return 0;
          } else if (lv4_is(op, "kind", "ordinary_call") &&
              lv4_is(yyjson_arr_get(yyjson_obj_get(in->index[target].function, "params"), ai), "ownership", "take")) {
            yyjson_val* formal = yyjson_arr_get(yyjson_obj_get(in->index[target].function, "params"), ai);
            if (!lv4_is(formal, "representation", "i64") || !lv4_is(arg, "kind", "i64") ||
                !lv4_take_object_ready(in, fn, actual, lv4_u(formal, "object_id"), lv4_u(fn->blocks[bi].block, "id"))) return 0;
          } else if (actual && actual->object_id_set && lv4_direct_layout(in, actual->object_id)) return 0;
        }
      }
    }
  }
  return 1;
}

/* Whether the function needs a fault frame of its own: a row or terminator
   names one, or a row records a fault at a site. The process exit check
   records at the program's result site and is not counted here. */
static int lv4_needs_fault_frame(const hako_lv4_function_index* fn) {
  for (size_t bi = 0; bi < fn->block_count; bi++) {
    yyjson_val* rows = yyjson_obj_get(fn->blocks[bi].block, "instructions");
    for (size_t ri = 0; ri < yyjson_arr_size(rows); ri++) {
      yyjson_val* ins = yyjson_obj_get(yyjson_arr_get(rows, ri), "instruction");
      if (yyjson_obj_get(ins, "fault_frame") || yyjson_obj_get(ins, "site")) return 1;
    }
    if (yyjson_obj_get(lv4_term(fn->blocks[bi].block), "fault_frame")) return 1;
  }
  return 0;
}

static int lv4_indexed_admit(hako_lv4_input* in, char** error) {
  if (!lv4_index_open(in)) return 0;
  /* Every independent producer in every function precedes any dependent
   * Field classification or recursive owned-result correspondence. A caller
   * cannot demand class from a callee whose original producer is unseeded. */
  for (size_t fi = 0; fi < in->index_count; fi++) {
    hako_lv4_function_index* fn = &in->index[fi];
    for (size_t vi = 0; vi < fn->value_count; vi++) {
      hako_lv4_value* value = &fn->values[vi];
      if (lv4_is(value->instruction, "op", "object_field_get")) continue;
      if (!lv4_index_seed(in, fn, value)) return 0;
    }
  }
  /* Birth callers bind borrowed receivers; ordinary callees already carry the
   * prepared object identity in their physical function row. */
  for (size_t fi = 0; fi < in->index_count; fi++) {
    hako_lv4_function_index* caller = &in->index[fi];
    int ordinary = lv4_is_ordinary(caller->function);
    yyjson_val* blocks = hako_physical_blocks(caller->function);
    yyjson_arr_iter block_iter = yyjson_arr_iter_with(blocks);
    for (size_t bi = 0; yyjson_arr_iter_has_next(&block_iter); bi++) {
      yyjson_val* op = yyjson_obj_get(lv4_term(yyjson_arr_iter_next(&block_iter)), "operation");
      if (!lv4_is(op, "kind", "birth_call")) continue;
      int birth_caller = lv4_is(caller->function, "role", "birth_unit");
      if (fi && !ordinary && !birth_caller) return 0;
      yyjson_val* call = yyjson_obj_get(op, "call");
      uint32_t target = lv4_u(call, "target");
      hako_lv4_value* receiver = lv4_value_alias_root(caller,
          lv4_index_value(caller, lv4_u(call, "receiver")));
      if (!target || target >= in->index_count ||
          !lv4_is(in->index[target].function, "role", "birth_unit") ||
          !receiver || receiver->kind != LV4_HANDLE || !receiver->object_id_set ||
          receiver->origin < 0) return 0;
      hako_lv4_function_index* birth = &in->index[target];
      /* One birth unit may serve several provider sites (two fields can
         construct the same class): a repeat binding is admitted only when
         it restates the already-bound child object exactly. */
      if (birth->receiver_object_set) {
        if (birth->receiver_object != receiver->object_id) return 0;
        continue;
      }
      birth->receiver_object = receiver->object_id; birth->receiver_object_set = 1;
      for (size_t vi = 0; vi < birth->value_count; vi++)
        if (birth->values[vi].origin == -2) {
          birth->values[vi].object_id = receiver->object_id;
          birth->values[vi].object_id_set = receiver->object_id_set;
        }
    }
  }
  for (size_t fi = 0; fi < in->index_count; fi++)
    if (!lv4_index_kinds(in, &in->index[fi])) {
      if (in->index[fi].has_counted)
        set_err_owned(error, "[freeze:contract][published-lifecycle-v4/counted-slot-class]");
      return 0;
    }
  if (!lv4_index_owned_results(in) || !lv4_direct_scalar_boundaries(in)) return 0;
  lv4_close_readonly_graph(in);
  for (size_t fi = 0; fi < in->index_count; fi++) {
    hako_lv4_function_index* fn = &in->index[fi];
    size_t count = fn->block_count, frames = 0;
    hako_lv4_worklist work = {0};
    if (lv4_is(fn->function, "role", "birth_unit") && !fn->receiver_object_set) return 0;
    hako_lv4_block* entry = lv4_index_block(fn, lv4_u(fn->function, "entry"));
    for (size_t bi = 0; bi < count; bi++) {
      yyjson_val* rows = yyjson_obj_get(fn->blocks[bi].block, "instructions");
      for (size_t ri = 0; ri < yyjson_arr_size(rows); ri++)
        frames += lv4_is(yyjson_obj_get(yyjson_arr_get(rows, ri), "instruction"), "op", "fault_frame_enter");
      yyjson_val* term = lv4_term(fn->blocks[bi].block);
      if (lv4_operation_result(yyjson_obj_get(term, "operation")) != LV4_BAD) {
        uint32_t id = fn->blocks[bi].id, normal = lv4_u(term, "normal");
        size_t projections = 0;
        if (lv4_pred_count(fn, normal) != 1) return 0;
        for (size_t vi = 0; vi < fn->value_count; vi++) {
          yyjson_val* ins = fn->values[vi].instruction;
          projections += lv4_is(ins, "op", "invoke_normal_result") && lv4_u(ins, "invoke_block") == id;
        }
        if (projections != 1) return 0;
      }
    }
    /* Root initializes its frame. A root with no enter is admitted only when
       it needs no frame of its own; its process entry then initializes the
       frame once for the exit check. A Unit root holds a frame only when
       it needs one. A Birth with no frame uses may omit the borrowed-frame
       projection; SSA validation still rejects undefined uses. */
    if (frames && !fi && lv4_is(fn->function, "role", "root_unit") && !lv4_needs_fault_frame(fn)) return 0;
    if (!entry || frames > 1 || (!fi && frames != 1 && (frames || lv4_needs_fault_frame(fn))) ||
        lv4_pred_count(fn, entry->id)) return 0;
    if (!fi) in->root_frame_at_entry = frames == 0;
    if (!lv4_declared_read_effects(fn)) return 0;
    if (!lv4_work_open(&work, count, lv4_map_support_stride(fn), entry->ordinal)) return 0;
    for (size_t vi = 0; vi < fn->value_count; vi++) {
      hako_lv4_value* value = &fn->values[vi];
      if (lv4_owned_parameter_object(in, fn, value))
        work.states[entry->ordinal * work.stride + (size_t)value->origin] = LV4_LIVE;
    }
    int valid = 1;
    size_t failed_block = entry->ordinal;
    const char* failed_phase = "flow";
    while (valid == 1 && work.pending) {
      size_t bi = work.queue[work.head]; work.head = (work.head + 1) % work.count;
      work.queued[bi] = 0; work.pending--;
      failed_block = bi;
      valid = lv4_indexed_flow_block(in, fi, bi, &work);
    }
    if (valid == LV4_FLOW_RECEIVER_MISMATCH) {
      if (getenv("HAKO_PHYSICAL_DEBUG")) {
        const char* name = yyjson_get_str(yyjson_obj_get(fn->function, "name"));
        char* json = yyjson_val_write(lv4_term(fn->blocks[failed_block].block), 0, NULL);
        fprintf(stderr, "[lifecycle-v4-receiver-mismatch] function=%zu name=%s block=%u %s\n", fi,
            name ? name : "?", fn->blocks[failed_block].id, json ? json : "?");
        free(json);
      }
      lv4_work_close(&work);
      return valid;
    }
    for (size_t bi = 0; valid && bi < count; bi++) if (work.faults[bi] < 0) {
      failed_block = bi; failed_phase = "unreachable"; valid = 0;
    }
    if (work.counted_error) failed_phase = work.counted_error;
    lv4_work_close(&work);
    if (!valid) {
      char message[320];
      const char* name = yyjson_get_str(yyjson_obj_get(fn->function, "name"));
      const char* op = yyjson_get_str(yyjson_obj_get(lv4_term(fn->blocks[failed_block].block), "op"));
      const char* kind = yyjson_get_str(yyjson_obj_get(yyjson_obj_get(lv4_term(fn->blocks[failed_block].block), "operation"), "kind"));
      snprintf(message, sizeof(message),
          "[freeze:contract][published-lifecycle-v4/unsupported-cohort] function=%zu name=%.120s block=%u phase=%s terminator=%.40s operation=%.40s",
          fi, name ? name : "<invalid>", fn->blocks[failed_block].id, failed_phase, op ? op : "<invalid>", kind ? kind : "-");
      if (getenv("HAKO_PHYSICAL_DEBUG")) {
        char* json = yyjson_val_write(lv4_term(fn->blocks[failed_block].block), 0, NULL);
        char* edges = yyjson_val_write(yyjson_obj_get(fn->blocks[failed_block].block, "edges"), 0, NULL);
        fprintf(stderr, "[lifecycle-v4-refused] %s edges=%s\n", json ? json : "?", edges ? edges : "?");
        free(json); free(edges);
      }
      set_err_owned(error, message);
      return 0;
    }
  }
  return 1;
}

#include "hako_llvmc_ffi_lifecycle_v4_dispatch_admission.inc"

static int lv4_admit(yyjson_val* root, hako_lv4_input* out, char** error) {
  int result;
  out->root = root; out->functions = yyjson_obj_get(root, "functions");
  out->dispatch = yyjson_obj_get(root, "dynamic_dispatch");
  out->native = yyjson_obj_get(root, "runtime_requirements") != NULL;
  out->result_site = yyjson_get_uint(yyjson_obj_get(root, "process_result_site"));
  out->profile = lv4_u(root, "storage_profile");
  out->direct = out->profile == 3;
  const char* observe = getenv("NYASH_PERF_COUNTERS");
  out->observe_objects = observe && (!strcmp(observe, "1") || !strcmp(observe, "on") ||
      !strcmp(observe, "true") || !strcmp(observe, "yes"));
  if (out->direct) out->profile = 1; /* Explicit fallback store for unselected IDs, never selected pointers. */
  for (size_t fi = 0; fi < yyjson_arr_size(out->functions); fi++) {
    yyjson_val* blocks = hako_physical_blocks(yyjson_arr_get(out->functions, fi));
    yyjson_arr_iter block_iter = yyjson_arr_iter_with(blocks);
    for (size_t bi = 0; yyjson_arr_iter_has_next(&block_iter); bi++) {
      yyjson_val* op = yyjson_obj_get(lv4_term(yyjson_arr_iter_next(&block_iter)), "operation");
      if (hako_physical_counted_map_new(op)) out->counted_map = 1;
      if (hako_physical_counted_array_new(op)) out->counted_array = 1;
      if (lv4_is(op, "kind", NYRT_MAP_COUNTED_READ_OPERATION_V1) || lv4_is(op, "kind", NYRT_MAP_COUNTED_INSTALL_OPERATION_V1))
        out->counted_map_residence = 1;
    }
  }
  if (out->counted_map_residence && !out->counted_map)
    return set_err_owned(error, "[freeze:contract][published-lifecycle-v4/counted-map-residence]");
  if (out->counted_map && (out->native || out->dispatch || out->profile != 1))
    return set_err_owned(error, "[freeze:contract][published-lifecycle-v4/counted-map-placement]");
  if (out->counted_array && (out->native || out->dispatch || out->profile != 1))
    return set_err_owned(error, "[freeze:contract][published-lifecycle-v4/counted-slot-class]");
  result = out->native ? lv4_native_admit(out) : lv4_indexed_admit(out, error);
  if (result) {
    if (out->dispatch && !lv4_dispatch_admit(out))
      return set_err_owned(error, "[freeze:contract][published-lifecycle-v4/dynamic-dispatch]");
    if (result == LV4_FLOW_RECEIVER_MISMATCH)
      return set_err_owned(error,
          "[freeze:contract][published-lifecycle-v4/receiver-object-mismatch]");
    return 0;
  }
  if (error && *error) return -1;
  return set_err_owned(error, "[freeze:contract][published-lifecycle-v4/unsupported-cohort]");
}
