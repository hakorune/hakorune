/* Target-local descriptors mirror include/nyrt_plugin_invoke_checked_v1.h.
 * The only exported callee here is the existing checked plugin entry. */
static void lv4_plugin_globals(FILE* f, const hako_lv4_input* in) {
  yyjson_val* rows = yyjson_obj_get(in->root, "plugin_declarations");
  if (!yyjson_arr_size(rows)) return;
  static const char* const fields[] = {
    "provider", "library", "config", "box", "selector", "artifact_sha256"
  };
  fprintf(f,
      "%%nyrt.plugin.slice = type { ptr, i32 }\n"
      "%%nyrt.plugin.declaration = type { %%nyrt.plugin.slice, %%nyrt.plugin.slice, %%nyrt.plugin.slice, %%nyrt.plugin.slice, %%nyrt.plugin.slice, %%nyrt.plugin.slice, i32, i32, i32, i32, ptr, i32, i32 }\n"
      "%%nyrt.plugin.value = type { i32, i32, i64 }\n"
      "declare i32 @nyrt_plugin_invoke_checked_v1(ptr, i64, ptr, i32, ptr)\n");
  for (size_t i = 0; i < yyjson_arr_size(rows); i++) {
    yyjson_val* row = yyjson_arr_get(rows, i);
    uint32_t role = lv4_u(row, "role");
    for (size_t j = 0; j < 6; j++) {
      char name[64];
      snprintf(name, sizeof(name), "plugin_%zu_text_%zu", i, j);
      lv4_string_literal_global(f, name, yyjson_obj_get(row, fields[j]));
    }
    for (int prepare = 0; prepare <= (role == HAKO_PLUGIN_BIRTH); prepare++) {
      fprintf(f, "@plugin_%s%zu = private constant %%nyrt.plugin.declaration { ",
          prepare ? "prepare_" : "", i);
      for (size_t j = 0; j < 6; j++)
        fprintf(f, "%%nyrt.plugin.slice { ptr @plugin_%zu_text_%zu, i32 %zu }, ",
            i, j, yyjson_get_len(yyjson_obj_get(row, fields[j])));
      fprintf(f, "i32 %u, i32 %u, i32 %u, i32 %u, ptr null, i32 0, i32 %u }\n",
          lv4_u(row, "abi"), lv4_u(row, "type_id"), prepare ? 0 : role,
          lv4_u(row, "method_id"), lv4_u(row, "result"));
    }
  }
}

static void lv4_plugin_prepare(FILE* f, const hako_lv4_input* in) {
  yyjson_val* rows = yyjson_obj_get(in->root, "plugin_declarations");
  for (size_t i = 0; i < yyjson_arr_size(rows); i++) {
    if (lv4_u(yyjson_arr_get(rows, i), "role") != HAKO_PLUGIN_BIRTH) continue;
    fprintf(f,
        "  %%plugin_prepare%zu = call i32 @nyrt_plugin_invoke_checked_v1(ptr @plugin_prepare_%zu, i64 0, ptr null, i32 0, ptr null)\n"
        "  %%plugin_ready%zu = icmp eq i32 %%plugin_prepare%zu, 0\n"
        "  br i1 %%plugin_ready%zu, label %%plugin_next%zu, label %%init_failed\nplugin_next%zu:\n",
        i, i, i, i, i, i, i);
  }
}

static void lv4_plugin_invoke(FILE* f, yyjson_val* op, uint32_t b,
    const char* normal, const char* fault) {
  fprintf(f, "  %%plugin_status%u = call i32 @nyrt_plugin_invoke_checked_v1(ptr @plugin_%u, i64 ",
      b, lv4_u(op, "declaration"));
  if (lv4_u(op, "role") == HAKO_PLUGIN_BIRTH) fputs("0", f);
  else fprintf(f, "%%v%u", lv4_u(op, "receiver"));
  fprintf(f, ", ptr null, i32 0, ptr %%plugin_out%u)\n"
      "  %%plugin_ok%u = icmp eq i32 %%plugin_status%u, " HAKO_IR_DECIMAL(NYRT_FAULT_NORMAL_VALUE_V1) "\n"
      "  br i1 %%plugin_ok%u, label %%%s, label %%plugin_fault%u\nplugin_fault%u:\n"
      "  %%plugin_detail%u = zext i32 %%plugin_status%u to i64\n"
      "  %%plugin_record%u = call i32 @\"nyash.fault.record_static_v1\"(ptr %%frame, i32 %u, i64 %llu, i64 %%plugin_detail%u, i64 0)\n"
      "  switch i32 %%plugin_record%u, label %%invalid [ i32 " HAKO_IR_DECIMAL(NYRT_FAULT_FAULT_VALUE_V1) ", label %%%s ]\n",
      b, b, b, b, normal, b, b, b, b, b, NYRT_FAULT_REASON_DYNAMIC_INVOCATION_V1,
      (unsigned long long)yyjson_get_uint(yyjson_obj_get(op, "site")), b, b, fault);
}
