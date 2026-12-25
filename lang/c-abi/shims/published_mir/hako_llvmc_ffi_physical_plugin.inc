/* A physical declaration is selected and pinned in Rust. This reader checks
 * the exact table reference and wire signature without resolving names. */
enum { HAKO_PLUGIN_BIRTH = 1, HAKO_PLUGIN_METHOD = 2, HAKO_PLUGIN_RELEASE = 3 };

static yyjson_val* hako_physical_plugin_row(yyjson_val* root, yyjson_val* operation) {
  return yyjson_arr_get(yyjson_obj_get(root, "plugin_declarations"),
      (size_t)yyjson_get_uint(yyjson_obj_get(operation, "declaration")));
}

static int hako_physical_same_plugin_box(yyjson_val* left, yyjson_val* right) {
  static const char* const fields[] = {
    "provider", "box", "abi", "type_id", "config", "library", "artifact_sha256"
  };
  if (!left || !right) return 0;
  for (size_t i = 0; i < sizeof(fields) / sizeof(*fields); i++)
    if (!yyjson_equals(yyjson_obj_get(left, fields[i]), yyjson_obj_get(right, fields[i]))) return 0;
  return 1;
}

static int hako_physical_plugin_text(yyjson_val* text) {
  const char* bytes = yyjson_get_str(text);
  size_t len = yyjson_get_len(text);
  return bytes && len && len <= UINT32_MAX && !memchr(bytes, 0, len);
}

static int hako_physical_plugin_declarations(yyjson_val* rows, yyjson_val* functions) {
  static const char* const keys[] = {
    "provider", "box", "selector", "config", "library", "artifact_sha256",
    "abi", "type_id", "method_id", "role", "parameters", "result"
  };
  uint32_t count = (uint32_t)yyjson_arr_size(rows);
  if (rows && (!yyjson_is_arr(rows) || !count || count != yyjson_arr_size(rows))) return 0;
  for (uint32_t i = 0; i < count; i++) {
    yyjson_val* row = yyjson_arr_get(rows, i);
    yyjson_val* sha = yyjson_obj_get(row, "artifact_sha256");
    yyjson_val* selector = yyjson_obj_get(row, "selector");
    uint32_t abi, type_id, method_id, role, result;
    if (!hako_physical_exact_keys(row, keys, 12) ||
        !hako_physical_plugin_text(yyjson_obj_get(row, "provider")) ||
        !hako_physical_plugin_text(yyjson_obj_get(row, "box")) ||
        !hako_physical_plugin_text(selector) ||
        !hako_physical_plugin_text(yyjson_obj_get(row, "config")) ||
        !hako_physical_plugin_text(yyjson_obj_get(row, "library")) ||
        !hako_physical_plugin_text(sha) || yyjson_get_len(sha) != 64 ||
        strspn(yyjson_get_str(sha), "0123456789abcdef") != 64 ||
        !hako_physical_u32(yyjson_obj_get(row, "abi"), &abi) || abi != 1 ||
        !hako_physical_u32(yyjson_obj_get(row, "type_id"), &type_id) ||
        !hako_physical_u32(yyjson_obj_get(row, "method_id"), &method_id) ||
        !hako_physical_u32(yyjson_obj_get(row, "role"), &role) ||
        !hako_physical_u32(yyjson_obj_get(row, "result"), &result) ||
        !yyjson_is_arr(yyjson_obj_get(row, "parameters")) ||
        yyjson_arr_size(yyjson_obj_get(row, "parameters"))) return 0;
    int birth_selector = hako_physical_string(selector, "birth");
    int release_selector = hako_physical_string(selector, "fini");
    if (!((role == HAKO_PLUGIN_BIRTH && birth_selector && result == 2) ||
        (role == HAKO_PLUGIN_METHOD && !birth_selector && !release_selector && result == 1) ||
        (role == HAKO_PLUGIN_RELEASE && release_selector && result == 0))) return 0;
    for (uint32_t j = 0; j < i; j++) {
      yyjson_val* previous = yyjson_arr_get(rows, j);
      if (yyjson_get_uint(yyjson_obj_get(previous, "type_id")) == type_id &&
          (!hako_physical_same_plugin_box(row, previous) ||
           yyjson_get_uint(yyjson_obj_get(previous, "method_id")) == method_id ||
           yyjson_equals(selector, yyjson_obj_get(previous, "selector")))) return 0;
    }
  }
  for (size_t fi = 0; fi < yyjson_arr_size(functions); fi++) {
    yyjson_val* blocks = yyjson_obj_get(yyjson_arr_get(functions, fi), "blocks");
    yyjson_arr_iter block_iter = yyjson_arr_iter_with(blocks);
    for (size_t bi = 0; yyjson_arr_iter_has_next(&block_iter); bi++) {
      yyjson_val* term = yyjson_obj_get(yyjson_obj_get(yyjson_arr_iter_next(&block_iter), "terminator"), "instruction");
      yyjson_val* operation = yyjson_obj_get(term, "operation");
      if (!hako_physical_string(yyjson_obj_get(operation, "kind"), "plugin_invoke")) continue;
      uint32_t index;
      if (!hako_physical_u32(yyjson_obj_get(operation, "declaration"), &index) ||
          index >= count || !yyjson_equals(yyjson_obj_get(operation, "role"),
              yyjson_obj_get(yyjson_arr_get(rows, index), "role"))) return 0;
    }
  }
  return 1;
}
