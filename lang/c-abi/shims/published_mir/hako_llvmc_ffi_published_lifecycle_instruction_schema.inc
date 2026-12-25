/* Scalar acquisition keeps the existing checked runtime tag numbers. */
static int hako_physical_materialization_scalar_tag(yyjson_val* scalar) {
  if (hako_physical_string(yyjson_obj_get(scalar, "kind"), "null")) return NYRT_DYNAMIC_TAG_NULL_V1;
  if (hako_physical_string(yyjson_obj_get(scalar, "kind"), "i64")) return NYRT_DYNAMIC_TAG_I64_V1;
  if (hako_physical_string(yyjson_obj_get(scalar, "kind"), "bool")) return NYRT_DYNAMIC_TAG_BOOL_V1;
  if (hako_physical_string(yyjson_obj_get(scalar, "kind"), "static_text")) return NYRT_DYNAMIC_TAG_TEXT_V1;
  return -1;
}

typedef enum {
  HAKO_COUNTED_OBJECT,
  HAKO_COUNTED_MAP,
  HAKO_COUNTED_ARRAY,
} hako_counted_target;

static hako_counted_target hako_physical_counted_target(yyjson_val* op) {
  yyjson_val* builtin = yyjson_obj_get(op, "builtin_target");
  if (hako_physical_string(builtin, "map")) return HAKO_COUNTED_MAP;
  if (hako_physical_string(builtin, "array")) return HAKO_COUNTED_ARRAY;
  return HAKO_COUNTED_OBJECT;
}

static int hako_physical_counted_map_target(yyjson_val* op) {
  return hako_physical_counted_target(op) == HAKO_COUNTED_MAP;
}
static int hako_physical_counted_kind(const char* kind) {
  return kind && (!strcmp(kind, "counted_box_retain") || !strcmp(kind, "counted_box_release"));
}

static int hako_physical_text_read_has_from(yyjson_val* row) {
  yyjson_val* op = yyjson_obj_get(row, "op");
  return hako_physical_string(op, "string_index_of_from") ||
      hako_physical_string(op, "string_last_index_of_from");
}

/* Normal Text read arity is an ISA query, never source-law permission. */
static size_t hako_physical_text_read_arity(yyjson_val* row) {
  yyjson_val* op = row ? yyjson_obj_get(row, "op") : NULL;
  return hako_physical_string(op, "string_length") ? 1 :
      hako_physical_string(op, "string_index_of") || hako_physical_string(op, "string_compare") ||
      hako_physical_string(op, "string_last_index_of") || hako_physical_string(op, "string_contains") ||
      hako_physical_text_read_has_from(row) ? 2 : 0;
}
static yyjson_val* hako_physical_text_read_operand(yyjson_val* row, size_t role) {
  int comparison = hako_physical_string(yyjson_obj_get(row, "op"), "string_compare");
  return yyjson_obj_get(row, comparison ? (role ? "right" : "left") : (role ? "needle" : "value"));
}

/* Operation and instruction schema within the existing physical-v2 owner. */
/* A typed nullable read needs the exact owned field/child layout tuple. */
static int hako_physical_owned_object_borrow_field(yyjson_val* layouts,
    uint32_t object, uint32_t field, uint32_t child) {
  size_t found = 0;
  for (size_t i = 0; i < yyjson_arr_size(layouts); i++) {
    yyjson_val* layout = yyjson_arr_get(layouts, i);
    if (yyjson_get_uint(yyjson_obj_get(layout, "object_id")) != object) continue;
    yyjson_val* rows = yyjson_obj_get(layout, "owned_object_residences");
    for (size_t j = 0; j < yyjson_arr_size(rows); j++) {
      yyjson_val* row = yyjson_arr_get(rows, j);
      if (yyjson_get_uint(yyjson_obj_get(row, "field_ordinal")) == field &&
          yyjson_get_uint(yyjson_obj_get(row, "child_object_id")) == child) found++;
    }
  }
  return found == 1 && hako_physical_field_storage(layouts, object, field) == HAKO_LLVMC_LIFECYCLE_STORAGE_I64;
}
/* One physical String classification/operand table, shared by all consumers. */
static int hako_physical_string_result(const char* kind) {
  if (!kind) return 0;
  if (!strcmp(kind, "string_add") || !strcmp(kind, "string_substring") || !strcmp(kind, "string_materialize") || !strcmp(kind, "string_field_materialize")) return 1;
  if (!strcmp(kind, "string_compare")) return 3; /* Bool, never I64 */
  return 0;
}
static int hako_physical_string_kind(const char* kind) {
  return hako_physical_string_result(kind) || (kind && (!strcmp(kind, "string_print") || !strcmp(kind, "string_end") || !strcmp(kind, "string_end_if_owned")));
}
static int hako_physical_array_text_write(yyjson_val* op) {
  yyjson_val* kind = yyjson_obj_get(op, "kind");
  return (hako_physical_string(kind, "array_append") ||
          hako_physical_string(kind, "array_indexed_write")) &&
      hako_physical_string(yyjson_obj_get(op, "representation"), "text");
}
static size_t hako_physical_string_operand_count(yyjson_val* op) {
  const char* kind = yyjson_get_str(yyjson_obj_get(op, "kind"));
  if (hako_physical_array_text_write(op) || hako_physical_map_field_text_access(op)) return 1;
  if (kind && !strcmp(kind, "dynamic_add")) return 2;
  if (!hako_physical_string_kind(kind) || !strcmp(kind, "string_end") || !strcmp(kind, "string_end_if_owned") || !strcmp(kind, "string_field_materialize")) return 0;
  if (!strcmp(kind, "string_substring")) return 3;
  return !strcmp(kind, "string_add") || !strcmp(kind, "string_compare") ? 2 : 1;
}
static yyjson_val* hako_physical_string_operand_at(yyjson_val* op, size_t ordinal) {
  const char* kind = yyjson_get_str(yyjson_obj_get(op, "kind"));
  if (hako_physical_map_field_text_access(op)) return ordinal ? NULL : yyjson_obj_get(op, "key");
  if (kind && !strcmp(kind, "string_substring"))
    return yyjson_obj_get(op, ordinal == 0 ? "value" : ordinal == 1 ? "start" : ordinal == 2 ? "end" : "");
  const char* field = kind && (!strcmp(kind, "string_add") || !strcmp(kind, "string_compare") || !strcmp(kind, "dynamic_add")) ? (ordinal ? "right" : "left") : "value";
  return yyjson_obj_get(op, field);
}
/* The source-selected contract also names the borrowed operand. */
static int hako_physical_equality_dynamic_side(yyjson_val* instruction) {
  yyjson_val* contract = yyjson_obj_get(instruction, "contract");
  if (hako_physical_string(contract, "dynamic_scalar_equality_lhs")) return 0;
  if (hako_physical_string(contract, "dynamic_scalar_equality_rhs")) return 1;
  return -1;
}

/* One comparison spelling/opcode table shared by validation and emission. */
static int hako_physical_string_comparison(yyjson_val* operation) {
  yyjson_val* value = yyjson_obj_get(operation, "comparison");
  const char* comparison = yyjson_is_str(value) && yyjson_get_len(value) == 2 ? yyjson_get_str(value) : NULL;
  static const char* const names[] = {"eq", "ne", "lt", "le", "gt", "ge"};
  if (comparison) for (int i = 0; i < 6; i++) if (!strcmp(comparison, names[i])) return i;
  return -1;
}
static int hako_physical_string_operand(yyjson_val* function, yyjson_val* operand,
    uint32_t block, uint32_t index, int text_only, int allow_dynamic, int allow_carrier) {
  static const char* const text[] = {"kind", "utf8"};
  static const char* const value_keys[] = {"kind", "value"};
  uint32_t value;
  if (hako_physical_string(yyjson_obj_get(operand, "kind"), "static_text"))
    return hako_physical_exact_keys(operand, text, 2) && yyjson_is_str(yyjson_obj_get(operand, "utf8"));
  if (hako_physical_string(yyjson_obj_get(operand, "kind"), "tagged_dynamic"))
    return allow_dynamic && hako_physical_exact_keys(operand, value_keys, 2) &&
      hako_physical_u32(yyjson_obj_get(operand, "value"), &value) &&
      hako_physical_value_available_at(function, value, block, index);
  if (hako_physical_string(yyjson_obj_get(operand, "kind"), "dynamic_carrier"))
    return allow_carrier && hako_physical_exact_keys(operand, value_keys, 2) &&
      hako_physical_u32(yyjson_obj_get(operand, "value"), &value) &&
      hako_physical_value_available_at(function, value, block, index);
  return (hako_physical_string(yyjson_obj_get(operand, "kind"), "text_operand") ||
      hako_physical_string(yyjson_obj_get(operand, "kind"), "owned_string") ||
      hako_physical_string(yyjson_obj_get(operand, "kind"), "borrowed_text") ||
      (!text_only && (hako_physical_string(yyjson_obj_get(operand, "kind"), "normal_integer") ||
          hako_physical_string(yyjson_obj_get(operand, "kind"), "normal_bool") ||
          hako_physical_string(yyjson_obj_get(operand, "kind"), "normal_float")))) &&
      hako_physical_exact_keys(operand, value_keys, 2) &&
      hako_physical_u32(yyjson_obj_get(operand, "value"), &value) &&
      hako_physical_value_available_at(function, value, block, index);
}

/* Opaque Dynamic call operands keep their source-issued class. In particular,
 * an opaque carrier is never accepted as a tagged kind/payload pair. */
static int hako_physical_dynamic_operand(yyjson_val* function, yyjson_val* operand,
    uint32_t block, uint32_t index) {
  static const char* const null_keys[] = {"kind"};
  static const char* const value_keys[] = {"kind", "value"};
  uint32_t value;
  if (hako_physical_string(yyjson_obj_get(operand, "kind"), "null"))
    return hako_physical_exact_keys(operand, null_keys, 1);
  if (!(hako_physical_string(yyjson_obj_get(operand, "kind"), "integer") ||
      hako_physical_string(yyjson_obj_get(operand, "kind"), "bool") ||
      hako_physical_string(yyjson_obj_get(operand, "kind"), "tagged_dynamic") ||
      hako_physical_string(yyjson_obj_get(operand, "kind"), "dynamic_carrier") ||
      hako_physical_string(yyjson_obj_get(operand, "kind"), "borrowed_typed_object"))) return 0;
  return hako_physical_exact_keys(operand, value_keys, 2) &&
      hako_physical_u32(yyjson_obj_get(operand, "value"), &value) &&
      hako_physical_value_available_at(function, value, block, index);
}

static int hako_physical_result_operation(yyjson_val* op, int native) {
  const char* kind = yyjson_get_str(yyjson_obj_get(op, "kind"));
  if (!kind) return 0;
  if (!native && !strcmp(kind, "plugin_invoke"))
    return yyjson_get_uint(yyjson_obj_get(op, "role")) != HAKO_PLUGIN_RELEASE;
  if (hako_physical_string_result(kind)) return 1;
  if (!strcmp(kind, "dynamic_invoke") || !strcmp(kind, "dynamic_array_get") || !strcmp(kind, "dynamic_carrier_integer") ||
      !strcmp(kind, "dynamic_carrier_sub_i64") || !strcmp(kind, "dynamic_borrowed_integer") ||
      !strcmp(kind, "dynamic_materialize_borrowed") || !strcmp(kind, "dynamic_add") || !strcmp(kind, "dynamic_truthy")) return 1;
  if (!native && (!strcmp(kind, "shared_new") || !strcmp(kind, "shared_clone") || !strcmp(kind, "shared_borrow"))) return 1;
  if (native) return !strcmp(kind, "array_new");
  if (!strcmp(kind, "field_get") || !strcmp(kind, "object_field_borrow")) return 1;
  /* `array_new` outside the native lane is the proven provider `new
     ArrayBox()` inside a birth unit — its normal result is the store's
     installed handle. */
  return !strcmp(kind, "script_arguments_new") || !strcmp(kind, "new_box") || !strcmp(kind, "array_new") || !strcmp(kind, "map_new") ||
      !strcmp(kind, "map_prepare_key") || (!strcmp(kind, "map_install_indexed") || !strcmp(kind, "map_install_value")) ||
      !strcmp(kind, "map_install_text") || !strcmp(kind, "map_install_empty_array") ||
      !strcmp(kind, "map_install_borrowed_array") || !strcmp(kind, NYRT_MAP_COUNTED_INSTALL_OPERATION_V1) ||
      !strcmp(kind, "map_checked_get") || !strcmp(kind, NYRT_MAP_COUNTED_READ_OPERATION_V1) || !strcmp(kind, "map_array_length") || !strcmp(kind, "map_field_has") ||
      !strcmp(kind, "map_field_keys") || !strcmp(kind, "map_field_get_indexed") || !strcmp(kind, "map_field_install_indexed") || !strcmp(kind, "map_field_delete_indexed") || !strcmp(kind, "map_array_index_map") ||
      !strcmp(kind, "map_get_text") || !strcmp(kind, "array_owned_get") ||
      (!strcmp(kind, "ordinary_call") && !hako_physical_string(yyjson_obj_get(op, "result"), "unit"));
}

/* The check is explicit physical policy. Canonical declaration/contract
 * agreement remains the Rust issuer's responsibility, not a C name lookup. */
static int hako_physical_field_range_check(yyjson_val* check) {
  static const char* const none[] = {"kind"};
  static const char* const range[] = {"kind", "declared_type"};
  if (hako_physical_string(yyjson_obj_get(check, "kind"), "none"))
    return hako_physical_exact_keys(check, none, 1);
  return hako_physical_string(yyjson_obj_get(check, "kind"), "dynamic_integer_range") &&
      hako_physical_exact_keys(check, range, 2) &&
      hako_physical_string(yyjson_obj_get(check, "declared_type"), "usize");
}

/* The one classification of a dynamic field_set: its (transaction, value_tag,
 * residence) triple. 0 is any other triple (invalid). `*object` receives the
 * residence object id for an Object/NullableObject Home. The numeric values are
 * the emitter's `initialize` codes (1 I64, 2 Map, 3 Text, 5 Array, 6 Object). */
enum {
  HAKO_DYN_STORE_NONE = 0,
  HAKO_DYN_STORE_I64_INIT = 1,
  HAKO_DYN_STORE_MAP_INIT = 2,
  HAKO_DYN_STORE_TEXT_INIT = 3,
  HAKO_DYN_STORE_ARRAY_INIT = 5,
  HAKO_DYN_STORE_OBJECT_INIT = 6,
  HAKO_DYN_STORE_I64_REPLACE = 7,
  HAKO_DYN_STORE_TEXT_REPLACE = 8
};

static int hako_physical_dynamic_store_kind(yyjson_val* op, uint32_t* object) {
  uint32_t ignored = 0;
  if (!object) object = &ignored;
  yyjson_val* transaction = yyjson_obj_get(op, "transaction");
  yyjson_val* tag = yyjson_obj_get(op, "value_tag");
  yyjson_val* residence = yyjson_obj_get(op, "residence");
  int null_id = yyjson_is_null(yyjson_obj_get(op, "residence_object_id"));
  int initialize = hako_physical_string(transaction, "dynamic_value_initialize");
  if (!initialize && !hako_physical_string(transaction, "dynamic_value_replace")) return HAKO_DYN_STORE_NONE;
  if (hako_physical_string(tag, "i64") && hako_physical_string(residence, "none") && null_id)
    return initialize ? HAKO_DYN_STORE_I64_INIT : HAKO_DYN_STORE_I64_REPLACE;
  if (hako_physical_string(tag, "text") && hako_physical_string(residence, "text_home") && null_id)
    return initialize ? HAKO_DYN_STORE_TEXT_INIT : HAKO_DYN_STORE_TEXT_REPLACE;
  if (!initialize) return HAKO_DYN_STORE_NONE;
  if (hako_physical_string(tag, "map") && hako_physical_string(residence, "map_home") && null_id)
    return HAKO_DYN_STORE_MAP_INIT;
  if (hako_physical_string(tag, "array") && hako_physical_string(residence, "empty_array_home") && null_id)
    return HAKO_DYN_STORE_ARRAY_INIT;
  if ((hako_physical_string(tag, "object") || hako_physical_string(tag, "nullable_object")) &&
      hako_physical_string(residence, "object_home") && hako_physical_u32(yyjson_obj_get(op, "residence_object_id"), object))
    return HAKO_DYN_STORE_OBJECT_INIT;
  return HAKO_DYN_STORE_NONE;
}

/* A Text replacement takes the exact owned pair on both operation exits. */
static int hako_physical_text_field_replace(yyjson_val* op) {
  return hako_physical_dynamic_store_kind(op, NULL) == HAKO_DYN_STORE_TEXT_REPLACE;
}

static int hako_physical_validate_operation(yyjson_val* function, yyjson_val* functions,
    yyjson_val* layouts, yyjson_val* operation, uint32_t block, uint32_t index, int native) {
  static const char* const call_keys[] = {"kind", "call"};
  static const char* const ordinary_keys[] = {"kind", "call", "result"};
  static const char* const new_keys[] = {"kind", "object_id", "site"};
  static const char* const field_keys[] = {"kind", "object_id", "field_ordinal", "base", "value", "site", "exact_numeric_runtime_check"};
  static const char* const dynamic_value_field_keys[] = {"kind", "object_id", "field_ordinal", "base", "value", "site", "exact_numeric_runtime_check", "transaction", "value_tag", "residence", "residence_object_id"};
  static const char* const dynamic_access_keys[] = {"kind", "object_id", "field_ordinal", "base", "site", "transaction"};
  static const char* const field_access_keys[] = {"kind", "object_id", "field_ordinal", "base", "site"};
  static const char* const object_field_release_keys[] = {"kind", "object_id", "field_ordinal", "base", "child_object_id", "site"};
  static const char* const object_field_set_keys[] = {"kind", "object_id", "field_ordinal", "base", "value", "child_object_id", "site"};
  static const char* const object_value_keys[] = {"kind", "object_id", "value", "site"};
  const char* kind = operation ? yyjson_get_str(yyjson_obj_get(operation, "kind")) : NULL;
  uint32_t object_id, ordinal, value;
  if (!kind) return 0;
  if (!strcmp(kind, "plugin_invoke")) {
    static const char* const keys[] = {"kind", "role", "declaration", "receiver", "arguments", "site"};
    uint32_t role;
    yyjson_val* receiver = yyjson_obj_get(operation, "receiver");
    yyjson_val* arguments = yyjson_obj_get(operation, "arguments");
    return !native && hako_physical_exact_keys(operation, keys, 6) &&
        hako_physical_u32(yyjson_obj_get(operation, "role"), &role) &&
        role >= HAKO_PLUGIN_BIRTH && role <= HAKO_PLUGIN_RELEASE &&
        hako_physical_u32(yyjson_obj_get(operation, "declaration"), NULL) &&
        hako_physical_u64(yyjson_obj_get(operation, "site"), NULL) &&
        yyjson_is_arr(arguments) && !yyjson_arr_size(arguments) &&
        (role == HAKO_PLUGIN_BIRTH ? yyjson_is_null(receiver) :
         hako_physical_u32(receiver, &value) &&
         hako_physical_value_available_at(function, value, block, index));
  }
  if (!strcmp(kind, "string_field_materialize"))
    return !native && hako_physical_exact_keys(operation, field_access_keys, 5) &&
        hako_physical_u32(yyjson_obj_get(operation, "object_id"), &object_id) &&
        hako_physical_u32(yyjson_obj_get(operation, "field_ordinal"), &ordinal) &&
        hako_physical_u32(yyjson_obj_get(operation, "base"), &value) &&
        hako_physical_value_available_at(function, value, block, index) &&
        hako_physical_u64(yyjson_obj_get(operation, "site"), NULL) &&
        hako_physical_field_storage(layouts, object_id, ordinal) == HAKO_LLVMC_LIFECYCLE_STORAGE_DYNAMIC;
  if (!strcmp(kind, "dynamic_invoke")) {
    static const char* const keys[] = {"kind", "selector", "receiver", "arguments", "site"};
    yyjson_val* arguments = yyjson_obj_get(operation, "arguments");
    if (native || !hako_physical_exact_keys(operation, keys, 5) ||
        !yyjson_is_str(yyjson_obj_get(operation, "selector")) ||
        !yyjson_get_len(yyjson_obj_get(operation, "selector")) ||
        !hako_physical_dynamic_operand(function, yyjson_obj_get(operation, "receiver"), block, index) ||
        !yyjson_is_arr(arguments) || !hako_physical_u64(yyjson_obj_get(operation, "site"), NULL)) return 0;
    static const char* const text_keys[] = {"kind", "operand"};
    for (size_t i = 0; i < yyjson_arr_size(arguments); i++) {
      yyjson_val* arg = yyjson_arr_get(arguments, i);
      if (hako_physical_string(yyjson_obj_get(arg, "kind"), "borrowed_text")) {
        if (!hako_physical_exact_keys(arg, text_keys, 2) ||
            !hako_physical_string_operand(function, yyjson_obj_get(arg, "operand"), block, index, 1, 0, 0)) return 0;
      } else if (!hako_physical_dynamic_operand(function, arg, block, index)) return 0;
    }
    return 1;
  }
  if (!strcmp(kind, "dynamic_array_get")) {
    static const char* const keys[] = {"kind", "array", "index", "site"};
    uint32_t array_value, index_value;
    return !native && hako_physical_exact_keys(operation, keys, 4) &&
        hako_physical_u32(yyjson_obj_get(operation, "array"), &array_value) &&
        hako_physical_u32(yyjson_obj_get(operation, "index"), &index_value) &&
        hako_physical_value_available_at(function, array_value, block, index) &&
        hako_physical_value_available_at(function, index_value, block, index) &&
        hako_physical_u64(yyjson_obj_get(operation, "site"), NULL);
  }
  if (!strcmp(kind, "dynamic_carrier_integer") || !strcmp(kind, "dynamic_carrier_end") || !strcmp(kind, "dynamic_truthy")) {
    static const char* const keys[] = {"kind", "carrier", "site"};
    return !native && hako_physical_exact_keys(operation, keys, 3) &&
        hako_physical_u32(yyjson_obj_get(operation, "carrier"), &value) &&
        hako_physical_value_available_at(function, value, block, index) &&
        hako_physical_u64(yyjson_obj_get(operation, "site"), NULL);
  }
  if (!strcmp(kind, "dynamic_materialize_borrowed")) {
    yyjson_val* scalar = yyjson_obj_get(operation, "scalar");
    if (scalar) {
      static const char* const keys[] = {"kind", "scalar", "site"};
      static const char* const scalar_keys[] = {"kind", "value"};
      return !native && hako_physical_exact_keys(operation, keys, 3) &&
          hako_physical_exact_keys(scalar, scalar_keys, 2) &&
          hako_physical_materialization_scalar_tag(scalar) >= 0 &&
          hako_physical_u32(yyjson_obj_get(scalar, "value"), &value) &&
          hako_physical_value_available_at(function, value, block, index) &&
          hako_physical_u64(yyjson_obj_get(operation, "site"), NULL);
    }
  }
  if (!strcmp(kind, "dynamic_borrowed_integer") || !strcmp(kind, "dynamic_materialize_borrowed")) {
    static const char* const keys[] = {"kind", "tagged", "site"};
    return !native && hako_physical_exact_keys(operation, keys, 3) &&
        hako_physical_u32(yyjson_obj_get(operation, "tagged"), &value) &&
        hako_physical_value_available_at(function, value, block, index) &&
        hako_physical_u64(yyjson_obj_get(operation, "site"), NULL);
  }
  if (!strcmp(kind, "dynamic_carrier_sub_i64")) {
    static const char* const keys[] = {"kind", "carrier", "rhs", "site"};
    uint32_t carrier, rhs;
    return !native && hako_physical_exact_keys(operation, keys, 4) &&
        hako_physical_u32(yyjson_obj_get(operation, "carrier"), &carrier) &&
        hako_physical_u32(yyjson_obj_get(operation, "rhs"), &rhs) &&
        hako_physical_value_available_at(function, carrier, block, index) &&
        hako_physical_value_available_at(function, rhs, block, index) &&
        hako_physical_u64(yyjson_obj_get(operation, "site"), NULL);
  }
  if (!strcmp(kind, "dynamic_add")) {
    static const char* const keys[] = {"kind", "left", "right", "site"};
    return !native && hako_physical_exact_keys(operation, keys, 4) &&
        hako_physical_u64(yyjson_obj_get(operation, "site"), NULL) &&
        hako_physical_string_operand(function, yyjson_obj_get(operation, "left"), block, index, 0, 1, 1) &&
        hako_physical_string_operand(function, yyjson_obj_get(operation, "right"), block, index, 0, 1, 1);
  }
  if (!strcmp(kind, "string_compare")) {
    static const char* const keys[] = {"kind", "comparison", "left", "right", "site"};
    yyjson_val* left = yyjson_obj_get(operation, "left");
    yyjson_val* right = yyjson_obj_get(operation, "right");
    int left_tagged = hako_physical_string(yyjson_obj_get(left, "kind"), "tagged_dynamic");
    int right_tagged = hako_physical_string(yyjson_obj_get(right, "kind"), "tagged_dynamic");
    return hako_physical_exact_keys(operation, keys, 5) && hako_physical_string_comparison(operation) >= 0 &&
        hako_physical_u64(yyjson_obj_get(operation, "site"), NULL) &&
        !(left_tagged && right_tagged) &&
        !(left_tagged && hako_physical_string(yyjson_obj_get(right, "kind"), "dynamic_carrier")) &&
        !(right_tagged && hako_physical_string(yyjson_obj_get(left, "kind"), "dynamic_carrier")) &&
        hako_physical_string_operand(function, left, block, index, 1, 1, 1) &&
        hako_physical_string_operand(function, right, block, index, 1, 1, 1);
  }
  if (!strcmp(kind, "string_add")) {
    static const char* const keys[] = {"kind", "left", "right", "site"};
    return hako_physical_exact_keys(operation, keys, 4) &&
        hako_physical_u64(yyjson_obj_get(operation, "site"), NULL) &&
        hako_physical_string_operand(function, yyjson_obj_get(operation, "left"), block, index, 1, 0, 0) &&
        hako_physical_string_operand(function, yyjson_obj_get(operation, "right"), block, index, 0, 1, 1);
  }
  if (!strcmp(kind, "string_materialize") || !strcmp(kind, "string_substring")) {
    static const char* const read[] = {"kind", "value", "site"};
    static const char* const slice[] = {"kind", "value", "start", "end", "site"};
    int substring = !strcmp(kind, "string_substring");
    if (!hako_physical_exact_keys(operation, substring ? slice : read,
        substring ? 5 : 3) || !hako_physical_u64(yyjson_obj_get(operation, "site"), NULL)) return 0;
    for (size_t role = 0; role < hako_physical_string_operand_count(operation); role++) {
      int text_only = !substring || role == 0;
      int allow_dynamic = !substring || role > 0;
      yyjson_val* operand = hako_physical_string_operand_at(operation, role);
      if (substring && role == 2 && yyjson_is_null(operand)) continue;
      if (!hako_physical_string_operand(function, operand, block, index,
          text_only, allow_dynamic, !strcmp(kind, "string_materialize"))) return 0;
    }
    return 1;
  }
  if (!strcmp(kind, "string_print") || !strcmp(kind, "string_end") || !strcmp(kind, "string_end_if_owned")) {
    static const char* const keys[] = {"kind", "value", "site"};
    if (!hako_physical_exact_keys(operation, keys, 3) ||
        !hako_physical_u64(yyjson_obj_get(operation, "site"), NULL)) return 0;
    return !strcmp(kind, "string_print")
        ? hako_physical_string_operand(function, yyjson_obj_get(operation, "value"), block, index, 0, 0, 1)
        : hako_physical_u32(yyjson_obj_get(operation, "value"), &value) &&
            hako_physical_value_available_at(function, value, block, index);
  }
  if (!strcmp(kind, "shared_new") || !strcmp(kind, "shared_clone") || !strcmp(kind, "shared_borrow") || !strcmp(kind, "shared_release")) {
    static const char* const keys[] = {"kind", "value", "object_id", "profile", "abi", "end", "site"};
    return !native && hako_physical_exact_keys(operation, keys, 7)
        && hako_physical_u64(yyjson_obj_get(operation, "site"), NULL)
        && hako_physical_u32(yyjson_obj_get(operation, "object_id"), &object_id)
        && hako_physical_layout_has_object(layouts, object_id)
        && hako_physical_string(yyjson_obj_get(operation, "profile"), "thread_local_v1")
        && yyjson_is_uint(yyjson_obj_get(operation, "abi")) && yyjson_get_uint(yyjson_obj_get(operation, "abi")) == 1
        && yyjson_is_arr(yyjson_obj_get(operation, "end"))
        && hako_physical_u32(yyjson_obj_get(operation, "value"), &value)
        && hako_physical_value_available_at(function, value, block, index);
  }
  if (!strcmp(kind, "array_owned_claim") || !strcmp(kind, "array_owned_append") ||
      !strcmp(kind, "array_owned_get") || !strcmp(kind, "array_owned_end")) {
    static const char* const holder[] = {"kind", "array", "object_id", "nullable", "site"};
    static const char* const append[] = {"kind", "array", "object_id", "nullable", "site", "value"};
    static const char* const get[] = {"kind", "array", "object_id", "nullable", "site", "index"};
    static const char* const map_holder[] = {"kind", "array", "builtin_target", "nullable", "site"};
    static const char* const map_append[] = {"kind", "array", "builtin_target", "nullable", "site", "value"};
    static const char* const map_get[] = {"kind", "array", "builtin_target", "nullable", "site", "index"};
    int push = !strcmp(kind, "array_owned_append"), read = !strcmp(kind, "array_owned_get");
    int map = hako_physical_counted_map_target(operation);
    /* A counted Array's child slots are claimed and appended, never read. */
    int array = hako_physical_counted_target(operation) == HAKO_COUNTED_ARRAY;
    int end = !strcmp(kind, "array_owned_end"), builtin = map || array;
    const char* const* keys = builtin ? (push ? map_append : read ? map_get : map_holder) :
        (push ? append : read ? get : holder);
    if (native || !hako_physical_exact_keys(operation, keys, push || read ? 6 : 5) ||
        !hako_physical_u64(yyjson_obj_get(operation, "site"), NULL) ||
        (array && (read || end || yyjson_is_true(yyjson_obj_get(operation, "nullable")))) ||
        (!builtin && (!hako_physical_u32(yyjson_obj_get(operation, "object_id"), &object_id) ||
         !hako_physical_layout_has_object(layouts, object_id))) ||
        !yyjson_is_bool(yyjson_obj_get(operation, "nullable")) ||
        !hako_physical_u32(yyjson_obj_get(operation, "array"), &value) ||
        !hako_physical_value_available_at(function, value, block, index)) return 0;
    return !(push || read) ||
        (hako_physical_u32(yyjson_obj_get(operation, push ? "value" : "index"), &value) &&
         hako_physical_value_available_at(function, value, block, index));
  }
  if (!strcmp(kind, "array_carrier_claim") || !strcmp(kind, "array_carrier_end")) {
    static const char* const holder[] = {"kind", "array", "site"};
    return !native && hako_physical_exact_keys(operation, holder, 3) &&
        hako_physical_u64(yyjson_obj_get(operation, "site"), NULL) &&
        hako_physical_u32(yyjson_obj_get(operation, "array"), &value) &&
        hako_physical_value_available_at(function, value, block, index);
  }
  if (hako_physical_map_kind(kind))
    return !native && hako_physical_map_operation(function, layouts, operation, block, index);
  if (!strcmp(kind, "array_indexed_write")) {
    /* A checked Set or Insert at a written index; both edges are explicit
       and the kernel records bounds/element faults at this site. A Set may
       also borrow a Text pair or a Dynamic carrier. */
    static const char* const keys[] = {"kind", "action", "array", "index", "value", "representation", "site"};
    yyjson_val* action = yyjson_obj_get(operation, "action");
    return !native && hako_physical_exact_keys(operation, keys, 7) &&
        (hako_physical_string(action, "set") || hako_physical_string(action, "insert")) &&
        (hako_physical_string(yyjson_obj_get(operation, "representation"), "i64") ||
         (hako_physical_string(action, "set") &&
          (hako_physical_array_text_write(operation) ||
           hako_physical_string(yyjson_obj_get(operation, "representation"), "dynamic") ||
           hako_physical_string(yyjson_obj_get(operation, "representation"), "bool") ||
           hako_physical_string(yyjson_obj_get(operation, "representation"), "f64") ||
           hako_physical_string(yyjson_obj_get(operation, "representation"), "null")))) &&
        hako_physical_u64(yyjson_obj_get(operation, "site"), NULL) &&
        hako_physical_u32(yyjson_obj_get(operation, "array"), &value) &&
        hako_physical_value_available_at(function, value, block, index) &&
        hako_physical_u32(yyjson_obj_get(operation, "index"), &value) &&
        hako_physical_value_available_at(function, value, block, index) &&
        (hako_physical_array_text_write(operation)
            ? hako_physical_string_operand(function,
                  yyjson_obj_get(operation, "value"), block, index, 1, 0, 0)
            : hako_physical_u32(yyjson_obj_get(operation, "value"), &value) &&
                  hako_physical_value_available_at(function, value, block, index));
  }
  if (!strcmp(kind, "array_append")) {
    static const char* const keys[] = {"kind", "array", "value", "representation", "site"};
    yyjson_val* repr = yyjson_obj_get(operation, "representation");
    if (!hako_physical_exact_keys(operation, keys, 5) ||
        !hako_physical_u64(yyjson_obj_get(operation, "site"), NULL) ||
        !hako_physical_u32(yyjson_obj_get(operation, "array"), &value) ||
        !hako_physical_value_available_at(function, value, block, index)) return 0;
    if (hako_physical_array_text_write(operation))
      return !native && hako_physical_string_operand(function,
          yyjson_obj_get(operation, "value"), block, index, 1, 0, 0);
    return hako_physical_u32(yyjson_obj_get(operation, "value"), &value) &&
        hako_physical_value_available_at(function, value, block, index) &&
        (hako_physical_string(repr, "i64") || hako_physical_string(repr, "bool") ||
         hako_physical_string(repr, "f64") ||
         (!native && (hako_physical_string(repr, "dynamic") || hako_physical_string(repr, "null"))));
  }
  if (native) {
    static const char* const array_new[] = {"kind", "site"};
    static const char* const claim[] = {"kind", "array", "element_tag", "site"};
    if (!hako_physical_u64(yyjson_obj_get(operation, "site"), NULL)) return 0;
    if (hako_physical_string(yyjson_obj_get(operation, "kind"), "array_new"))
      return hako_physical_exact_keys(operation, array_new, 2);
    if (!hako_physical_u32(yyjson_obj_get(operation, "array"), &value) ||
        !hako_physical_value_available_at(function, value, block, index)) return 0;
    if (hako_physical_string(yyjson_obj_get(operation, "kind"), "array_claim"))
      return hako_physical_exact_keys(operation, claim, 4) &&
          hako_physical_u32(yyjson_obj_get(operation, "element_tag"), &ordinal) &&
          ordinal >= 1 && ordinal <= 7;
    return 0;
  }
  if (!strcmp(kind, "script_arguments_new")) {
    static const char* const keys[] = {"kind", "values", "site"};
    yyjson_val* values = yyjson_obj_get(operation, "values");
    if (native || !hako_physical_exact_keys(operation, keys, 3) || !yyjson_is_arr(values) ||
        !hako_physical_u64(yyjson_obj_get(operation, "site"), NULL) ||
        !(hako_physical_string(yyjson_obj_get(function, "role"), "root_i64") ||
          hako_physical_unit_root(function)) ||
        !hako_physical_u32(yyjson_obj_get(function, "entry"), &value) || value != block) return 0;
    for (size_t i = 0; i < yyjson_arr_size(values); i++)
      if (!yyjson_is_str(yyjson_arr_get(values, i))) return 0;
    return 1;
  }
  if (strcmp(kind, "array_new") == 0) {
    static const char* const array_new_keys[] = {"kind", "site"};
    /* A provider `new ArrayBox()` inside a birth unit rides the same
       checked allocation op; the produced lease is consumed by the
       following field store or released by a residence step. */
    int direct = hako_physical_counted_array_new(operation);
    return (direct ? !native && hako_physical_exact_keys_with(operation, array_new_keys, 2, "placement")
                   : hako_physical_exact_keys(operation, array_new_keys, 2)) &&
        hako_physical_u64(yyjson_obj_get(operation, "site"), NULL);
  }
  if (strcmp(kind, "birth_call") == 0)
    return hako_physical_exact_keys(operation, call_keys, 2) && hako_physical_validate_call(function, functions, yyjson_obj_get(operation, "call"), block, index);
  if (strcmp(kind, "ordinary_call") == 0) {
    yyjson_val* result = yyjson_obj_get(operation, "result");
    static const char* const borrowed_keys[] = {"kind", "call", "result", "result_formal_ordinal"};
    static const char* const read_keys[] = {"kind", "call", "result", "result_formal_ordinal", "result_read"};
    static const char* const receiver_read_keys[] = {"kind", "call", "result", "result_support", "result_read"};
    int receiver_result = hako_physical_result_receiver(operation);
    int read_result = yyjson_obj_get(operation, "result_read") != NULL;
    static const char* const slot_keys[] = {"kind", "call", "result", "result_support"};
    int slot_result = yyjson_obj_get(operation, "result_support") != NULL;
    int borrowed = hako_physical_string(result, "borrowed_nullable_handle") ||
        hako_physical_string(result, "mixed_handle");
    if (read_result && ((slot_result && !receiver_result) || !yyjson_is_true(yyjson_obj_get(operation, "result_read")) ||
        !hako_physical_string(result, "borrowed_nullable_handle"))) return 0;
    yyjson_val* cleanup = yyjson_obj_get(operation, "text_argument_cleanup");
    static const char* const text_keys[] = {"kind", "call", "result", "text_argument_cleanup"};
    if (cleanup) {
      if (native || !hako_physical_string(result, "text") || !yyjson_is_arr(cleanup) || !yyjson_arr_size(cleanup)) return 0;
      for (size_t i = 0; i < yyjson_arr_size(cleanup); i++) {
        uint32_t value;
        if (!hako_physical_u32(yyjson_arr_get(cleanup, i), &value) ||
            !hako_physical_value_available_at(function, value, block, index)) return 0;
        for (size_t j = 0; j < i; j++)
          if (yyjson_get_uint(yyjson_arr_get(cleanup, j)) == value) return 0;
      }
    }
    uint32_t support = 0, declared = 0;
    const char* want_role = hako_physical_ordinary_result_role(result);
    /* This structural pair is corroborated again by indexed flow. Neither
       classifier may silently fill an unknown result with the i64 role. */
    yyjson_val* call = yyjson_obj_get(operation, "call");
    return hako_physical_exact_keys(operation, read_result ? (receiver_result ? receiver_read_keys : read_keys) : cleanup ? text_keys : borrowed ? (slot_result ? slot_keys : borrowed_keys) : ordinary_keys, read_result ? 5 : cleanup || borrowed ? 4 : 3) && want_role &&
        hako_physical_validate_ordinary_call(function, functions, call, block, index, want_role) &&
        (yyjson_is_true(yyjson_obj_get(operation, "result_read")) ==
            yyjson_is_true(yyjson_obj_get(yyjson_arr_get(functions,
                yyjson_get_uint(yyjson_obj_get(call, "target"))), "result_read"))) &&
        (!borrowed || (slot_result ?
            hako_physical_string(result, "borrowed_nullable_handle") &&
            (receiver_result ? hako_physical_result_receiver(yyjson_arr_get(functions,
                yyjson_get_uint(yyjson_obj_get(call, "target")))) :
            hako_physical_result_slot_equal(operation, yyjson_arr_get(functions,
                yyjson_get_uint(yyjson_obj_get(call, "target"))))) : (hako_physical_u32(yyjson_obj_get(operation, "result_formal_ordinal"), &support) &&
            hako_physical_u32(yyjson_obj_get(yyjson_arr_get(functions,
                yyjson_get_uint(yyjson_obj_get(call, "target"))), "result_formal_ordinal"), &declared) &&
            support == declared)));
  }
  if (strcmp(kind, "new_box") == 0)
    return hako_physical_exact_keys(operation, new_keys, 3) && hako_physical_u32(yyjson_obj_get(operation, "object_id"), &object_id) && hako_physical_u64(yyjson_obj_get(operation, "site"), NULL) && hako_physical_layout_has_object(layouts, object_id);
  if (strcmp(kind, "object_field_borrow") == 0) {
    static const char* const keys[] = {"kind", "object_id", "field_ordinal", "base", "expected_object_id", "nullable", "site"};
    uint32_t child;
    return !native && hako_physical_exact_keys(operation, keys, 7) &&
        yyjson_is_bool(yyjson_obj_get(operation, "nullable")) &&
        hako_physical_u32(yyjson_obj_get(operation, "object_id"), &object_id) &&
        hako_physical_u32(yyjson_obj_get(operation, "field_ordinal"), &ordinal) &&
        hako_physical_u32(yyjson_obj_get(operation, "base"), &value) &&
        hako_physical_value_available_at(function, value, block, index) &&
        hako_physical_u32(yyjson_obj_get(operation, "expected_object_id"), &child) &&
        hako_physical_layout_has_object(layouts, child) &&
        (hako_physical_field_storage(layouts, object_id, ordinal) == HAKO_LLVMC_LIFECYCLE_STORAGE_DYNAMIC ||
         hako_physical_owned_object_borrow_field(layouts, object_id, ordinal, child)) &&
        hako_physical_u64(yyjson_obj_get(operation, "site"), NULL);
  }
  if (strcmp(kind, "field_get") == 0)
    return !native && hako_physical_exact_keys(operation, field_access_keys, 5) &&
        hako_physical_u32(yyjson_obj_get(operation, "object_id"), &object_id) &&
        hako_physical_u32(yyjson_obj_get(operation, "field_ordinal"), &ordinal) &&
        hako_physical_u32(yyjson_obj_get(operation, "base"), &value) &&
        hako_physical_value_available_at(function, value, block, index) &&
        hako_physical_u64(yyjson_obj_get(operation, "site"), NULL) &&
        hako_physical_layout_has_field(layouts, object_id, ordinal);
  if (strcmp(kind, "field_set") == 0 || strcmp(kind, "field_residence_release") == 0) {
    int write = strcmp(kind, "field_set") == 0;
    int dynamic = yyjson_obj_get(operation, "transaction") != NULL;
    yyjson_val* transaction = yyjson_obj_get(operation, "transaction");
    int dynamic_value = write &&
        (hako_physical_string(transaction, "dynamic_value_initialize") ||
         hako_physical_string(transaction, "dynamic_value_replace"));
    if (native || !hako_physical_exact_keys(operation,
        dynamic ? (write ? dynamic_value_field_keys : dynamic_access_keys) : (write ? field_keys : field_access_keys),
        dynamic ? (write ? 11 : 6) : (write ? 7 : 5)) ||
        !hako_physical_u32(yyjson_obj_get(operation, "object_id"), &object_id) ||
        !hako_physical_u32(yyjson_obj_get(operation, "field_ordinal"), &ordinal) ||
        !hako_physical_u32(yyjson_obj_get(operation, "base"), &value) ||
        !hako_physical_value_available_at(function, value, block, index) ||
        !hako_physical_u64(yyjson_obj_get(operation, "site"), NULL) ||
        hako_physical_field_storage(layouts, object_id, ordinal) !=
            (dynamic ? HAKO_LLVMC_LIFECYCLE_STORAGE_DYNAMIC : HAKO_LLVMC_LIFECYCLE_STORAGE_I64)) return 0;
    if (dynamic && !(write ? dynamic_value : hako_physical_string(transaction, "take_dynamic"))) return 0;
    if (dynamic_value) {
      uint32_t child_object = 0;
      int store = hako_physical_dynamic_store_kind(operation, &child_object);
      if (store == HAKO_DYN_STORE_NONE) return 0;
      if (store == HAKO_DYN_STORE_OBJECT_INIT && !hako_physical_layout_has_object(layouts, child_object)) return 0;
    }
    if (!write) return hako_physical_drain_matches(layouts, operation);
    yyjson_val* range = yyjson_obj_get(operation, "exact_numeric_runtime_check");
    return hako_physical_field_range_check(range) &&
        (!dynamic || hako_physical_string(yyjson_obj_get(range, "kind"), "none")) &&
        hako_physical_u32(yyjson_obj_get(operation, "value"), &value) &&
        hako_physical_value_available_at(function, value, block, index);
  }
  if (strcmp(kind, "object_field_release") == 0) {
    uint32_t child_id;
    return hako_physical_exact_keys(operation, object_field_release_keys, 6) &&
        hako_physical_drain_matches(layouts, operation) &&
        hako_physical_u32(yyjson_obj_get(operation, "object_id"), &object_id) &&
        hako_physical_u32(yyjson_obj_get(operation, "field_ordinal"), &ordinal) &&
        hako_physical_u32(yyjson_obj_get(operation, "base"), &value) &&
        hako_physical_value_available_at(function, value, block, index) &&
        hako_physical_u64(yyjson_obj_get(operation, "site"), NULL) &&
        hako_physical_field_storage(layouts, object_id, ordinal) == HAKO_LLVMC_LIFECYCLE_STORAGE_I64 &&
        hako_physical_u32(yyjson_obj_get(operation, "child_object_id"), &child_id) &&
        hako_physical_layout_has_object(layouts, child_id);
  }
  if (strcmp(kind, "object_field_set") == 0) {
    uint32_t child_id;
    return hako_physical_exact_keys(operation, object_field_set_keys, 7) &&
        hako_physical_u32(yyjson_obj_get(operation, "object_id"), &object_id) &&
        hako_physical_u32(yyjson_obj_get(operation, "field_ordinal"), &ordinal) &&
        hako_physical_u32(yyjson_obj_get(operation, "base"), &value) &&
        hako_physical_value_available_at(function, value, block, index) &&
        hako_physical_u32(yyjson_obj_get(operation, "value"), &value) &&
        hako_physical_value_available_at(function, value, block, index) &&
        hako_physical_u64(yyjson_obj_get(operation, "site"), NULL) &&
        hako_physical_field_storage(layouts, object_id, ordinal) == HAKO_LLVMC_LIFECYCLE_STORAGE_I64 &&
        hako_physical_u32(yyjson_obj_get(operation, "child_object_id"), &child_id) &&
        hako_physical_layout_has_object(layouts, child_id);
  }
  if (hako_physical_counted_kind(kind)) {
    hako_counted_target target = hako_physical_counted_target(operation);
    int builtin = target != HAKO_COUNTED_OBJECT;
    const char* const keys[] = {"kind", builtin ? "builtin_target" : "object_id", "value", "nullable", "site", "end"};
    int release = !strcmp(kind, "counted_box_release");
    return !native && hako_physical_exact_keys(operation, keys, release ? 6 : 5) &&
        (target != HAKO_COUNTED_ARRAY || yyjson_is_false(yyjson_obj_get(operation, "nullable"))) &&
        (builtin ? (!release || yyjson_arr_size(yyjson_obj_get(operation, "end")) == 0)
          : hako_physical_u32(yyjson_obj_get(operation, "object_id"), &object_id) &&
            hako_physical_layout_has_object(layouts, object_id)) &&
        hako_physical_u32(yyjson_obj_get(operation, "value"), &value) &&
        hako_physical_value_available_at(function, value, block, index) &&
        yyjson_is_bool(yyjson_obj_get(operation, "nullable")) &&
        hako_physical_u64(yyjson_obj_get(operation, "site"), NULL) &&
        (!release || yyjson_is_arr(yyjson_obj_get(operation, "end")));
  }
  if (!strcmp(kind, "object_end_if_owned")) {
    static const char* const end_keys[] = {"kind", "object_id", "value", "end", "site"};
    return !native && hako_physical_exact_keys(operation, end_keys, 5) &&
        hako_physical_u32(yyjson_obj_get(operation, "object_id"), &object_id) &&
        hako_physical_layout_has_object(layouts, object_id) &&
        hako_physical_u32(yyjson_obj_get(operation, "value"), &value) &&
        hako_physical_value_available_at(function, value, block, index) &&
        hako_physical_u64(yyjson_obj_get(operation, "site"), NULL) &&
        yyjson_is_arr(yyjson_obj_get(operation, "end"));
  }
  if (strcmp(kind, "home_release") == 0 || strcmp(kind, "home_release_if_live") == 0 ||
      strcmp(kind, "reclaim_unpublished") == 0)
    return hako_physical_exact_keys(operation, object_value_keys, 4) && hako_physical_u32(yyjson_obj_get(operation, "object_id"), &object_id) && hako_physical_u32(yyjson_obj_get(operation, "value"), &value) && hako_physical_u64(yyjson_obj_get(operation, "site"), NULL) && hako_physical_layout_has_object(layouts, object_id) && hako_physical_value_available_at(function, value, block, index);
  return 0;
}

/* Div is the selected positive literal profile, not a constant evaluator. */
static int hako_physical_positive_divisor(yyjson_val* function, uint32_t value) {
  if (hako_physical_value_def_count(function, value) != 1) return 0;
  yyjson_val* blocks = hako_physical_blocks(function);
  yyjson_arr_iter block_iter = yyjson_arr_iter_with(blocks);
  for (size_t bi = 0; yyjson_arr_iter_has_next(&block_iter); bi++) {
    yyjson_val* rows = yyjson_obj_get(yyjson_arr_iter_next(&block_iter), "instructions");
    for (size_t i = 0; i < yyjson_arr_size(rows); i++) {
      yyjson_val* ins = yyjson_obj_get(yyjson_arr_get(rows, i), "instruction");
      uint32_t dst;
      if (hako_physical_u32(hako_physical_instruction_dst(ins), &dst) && dst == value) {
        yyjson_val* literal = yyjson_obj_get(ins, "value");
        return hako_physical_string(yyjson_obj_get(ins, "op"), "const_i64") &&
            hako_physical_i64(literal) && yyjson_get_sint(literal) > 0;
      }
    }
  }
  return 0;
}

static int hako_physical_validate_instruction(yyjson_val* function, yyjson_val* functions,
    yyjson_val* layouts, yyjson_val* instruction, int terminal, const char* frame_mode,
    uint32_t current_block, uint32_t current_index, int native) {
  static const char* const const_i64[] = {"op", "dst", "value"};
  static const char* const const_unit[] = {"op", "dst"};
  static const char* const binary[] = {"op", "dst", "lhs", "rhs"};
  static const char* const compare[] = {"op", "dst", "lhs", "rhs", "predicate"};
  static const char* const copy[] = {"op", "dst", "src"};
  static const char* const phi[] = {"op", "dst", "inputs"};
  static const char* const field_get[] = {"op", "dst", "base", "object_id", "field_ordinal"};
  static const char* const invoke[] = {"op", "operation", "fault_frame", "normal", "fault"};
  static const char* const normal_result[] = {"op", "invoke_block", "dst"};
  static const char* const return_fault[] = {"op", "fault_frame"};
  static const char* const frame_enter[] = {"op", "dst", "mode"};
  static const char* const branch[] = {"op", "condition", "then", "else", "then_args", "else_args"};
  static const char* const jump[] = {"op", "target", "args"};
  static const char* const ret[] = {"op", "value"};
  static const char* const birth[] = {"op", "call"};
  const char* op = instruction ? yyjson_get_str(yyjson_obj_get(instruction, "op")) : NULL;
  uint32_t a, b, c;
  if (!op) return 0;
  if (native && !hako_physical_text_read_arity(instruction) && strcmp(op, "const_i64") && strcmp(op, "const_bool") &&
      strcmp(op, "const_f64_bits") && strcmp(op, "const_unit") &&
      strcmp(op, "copy") && strcmp(op, "fault_frame_enter") &&
      strcmp(op, "invoke") && strcmp(op, "invoke_normal_result") &&
      strcmp(op, "array_residence_release") && strcmp(op, "string_residence_install") && strcmp(op, "branch") && strcmp(op, "jump") &&
      strcmp(op, "return") && strcmp(op, "return_fault")) return 0;
  if (terminal && strcmp(op, "invoke") && strcmp(op, "branch") && strcmp(op, "jump") && strcmp(op, "return") && strcmp(op, "return_fault")) return 0;
  if (!terminal && (!strcmp(op, "invoke") || !strcmp(op, "branch") || !strcmp(op, "jump") || !strcmp(op, "return") || !strcmp(op, "return_fault"))) return 0;
  if (!strcmp(op, "const_f64_bits")) {
    static const char* const keys[] = {"op", "dst", "bits"};
    return hako_physical_exact_keys(instruction, keys, 3) &&
        hako_physical_u32(yyjson_obj_get(instruction, "dst"), &a) &&
        hako_physical_u64(yyjson_obj_get(instruction, "bits"), NULL);
  }
  if (!strcmp(op, "string_residence_install") && yyjson_obj_get(instruction, "returning")) {
    static const char* const keys[] = {"op", "value", "returning"};
    return !native && hako_physical_exact_keys(instruction, keys, 3) &&
        yyjson_is_true(yyjson_obj_get(instruction, "returning")) &&
        hako_physical_u32(yyjson_obj_get(instruction, "value"), &a) &&
        hako_physical_value_available_at(function, a, current_block, current_index);
  }
  if (!strcmp(op, "string_residence_install") && yyjson_obj_get(instruction, "replaces")) {
    static const char* const keys[] = {"op", "value", "replaces"};
    return hako_physical_exact_keys(instruction, keys, 3) &&
        hako_physical_u32(yyjson_obj_get(instruction, "value"), &a) &&
        hako_physical_u32(yyjson_obj_get(instruction, "replaces"), &b) && a != b &&
        hako_physical_value_available_at(function, a, current_block, current_index) &&
        hako_physical_value_available_at(function, b, current_block, current_index);
  }
  if (!strcmp(op, "array_residence_release") || !strcmp(op, "string_residence_install"))
    return hako_physical_exact_keys(instruction, ret, 2) &&
        hako_physical_u32(yyjson_obj_get(instruction, "value"), &a) &&
        hako_physical_value_available_at(function, a, current_block, current_index);
  if (!strcmp(op, "const_i64")) return hako_physical_exact_keys(instruction, const_i64, 3) && hako_physical_u32(yyjson_obj_get(instruction, "dst"), &a) && hako_physical_i64(yyjson_obj_get(instruction, "value"));
  if (!strcmp(op, "const_bool")) return hako_physical_exact_keys(instruction, const_i64, 3) && hako_physical_u32(yyjson_obj_get(instruction, "dst"), &a) && yyjson_is_bool(yyjson_obj_get(instruction, "value"));
  if (!strcmp(op, "const_string")) return hako_physical_exact_keys(instruction, const_i64, 3) && hako_physical_u32(yyjson_obj_get(instruction, "dst"), &a) && yyjson_is_str(yyjson_obj_get(instruction, "value"));
  if (!strcmp(op, "const_unit")) return hako_physical_exact_keys(instruction, const_unit, 2) && hako_physical_u32(yyjson_obj_get(instruction, "dst"), &a);
  /* The nullable-result null sentinel: an i64 slot carrying Void(0), emitted
     only inside `ordinary_nullable_handle` callees by the flow admission. */
  if (!strcmp(op, "const_null")) return hako_physical_exact_keys(instruction, const_unit, 2) && hako_physical_u32(yyjson_obj_get(instruction, "dst"), &a);
  if (!strcmp(op, "sub") || !strcmp(op, "div") || !strcmp(op, "mod")) {
    return hako_physical_exact_keys(instruction, binary, 4) &&
        hako_physical_u32(yyjson_obj_get(instruction, "dst"), &a) &&
        hako_physical_u32(yyjson_obj_get(instruction, "lhs"), &b) &&
        hako_physical_u32(yyjson_obj_get(instruction, "rhs"), &c) &&
        hako_physical_value_available_at(function, b, current_block, current_index) &&
        hako_physical_value_available_at(function, c, current_block, current_index) &&
        (!strcmp(op, "sub") || hako_physical_positive_divisor(function, c));
  }
  if (!strcmp(op, "add") || !strcmp(op, "mul")) return hako_physical_exact_keys(instruction, binary, 4) && hako_physical_u32(yyjson_obj_get(instruction, "dst"), &a) && hako_physical_u32(yyjson_obj_get(instruction, "lhs"), &b) && hako_physical_u32(yyjson_obj_get(instruction, "rhs"), &c) && hako_physical_value_available_at(function, b, current_block, current_index) && hako_physical_value_available_at(function, c, current_block, current_index);
  if (!strcmp(op, "compare")) {
    const char* p = yyjson_get_str(yyjson_obj_get(instruction, "predicate"));
    yyjson_val* contract = yyjson_obj_get(instruction, "contract");
    static const char* const dynamic_compare[] = {"op", "dst", "lhs", "rhs", "predicate", "contract"};
    int keys = contract
        ? hako_physical_equality_dynamic_side(instruction) >= 0 && p &&
            (!strcmp(p, "eq") || !strcmp(p, "ne")) &&
            hako_physical_exact_keys(instruction, dynamic_compare, 6)
        : hako_physical_exact_keys(instruction, compare, 5);
    return keys && p && (!strcmp(p, "eq") || !strcmp(p, "ne") || !strcmp(p, "slt") ||
        !strcmp(p, "sle") || !strcmp(p, "sgt") || !strcmp(p, "sge")) &&
        hako_physical_u32(yyjson_obj_get(instruction, "dst"), &a) &&
        hako_physical_u32(yyjson_obj_get(instruction, "lhs"), &b) &&
        hako_physical_u32(yyjson_obj_get(instruction, "rhs"), &c) &&
        hako_physical_value_available_at(function, b, current_block, current_index) &&
        hako_physical_value_available_at(function, c, current_block, current_index);
  }
  /* The borrowed/null equality: source order is preserved in lhs/rhs and
     the flow admission verifies exactly one side is the const_null
     producer — the row itself only pins the eq/ne predicate and shape. */
  if (!strcmp(op, "borrowed_null_compare")) {
    const char* p = yyjson_get_str(yyjson_obj_get(instruction, "predicate"));
    return p && (!strcmp(p, "eq") || !strcmp(p, "ne")) &&
        hako_physical_exact_keys(instruction, compare, 5) &&
        hako_physical_u32(yyjson_obj_get(instruction, "dst"), &a) &&
        hako_physical_u32(yyjson_obj_get(instruction, "lhs"), &b) &&
        hako_physical_u32(yyjson_obj_get(instruction, "rhs"), &c) &&
        hako_physical_value_available_at(function, b, current_block, current_index) &&
        hako_physical_value_available_at(function, c, current_block, current_index);
  }
  if (!strcmp(op, "keep_alive")) {
    static const char* const keys[] = {"op", "values"};
    yyjson_val* values = yyjson_obj_get(instruction, "values");
    if (!hako_physical_exact_keys(instruction, keys, 2) || !yyjson_is_arr(values)) return 0;
    for (size_t i = 0; i < yyjson_arr_size(values); i++) {
      if (!hako_physical_u32(yyjson_arr_get(values, i), &a) ||
          !hako_physical_value_available_at(function, a, current_block, current_index)) return 0;
    }
    return 1; /* SSA liveness hint, never runtime lease permission. */
  }
  if (!strcmp(op, "copy")) return hako_physical_exact_keys(instruction, copy, 3) && hako_physical_u32(yyjson_obj_get(instruction, "dst"), &a) && hako_physical_u32(yyjson_obj_get(instruction, "src"), &b) && hako_physical_value_available_at(function, b, current_block, current_index);
  if (!strcmp(op, "phi")) {
    yyjson_val* inputs = yyjson_obj_get(instruction, "inputs"); size_t i;
    if (!hako_physical_exact_keys(instruction, phi, 3) || !hako_physical_u32(yyjson_obj_get(instruction, "dst"), &a) || !hako_physical_phi_predecessors_exact(function, current_block, inputs)) return 0;
    for (i = 0; i < yyjson_arr_size(inputs); i++) { yyjson_val* item = yyjson_arr_get(inputs, i); static const char* const keys[] = {"block", "value"};
      if (!hako_physical_exact_keys(item, keys, 2) || !hako_physical_u32(yyjson_obj_get(item, "block"), &b) || !hako_physical_block_has_edge_to(function, b, current_block) || !hako_physical_u32(yyjson_obj_get(item, "value"), &c) || !hako_physical_value_available_on_edge(function, c, b)) return 0; }
    return 1;
  }
  if (!strcmp(op, "object_field_get")) return hako_physical_exact_keys(instruction, field_get, 5) && hako_physical_u32(yyjson_obj_get(instruction, "dst"), &a) && hako_physical_u32(yyjson_obj_get(instruction, "base"), &b) && hako_physical_value_available_at(function, b, current_block, current_index) && hako_physical_u32(yyjson_obj_get(instruction, "object_id"), &b) && hako_physical_u32(yyjson_obj_get(instruction, "field_ordinal"), &c) && hako_physical_field_storage(layouts, b, c) == HAKO_LLVMC_LIFECYCLE_STORAGE_I64;
  if (!strcmp(op, "field_set")) {
    static const char* const keys[] = {"op", "base", "object_id", "field_ordinal",
        "value", "site", "exact_numeric_runtime_check"};
    if (!hako_physical_exact_keys(instruction, keys, 7) ||
        !hako_physical_u32(yyjson_obj_get(instruction, "base"), &a) ||
        !hako_physical_value_available_at(function, a, current_block, current_index) ||
        !hako_physical_u32(yyjson_obj_get(instruction, "value"), &c) ||
        !hako_physical_value_available_at(function, c, current_block, current_index) ||
        !hako_physical_u32(yyjson_obj_get(instruction, "object_id"), &b) ||
        !hako_physical_u32(yyjson_obj_get(instruction, "field_ordinal"), &a) ||
        hako_physical_field_storage(layouts, b, a) != HAKO_LLVMC_LIFECYCLE_STORAGE_I64 ||
        !hako_physical_u64(yyjson_obj_get(instruction, "site"), NULL))
      return 0;
    return hako_physical_field_range_check(yyjson_obj_get(instruction, "exact_numeric_runtime_check"));
  }
  if (!strcmp(op, "array_set")) {
    /* A routed `.set` element write: the array operand is a slot-loaded
       handle lane, index and value are committed i64 payloads, and the
       kernel records bounds/element faults at this exact site. */
    static const char* const keys[] = {"op", "array", "index", "value", "site"};
    return hako_physical_exact_keys(instruction, keys, 5) &&
        hako_physical_u32(yyjson_obj_get(instruction, "array"), &a) &&
        hako_physical_value_available_at(function, a, current_block, current_index) &&
        hako_physical_u32(yyjson_obj_get(instruction, "index"), &b) &&
        hako_physical_value_available_at(function, b, current_block, current_index) &&
        hako_physical_u32(yyjson_obj_get(instruction, "value"), &c) &&
        hako_physical_value_available_at(function, c, current_block, current_index) &&
        hako_physical_u64(yyjson_obj_get(instruction, "site"), NULL);
  }
  if (hako_physical_text_read_arity(instruction)) {
    static const char* const keys[] = {"op", "dst", "value", "needle", "from"};
    static const char* const compare_keys[] = {"op", "dst", "comparison", "left", "right"};
    int comparison = hako_physical_string(yyjson_obj_get(instruction, "op"), "string_compare");
    int has_from = hako_physical_text_read_has_from(instruction);
    size_t arity = hako_physical_text_read_arity(instruction);
    if (!hako_physical_exact_keys(instruction, comparison ? compare_keys : keys, comparison ? 5 : 2 + arity + has_from) ||
        (comparison && hako_physical_string_comparison(instruction) < 0) ||
        !hako_physical_u32(yyjson_obj_get(instruction, "dst"), &a)) return 0;
    if (has_from && (!hako_physical_u32(yyjson_obj_get(instruction, "from"), &a) ||
        !hako_physical_value_available_at(function, a, current_block, current_index))) return 0;
    for (size_t i = 0; i < arity; i++)
      if (!hako_physical_string_operand(function, hako_physical_text_read_operand(instruction, i),
          current_block, current_index, 1, 0, 0)) return 0;
    return 1;
  }
  if (!strcmp(op, "array_length")) {
    static const char* const keys[] = {"op", "array", "dst"};
    return hako_physical_exact_keys(instruction, keys, 3) &&
        hako_physical_u32(yyjson_obj_get(instruction, "array"), &a) &&
        hako_physical_value_available_at(function, a, current_block, current_index) &&
        hako_physical_u32(yyjson_obj_get(instruction, "dst"), &c);
  }
  if (!strcmp(op, "array_get")) {
    /* A routed `.get` element read: the array operand is the same
       slot-loaded handle lane and the index a committed i64 — the emitted
       call returns the i64-or-handle carrier (miss → the lane's null
       sentinel 0), so the row carries no diagnostic site. */
    static const char* const keys[] = {"op", "array", "index", "dst"};
    return hako_physical_exact_keys(instruction, keys, 4) &&
        hako_physical_u32(yyjson_obj_get(instruction, "array"), &a) &&
        hako_physical_value_available_at(function, a, current_block, current_index) &&
        hako_physical_u32(yyjson_obj_get(instruction, "index"), &b) &&
        hako_physical_value_available_at(function, b, current_block, current_index) &&
        hako_physical_u32(yyjson_obj_get(instruction, "dst"), &c);
  }
  if (!strcmp(op, "invoke")) return hako_physical_exact_keys(instruction, invoke, 5) && hako_physical_u32(yyjson_obj_get(instruction, "fault_frame"), &a) && hako_physical_frame_mode(function, a, frame_mode) && hako_physical_value_available_at(function, a, current_block, current_index) && hako_physical_u32(yyjson_obj_get(instruction, "normal"), &b) && hako_physical_has_block(function, b) && hako_physical_u32(yyjson_obj_get(instruction, "fault"), &c) && hako_physical_has_block(function, c) && hako_physical_validate_operation(function, functions, layouts, yyjson_obj_get(instruction, "operation"), current_block, current_index, native);
  if (!strcmp(op, "invoke_normal_result")) { yyjson_val* invoke;
    return hako_physical_exact_keys(instruction, normal_result, 3) && hako_physical_u32(yyjson_obj_get(instruction, "invoke_block"), &a) && hako_physical_u32(yyjson_obj_get(instruction, "dst"), &b) && (invoke = hako_physical_block_invoke_terminator(function, a)) && hako_physical_u32(yyjson_obj_get(invoke, "normal"), &c) && c == current_block && hako_physical_result_operation(yyjson_obj_get(invoke, "operation"), native);
  }
  if (!strcmp(op, "fault_frame_enter")) return hako_physical_exact_keys(instruction, frame_enter, 3) && hako_physical_u32(yyjson_obj_get(instruction, "dst"), &a) && hako_physical_string(yyjson_obj_get(instruction, "mode"), frame_mode);
  if (!strcmp(op, "birth_call")) return hako_physical_exact_keys(instruction, birth, 2) && hako_physical_validate_call(function, functions, yyjson_obj_get(instruction, "call"), current_block, current_index);
  if (!strcmp(op, "return_fault")) return hako_physical_exact_keys(instruction, return_fault, 2) && hako_physical_u32(yyjson_obj_get(instruction, "fault_frame"), &a) && hako_physical_frame_mode(function, a, frame_mode) && hako_physical_value_available_at(function, a, current_block, current_index);
  if (!strcmp(op, "return")) {
    static const char* const object_ret[] = {"op", "value", "result_origin"};
    yyjson_val* checked = yyjson_obj_get(instruction, "contract_site");
    int owned = hako_physical_string(yyjson_obj_get(function, "role"), "ordinary_handle") ||
        hako_physical_string(yyjson_obj_get(function, "role"), "ordinary_nullable_handle") ||
        (hako_physical_string(yyjson_obj_get(function, "role"), "ordinary_borrowed_nullable_handle") ||
         hako_physical_string(yyjson_obj_get(function, "role"), "ordinary_mixed_handle"));
    return hako_physical_exact_keys_with(instruction, owned ? object_ret : ret,
        owned ? 3 : 2, checked ? "contract_site" : NULL) &&
      (!checked || (!owned && hako_physical_u64(checked, NULL))) &&
      (!owned || yyjson_is_obj(yyjson_obj_get(instruction, "result_origin"))) &&
      (((native || !checked) && hako_physical_unit_root(function) && yyjson_is_null(yyjson_obj_get(instruction, "value"))) ||
       (hako_physical_string(yyjson_obj_get(function, "role"), "root_i64") && hako_physical_u32(yyjson_obj_get(instruction, "value"), &a) && hako_physical_value_available_at(function, a, current_block, current_index)) ||
       (hako_physical_string(yyjson_obj_get(function, "role"), "birth_unit") && hako_physical_u32(yyjson_obj_get(instruction, "value"), &a) && hako_physical_value_available_at(function, a, current_block, current_index) && hako_physical_is_const_unit(function, a)) ||
       (hako_physical_string(yyjson_obj_get(function, "role"), "ordinary_unit") &&
        (yyjson_is_null(yyjson_obj_get(instruction, "value")) ||
         (hako_physical_u32(yyjson_obj_get(instruction, "value"), &a) && hako_physical_value_available_at(function, a, current_block, current_index) && hako_physical_is_const_unit(function, a)))) ||
       (hako_physical_string(yyjson_obj_get(function, "role"), "ordinary_bool") && hako_physical_u32(yyjson_obj_get(instruction, "value"), &a) && hako_physical_value_available_at(function, a, current_block, current_index)) ||
       (hako_physical_string(yyjson_obj_get(function, "role"), "ordinary_i64") && hako_physical_u32(yyjson_obj_get(instruction, "value"), &a) && hako_physical_value_available_at(function, a, current_block, current_index)) ||
       ((hako_physical_string(yyjson_obj_get(function, "role"), "ordinary_map") ||
         hako_physical_string(yyjson_obj_get(function, "role"), "ordinary_text") ||
         hako_physical_string(yyjson_obj_get(function, "role"), "ordinary_nullable_text") ||
         hako_physical_string(yyjson_obj_get(function, "role"), "ordinary_dynamic_carrier")) &&
        hako_physical_u32(yyjson_obj_get(instruction, "value"), &a) &&
        hako_physical_value_available_at(function, a, current_block, current_index)) ||
       (hako_physical_string(yyjson_obj_get(function, "role"), "ordinary_handle") && hako_physical_u32(yyjson_obj_get(instruction, "value"), &a) && hako_physical_value_available_at(function, a, current_block, current_index)) ||
       ((hako_physical_string(yyjson_obj_get(function, "role"), "ordinary_nullable_handle") ||
         (hako_physical_string(yyjson_obj_get(function, "role"), "ordinary_borrowed_nullable_handle") ||
         hako_physical_string(yyjson_obj_get(function, "role"), "ordinary_mixed_handle"))) && hako_physical_u32(yyjson_obj_get(instruction, "value"), &a) && hako_physical_value_available_at(function, a, current_block, current_index)));
  }
  if (!strcmp(op, "branch")) return hako_physical_exact_keys(instruction, branch, 6) && hako_physical_u32(yyjson_obj_get(instruction, "condition"), &a) && hako_physical_value_available_at(function, a, current_block, current_index) && hako_physical_u32(yyjson_obj_get(instruction, "then"), &b) && hako_physical_has_block(function, b) && hako_physical_u32(yyjson_obj_get(instruction, "else"), &c) && hako_physical_has_block(function, c) && hako_physical_edge_args(yyjson_obj_get(instruction, "then_args")) && hako_physical_values_available_at(function, yyjson_obj_get(yyjson_obj_get(instruction, "then_args"), "values"), current_block, current_index) && hako_physical_edge_args(yyjson_obj_get(instruction, "else_args")) && hako_physical_values_available_at(function, yyjson_obj_get(yyjson_obj_get(instruction, "else_args"), "values"), current_block, current_index);
  if (!strcmp(op, "jump")) return hako_physical_exact_keys(instruction, jump, 3) && hako_physical_u32(yyjson_obj_get(instruction, "target"), &a) && hako_physical_has_block(function, a) && hako_physical_edge_args(yyjson_obj_get(instruction, "args")) && hako_physical_values_available_at(function, yyjson_obj_get(yyjson_obj_get(instruction, "args"), "values"), current_block, current_index);
  return 0;
}

#include "hako_llvmc_ffi_published_lifecycle_owned_layout.inc"
