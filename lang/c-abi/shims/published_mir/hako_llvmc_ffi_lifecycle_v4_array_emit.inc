/* One physical Array projection: scalar/Text copies and owned-slot moves.
 * Child End uses the complete source-layout thunk, never a registry. */
/* Do not change the generated module at all when Shared is absent. */
static void lv4_shared_globals(FILE* f, const hako_lv4_input* in) {
  int any = 0;
  for (size_t li = 0; li < in->layout_count; li++) {
    uint32_t object = in->layouts[li].id;
    int needed = 0;
    for (size_t fi = 0; fi < in->index_count && !needed; fi++) {
      hako_lv4_function_index* fn = &in->index[fi];
      for (size_t bi = 0; bi < fn->block_count; bi++) {
        yyjson_val* op = yyjson_obj_get(lv4_term(fn->blocks[bi].block), "operation");
        if (lv4_shared_kind(op) && lv4_u(op, "object_id") == object) { needed = 1; break; }
      }
    }
    if (!needed) continue;
    if (!any) {
      fprintf(f,
          "declare i32 @\"nyash.shared.checked_new_v1\"(ptr, i64, ptr, i64, ptr)\n"
          "declare i32 @\"nyash.shared.checked_clone_v1\"(ptr, i64, ptr, i64, ptr)\n"
          "declare i32 @\"nyash.shared.checked_borrow_v1\"(ptr, i64, ptr, i64, ptr)\n"
          "declare i32 @\"nyash.shared.checked_release_v1\"(ptr, i64, ptr, i64)\n");
      any = 1;
    }
    fprintf(f, "@hako_shared_%u = private constant { i32, i32, i64, ptr } "
        "{ i32 1, i32 %u, i64 %llu, ptr @hako_lifecycle_end_%u }, align 8\n",
        object, in->profile,
        (unsigned long long)yyjson_get_uint(yyjson_obj_get(in->layouts[li].row, "runtime_type_id")), object);
  }
}

static void lv4_shared_emit_call(FILE* f, yyjson_val* op, uint32_t block, unsigned long long site) {
  const char* name = lv4_is(op, "kind", "shared_new") ? "new" :
      lv4_is(op, "kind", "shared_clone") ? "clone" :
      lv4_is(op, "kind", "shared_borrow") ? "borrow" : "release";
  fprintf(f, "@\"nyash.shared.checked_%s_v1\"(ptr %%frame, i64 %llu, ptr @hako_shared_%u, i64 %%v%u",
      name, site, lv4_u(op, "object_id"), lv4_u(op, "value"));
  if (!lv4_is(op, "kind", "shared_release")) fprintf(f, ", ptr %%shared_out%u", block);
  fprintf(f, ")\n");
}

static void lv4_owned_array_globals(FILE* f, const hako_lv4_input* in,
    const hako_llvmc_lifecycle_target_session_v2* abi) {
  fprintf(f,
      "declare i32 @\"nyash.array.checked_owned_claim_v1\"(ptr, i64, i64, ptr)\n"
      "declare i32 @\"nyash.array.checked_owned_append_v1\"(ptr, i64, i64, ptr, i64)\n"
      "declare i32 @\"nyash.array.checked_owned_get_v1\"(ptr, i64, i64, ptr, i64, ptr)\n"
      "declare i32 @\"nyash.array.checked_owned_end_v1\"(ptr, i64, i64, ptr)\n"
      "declare i32 @\"nyash.array.checked_carrier_claim_v1\"(ptr, i64, i64, ptr)\n"
      "declare i32 @\"nyash.array.checked_carrier_end_v1\"(ptr, i64, i64, ptr)\n");
  for (size_t li = 0; li < in->layout_count + (size_t)in->counted_map; li++) {
    int map = li == in->layout_count;
    uint32_t object = map ? 0 : in->layouts[li].id;
    for (unsigned nullable = 0; nullable < 2; nullable++) {
      int needed = 0;
      for (size_t fi = 0; fi < in->index_count && !needed; fi++) {
        hako_lv4_function_index* fn = &in->index[fi];
        for (size_t bi = 0; bi < fn->block_count; bi++) {
          yyjson_val* op = yyjson_obj_get(lv4_term(fn->blocks[bi].block), "operation");
          if (map && !nullable && lv4_is(op, "kind", NYRT_MAP_COUNTED_INSTALL_OPERATION_V1)) {
            needed = 1; break;
          }
          if (lv4_owned_array_kind(op) && hako_physical_counted_target(op) != HAKO_COUNTED_ARRAY &&
              hako_physical_counted_map_target(op) == map &&
              (map || lv4_u(op, "object_id") == object) &&
              (unsigned)yyjson_get_bool(yyjson_obj_get(op, "nullable")) == nullable) {
            needed = 1; break;
          }
        }
      }
      if (!needed) continue;
      if (map) {
        uint64_t type_id = lv4_counted_map_type_id(abi);
        fprintf(f, "@hako_array_owned_map_%u = private constant { i32, i32, i64, ptr } "
            "{ i32 %u, i32 %u, i64 %llu, ptr @hako_lifecycle_end_map }, align 8\n",
            nullable, NYRT_ARRAY_OWNED_PROFILE_COUNTED_MAP_V1, nullable, (unsigned long long)type_id);
        continue;
      }
      fprintf(f,
          "@hako_array_owned_%u_%u = private constant { i32, i32, i64, ptr } "
          "{ i32 %u, i32 %u, i64 %llu, ptr @hako_lifecycle_end_%u }, align 8\n",
          object, nullable, in->profile, nullable,
          (unsigned long long)yyjson_get_uint(yyjson_obj_get(in->layouts[li].row, "runtime_type_id")), object);
    }
  }
}

/* Child Array slots: each slot owns one share of a counted Array box, whose
 * layout {count, handle, End} is its identity. */
static void lv4_nested_array_global(FILE* f, const hako_lv4_input* in) {
  if (!in->counted_array) return;
  fprintf(f, "@hako_array_owned_array_0 = private constant { i32, i32, i64, ptr } "
      "{ i32 %u, i32 0, i64 %llu, ptr @hako_lifecycle_end_array }, align 8\n",
      NYRT_ARRAY_OWNED_PROFILE_COUNTED_ARRAY_V1, (unsigned long long)24 << 32 | 8);
}

static void lv4_carrier_array_globals(FILE* f, const hako_lv4_input* in) {
  int needed = 0;
  for (size_t fi = 0; fi < in->index_count && !needed; fi++) {
    hako_lv4_function_index* fn = &in->index[fi];
    for (size_t bi = 0; bi < fn->block_count; bi++) {
      yyjson_val* op = yyjson_obj_get(lv4_term(fn->blocks[bi].block), "operation");
      const char* kind = yyjson_get_str(yyjson_obj_get(op, "kind"));
      if (kind && (!strcmp(kind, "array_carrier_claim") ||
          !strcmp(kind, "array_carrier_end"))) {
        needed = 1;
        break;
      }
    }
  }
  if (needed) fprintf(f,
      "@hako_array_carrier_slots_v1 = private constant { i32, i32 } { i32 1, i32 0 }, align 4\n");
}

/* The caller already emitted the common status/result prefix and owns the
 * sole Normal/Fault switch, including InvalidContract's unrecoverable edge. */
static void lv4_owned_array_emit_call(FILE* f, yyjson_val* op,
    uint32_t block, unsigned long long site, const char* array_handle) {
  const char* kind = lv4_is(op, "kind", "array_owned_claim") ? "claim" :
      lv4_is(op, "kind", "array_owned_append") ? "append" :
      lv4_is(op, "kind", "array_owned_get") ? "get" : "end";
  unsigned nullable = yyjson_is_true(yyjson_obj_get(op, "nullable"));
  char array[64];
  snprintf(array, sizeof(array), "%%v%u", lv4_u(op, "array"));
  fprintf(f, "@\"nyash.array.checked_owned_%s_v1\"(ptr %%frame, i64 %llu, i64 %s, ptr @hako_array_owned_",
      kind, site, array_handle ? array_handle : array);
  if (array_handle) fprintf(f, "array_%u", nullable);
  else if (hako_physical_counted_map_target(op)) fprintf(f, "map_%u", nullable);
  else fprintf(f, "%u_%u", lv4_u(op, "object_id"), nullable);
  if (lv4_is(op, "kind", "array_owned_append"))
    fprintf(f, ", i64 %%v%u", lv4_u(op, "value"));
  if (lv4_is(op, "kind", "array_owned_get"))
    fprintf(f, ", i64 %%v%u, ptr %%owned_get%u", lv4_u(op, "index"), block);
  fprintf(f, ")\n");
}

static void lv4_carrier_array_emit_call(FILE* f, yyjson_val* op, unsigned long long site) {
  const char* kind = lv4_is(op, "kind", "array_carrier_claim") ? "claim" : "end";
  fprintf(f, "@\"nyash.array.checked_carrier_%s_v1\"(ptr %%frame, i64 %llu, i64 %%v%u, ptr @hako_array_carrier_slots_v1",
      kind, site, lv4_u(op, "array"));
  fprintf(f, ")\n");
}

/* The instruction schema already fixes numeric vs Text operands. */
static void lv4_array_primitive_emit_call(FILE* f, yyjson_val* op, uint32_t b,
    unsigned long long site, const char* array, lv4_array_end end) {
  if (hako_physical_counted_array_new(op)) {
    static const char* const end_symbols[] = {
      [LV4_ARRAY_END_EMPTY] = "@\"nyash.array.checked_empty_end_v1\"",
      [LV4_ARRAY_END_TEXT] = "@\"nyash.array.checked_text_end_v1\"",
      [LV4_ARRAY_END_MIXED] = "@hako_array_end_mixed",
      [LV4_ARRAY_END_NESTED] = "@hako_array_end_nested",
    };
    fprintf(f, "@hako_direct_new_array(ptr %%frame, i64 %llu, ptr %%new%u, ptr %s)\n", site, b, end_symbols[end]);
  } else if (lv4_is(op, "kind", "array_new")) {
    fprintf(f, "@\"nyash.array.checked_new_v1\"(ptr %%frame, i64 %llu, ptr %%new%u)\n", site, b);
  } else if (lv4_is(op, "kind", "array_claim")) {
    fprintf(f, "@\"nyash.array.checked_claim_v1\"(ptr %%frame, i64 %llu, i64 %%v%u, i32 %u)\n",
        site, lv4_u(op, "array"), lv4_u(op, "element_tag"));
  } else if (hako_physical_array_text_write(op)) {
    fprintf(f, "@\"nyash.array.checked_append_text_v1\"(ptr %%frame, i64 %llu, i64 %s, ptr %%strarg%u_0)\n",
        site, array, b);
  } else if (lv4_is(op, "representation", "null")) {
    fprintf(f, "@\"nyash.array.checked_append_null_v1\"(ptr %%frame, i64 %llu, i64 %s)\n", site, array);
  } else {
    const char* repr = yyjson_get_str(yyjson_obj_get(op, "representation"));
    const char* lane = lv4_is(op, "representation", "f64") ? "double" :
        lv4_is(op, "representation", "bool") ? "i32" : "i64";
    int boolean = lv4_is(op, "representation", "bool");
    fprintf(f, "@\"nyash.array.checked_append_%s_v1\"(ptr %%frame, i64 %llu, i64 %s, %s %%%s%u)\n",
        repr, site, array, lane, boolean ? "bool" : "v",
        boolean ? b : lv4_u(op, "value"));
  }
}
