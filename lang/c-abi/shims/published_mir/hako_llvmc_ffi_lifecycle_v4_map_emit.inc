/* Opaque runtime storage completion. No source cleanup or status repair. */
static void lv4_string_operand_emit(FILE*, yyjson_val*, size_t, uint32_t, unsigned);
static void lv4_map_bookkeeping(FILE* f, const char* name, const char* pointer,
    uint32_t value, uint32_t block, unsigned step) {
  fprintf(f,
      "  %%book%u_%u = call i32 @\"nyash.map.%s_v1\"(ptr %%%s%u)\n"
      "  %%book_ok%u_%u = icmp eq i32 %%book%u_%u, " HAKO_IR_DECIMAL(NYRT_FAULT_NORMAL_VALUE_V1) "\n"
      "  br i1 %%book_ok%u_%u, label %%map_step%u_%u, label %%map_invalid\nmap_step%u_%u:\n",
      block, step, name, pointer, value, block, step, block, step,
      block, step, block, step, block, step);
}

static void lv4_map_dispatch(FILE* f, uint32_t block,
    const char* normal, const char* fault) {
  fprintf(f, "  switch i32 %%status%u, label %%map_invalid [ i32 " HAKO_IR_DECIMAL(NYRT_FAULT_NORMAL_VALUE_V1) ", label %%%s i32 " HAKO_IR_DECIMAL(NYRT_FAULT_FAULT_VALUE_V1) ", label %%%s ]\n",
      block, normal, fault);
}

/* Project the opaque storage only at a checked, synchronous Map boundary. */
static uint64_t lv4_direct_map_offset(const hako_llvmc_lifecycle_target_session_v2* session) {
  uint64_t mask = (uint64_t)session->map_align - 1;
  return (sizeof(uint64_t) + mask) & ~mask;
}

static uint64_t lv4_counted_map_type_id(const hako_llvmc_lifecycle_target_session_v2* session) {
  return (uint64_t)session->map_size << 32 | session->map_align;
}

static void lv4_map_emit_view(FILE* f, const hako_lv4_input* in,
    const hako_llvmc_lifecycle_target_session_v2* session,
    size_t fi, uint32_t id, const char* name, char operand[64]) {
  const hako_lv4_value* value = in->native ? NULL : lv4_index_value(&in->index[fi], id);
  if (value && value->counted_target == HAKO_COUNTED_MAP && (value->kind == LV4_COUNTED ||
      (value->kind == LV4_SLOT_BORROW && !value->counted_nullable))) {
    fprintf(f,
        "  %%%s_header = inttoptr i64 %%v%u to ptr\n"
        "  %%%s = getelementptr i8, ptr %%%s_header, i64 %llu\n",
        name, id, name, name, (unsigned long long)lv4_direct_map_offset(session));
    if (value->counted_nullable) {
      fprintf(f,
          "  %%%s_live = icmp ne i64 %%v%u, 0\n"
          "  %%%s_view = select i1 %%%s_live, ptr %%%s, ptr null\n",
          name, id, name, name, name);
      snprintf(operand, 64, "%%%s_view", name);
    } else {
      snprintf(operand, 64, "%%%s", name);
    }
  } else {
    snprintf(operand, 64, "%%v%u", id);
  }
}

static void lv4_map_emit_operation(FILE* f, const hako_lv4_input* in,
    const hako_llvmc_lifecycle_target_session_v2* session,
    yyjson_val* term, uint32_t b, size_t fi, const char* normal, const char* fault) {
  yyjson_val* op = yyjson_obj_get(term, "operation");
  unsigned long long site = yyjson_get_uint(yyjson_obj_get(op, "site"));
  int field_read = hako_physical_map_field_text_read(op);
  int field_install = lv4_is(op, "kind", "map_field_install_indexed");
  int field_delete = lv4_is(op, "kind", "map_field_delete_indexed");
  int field_get = lv4_is(op, "kind", "map_field_get_indexed");
  int field_keys = lv4_is(op, "kind", "map_field_keys");
  int make_map = lv4_is(op, "kind", "map_new");
  int make_key = lv4_is(op, "kind", "map_prepare_key");
  int scalar = lv4_is(op, "kind", "map_install_value");
  int text = lv4_is(op, "kind", "map_install_text");
  int empty = lv4_is(op, "kind", "map_install_empty_array");
  int borrowed = lv4_is(op, "kind", "map_install_borrowed_array");
  int residence = lv4_is(op, "kind", NYRT_MAP_COUNTED_INSTALL_OPERATION_V1);
  int install = residence || field_install || scalar || text || empty || borrowed || lv4_is(op, "kind", "map_install_indexed");
  int get_residence = lv4_is(op, "kind", NYRT_MAP_COUNTED_READ_OPERATION_V1);
  int get = get_residence || lv4_is(op, "kind", "map_checked_get");
  int array_length = lv4_is(op, "kind", "map_array_length");
  int array_index = lv4_is(op, "kind", "map_array_index_map");
  int get_text = lv4_is(op, "kind", "map_get_text");
  int end_map = lv4_is(op, "kind", "map_end");
  if (make_map || end_map) {
    if (hako_physical_counted_map_new(op)) {
      fprintf(f, "  %%status%u = call i32 @hako_direct_new_map(ptr %%frame, i64 %llu, ptr %%direct_map%u)\n",
          b, site, b);
    } else {
      fprintf(f, "  %%status%u = call i32 @hako_map_%s_storage(ptr %%frame, i64 %llu, ptr %%%s%u)\n",
          b, make_map ? "new" : "end", site, make_map ? "map" : "v",
          make_map ? b : lv4_u(op, "map"));
    }
    lv4_map_dispatch(f, b, normal, fault);
    return;
  }
  char map_operand[64];
  if (get || scalar || residence) {
    char name[32];
    snprintf(name, sizeof(name), "map_payload%u", b);
    lv4_map_emit_view(f, in, session, fi, lv4_u(op, "map"), name, map_operand);
  }
  if (make_key || install || field_delete) {
    const char* storage = make_key ? "key" : "outcome";
    lv4_map_bookkeeping(f, make_key ? "key_init" : "outcome_init",
        storage, b, b, 0);
  }
  if (borrowed) {
    yyjson_val* elements = yyjson_obj_get(op, "elements");
    size_t len = yyjson_arr_size(elements);
    for (size_t i = 0; i < len; i++) {
      uint32_t value = (uint32_t)yyjson_get_uint(yyjson_arr_get(elements, i));
      fprintf(f,
          "  %%borrowed_element_ptr%u_%zu = getelementptr inbounds [%zu x ptr], ptr %%borrowed_elements%u, i64 0, i64 %zu\n"
          "  store ptr %%v%u, ptr %%borrowed_element_ptr%u_%zu, align 8\n",
          b, i, len, b, i, value, b, i);
    }
  }
  if (field_read || field_install || field_delete) lv4_string_operand_emit(f, yyjson_obj_get(op, "key"), fi, b, 0);
  fprintf(f, "  %%status%u = call i32 ", b);
  if (field_keys) {
    fprintf(f, "@\"nyash.object.checked_map_field_keys_v1\"(ptr %%frame, i32 %u, i64 %llu, i64 %%v%u, i64 %u, i64 %u, ptr %%get_out%u)\n",
        in->profile, site, lv4_u(op, "base"), lv4_type_id(in, op), lv4_u(op, "field_ordinal"), b);
  } else if (field_delete) {
    fprintf(f, "@\"nyash.object.checked_map_field_delete_indexed_v1\"(ptr %%frame, i32 %u, i64 %llu, i64 %%v%u, i64 %u, i64 %u, ptr %%strarg%u_0, ptr %%outcome%u)\n",
        in->profile, site, lv4_u(op, "base"), lv4_type_id(in, op), lv4_u(op, "field_ordinal"), b, b);
  } else if (field_install) {
    uint32_t payload = lv4_u(op, "payload_object_id");
    fprintf(f, "@\"nyash.object.checked_map_field_install_indexed_v1\"(ptr %%frame, i32 %u, i64 %llu, i64 %%v%u, i64 %u, i64 %u, ptr %%strarg%u_0, i64 %%v%u, i64 %llu, ptr @hako_lifecycle_object_end_descriptor_%u, ptr %%outcome%u)\n",
        in->profile, site, lv4_u(op, "base"), lv4_type_id(in, op), lv4_u(op, "field_ordinal"), b,
        lv4_u(op, "value"), (unsigned long long)yyjson_get_uint(yyjson_obj_get(lv4_layout(in, payload), "runtime_type_id")), payload, b);
  } else if (field_read) {
    fprintf(f, "@\"nyash.object.checked_map_field_%s_v1\"(ptr %%frame, i32 %u, i64 %llu, i64 %%v%u, i64 %u, i64 %u, ptr %%strarg%u_0, ",
        field_get ? "get" : "has", in->profile, site, lv4_u(op, "base"), lv4_type_id(in, op), lv4_u(op, "field_ordinal"), b);
    if (field_get) fprintf(f, "i64 %llu, ", (unsigned long long)yyjson_get_uint(yyjson_obj_get(
        lv4_layout(in, lv4_u(op, "payload_object_id")), "runtime_type_id")));
    fprintf(f, "ptr %%get_out%u)\n", b);
  } else if (get_residence) {
    size_t len = yyjson_get_len(yyjson_obj_get(op, "utf8"));
    uint64_t type_id = lv4_counted_map_type_id(session);
    fprintf(f, "@\"" NYRT_MAP_COUNTED_READ_SYMBOL_V1 "\"(ptr %%frame, i32 %u, i64 %llu, ptr %s, ptr @map_get_%zu_%u, i64 %zu, i64 %llu, ptr %%get_out%u)\n",
        NYRT_ARRAY_OWNED_PROFILE_COUNTED_MAP_V1, site, map_operand, fi, b, len, (unsigned long long)type_id, b);
  } else if (get) {
    size_t len = yyjson_get_len(yyjson_obj_get(op, "utf8"));
    /* Inline sealed key; kernel writes the i64 only on Normal. */
    fprintf(f, "@\"nyash.map.checked_get_i64_v1\"(ptr %%frame, i64 %llu, ptr %s, ptr @map_get_%zu_%u, i64 %zu, ptr %%get_out%u)\n",
        site, map_operand, fi, b, len, b);
  } else if (array_length) {
    size_t len = yyjson_get_len(yyjson_obj_get(op, "utf8"));
    fprintf(f, "@\"nyash.map.checked_array_length_v1\"(ptr %%frame, i64 %llu, ptr %%v%u, ptr @map_array_length_%zu_%u, i64 %zu, ptr %%get_out%u)\n",
        site, lv4_u(op, "map"), fi, b, len, b);
  } else if (array_index) {
    size_t len = yyjson_get_len(yyjson_obj_get(op, "utf8"));
    long long index = yyjson_is_sint(yyjson_obj_get(op, "index"))
        ? (long long)yyjson_get_sint(yyjson_obj_get(op, "index"))
        : (long long)yyjson_get_uint(yyjson_obj_get(op, "index"));
    fprintf(f, "@\"nyash.map.checked_array_index_map_v1\"(ptr %%frame, i64 %llu, ptr %%v%u, ptr @map_array_key_%zu_%u, i64 %zu, i64 %lld, ptr %%view%u)\n",
        site, lv4_u(op, "map"), fi, b, len, index, b);
  } else if (get_text) {
    size_t len = yyjson_get_len(yyjson_obj_get(op, "utf8"));
    fprintf(f, "@\"nyash.map.checked_get_text_v1\"(ptr %%frame, i64 %llu, ptr %%v%u, ptr @map_text_get_%zu_%u, i64 %zu, ptr %%text%u)\n",
        site, lv4_u(op, "map"), fi, b, len, b);
  } else if (make_key) {
    size_t len = yyjson_get_len(yyjson_obj_get(op, "utf8"));
    fprintf(f, "@\"nyash.map.key_prepare_utf8_v1\"(ptr %%frame, i64 %llu, ptr %%key%u, ptr @map_key_%zu_%u, i64 %zu)\n",
        site, b, fi, b, len);
  } else if (residence) {
    fprintf(f, "@\"" NYRT_MAP_COUNTED_INSTALL_SYMBOL_V1 "\"(ptr %%frame, i32 %u, i64 %llu, ptr %s, ptr %%v%u, i64 %%v%u, ptr @hako_array_owned_map_0, ptr %%outcome%u)\n",
        in->profile, site, map_operand, lv4_u(op, "key"), lv4_u(op, "value"), b);
  } else if (scalar) {
    fprintf(f, "@\"nyash.map.checked_install_value_v1\"(ptr %%frame, i32 %u, i64 %llu, ptr %s, ptr %%v%u, i32 %u, i64 %%v%u, ptr %%outcome%u)\n",
        in->profile, site, map_operand, lv4_u(op, "key"), lv4_u(op, "value_kind"),
        lv4_u(op, "value"), b);
  } else if (text) {
    size_t len = yyjson_get_len(yyjson_obj_get(op, "utf8"));
    fprintf(f, "@\"nyash.map.checked_install_text_v1\"(ptr %%frame, i32 %u, i64 %llu, ptr %%v%u, ptr %%v%u, ptr @map_text_%zu_%u, i64 %zu, ptr %%outcome%u)\n",
        in->profile, site, lv4_u(op, "map"), lv4_u(op, "key"), fi, b, len, b);
  } else if (empty) {
    fprintf(f, "@\"nyash.map.checked_install_empty_array_v1\"(ptr %%frame, i32 %u, i64 %llu, ptr %%v%u, ptr %%v%u, ptr %%outcome%u)\n",
        in->profile, site, lv4_u(op, "map"), lv4_u(op, "key"), b);
  } else if (borrowed) {
    yyjson_val* elements = yyjson_obj_get(op, "elements");
    size_t len = yyjson_arr_size(elements);
    fprintf(f, "@\"nyash.map.checked_install_borrowed_array_v1\"(ptr %%frame, i32 %u, i64 %llu, ptr %%v%u, ptr %%v%u, ptr %%borrowed_elements%u, i64 %zu, ptr %%outcome%u)\n",
        in->profile, site, lv4_u(op, "map"), lv4_u(op, "key"), b, len, b);
  } else if (install) {
    fprintf(f, "@\"nyash.map.checked_install_indexed_end_v1\"(ptr %%frame, i32 %u, i64 %llu, ptr %%v%u, ptr %%v%u, i64 %%v%u, i64 %u, ptr @hako_lifecycle_object_end_descriptor_%u, ptr %%outcome%u)\n",
        in->profile, site, lv4_u(op, "map"), lv4_u(op, "key"), lv4_u(op, "value"), lv4_type_id(in, op), lv4_u(op, "object_id"), b);
  } else {
    fprintf(f, "@\"nyash.map.outcome_end_v1\"(ptr %%frame, i64 %llu, ptr %%v%u)\n",
        site, lv4_u(op, "outcome"));
  }
  /* Never dispose based on guessed state after InvalidContract or unknown status. */
  fprintf(f, "  %%map_status_ok%u = icmp ult i32 %%status%u, " HAKO_IR_DECIMAL(NYRT_FAULT_INVALID_CONTRACT_VALUE_V1) "\n"
      "  br i1 %%map_status_ok%u, label %%map_returned%u, label %%map_invalid\nmap_returned%u:\n",
      b, b, b, b, b);
  if (field_keys || field_read || get || array_length || array_index || get_text) {
    /* No storage was initialized or consumed: dispatch on status only. */
    lv4_map_dispatch(f, b, normal, fault);
    return;
  }
  if (!make_key && !install && !field_delete) {
    lv4_map_bookkeeping(f, "outcome_dispose", "v", lv4_u(op, "outcome"), b, 1);
    lv4_map_dispatch(f, b, normal, fault);
    return;
  }
  if (install && !field_install && !field_delete) lv4_map_bookkeeping(f, "key_dispose", "v", lv4_u(op, "key"), b, 1);
  fprintf(f, "  %%map_normal%u = icmp eq i32 %%status%u, " HAKO_IR_DECIMAL(NYRT_FAULT_NORMAL_VALUE_V1) "\n"
      "  br i1 %%map_normal%u, label %%%s, label %%map_failed%u\nmap_failed%u:\n",
      b, b, b, normal, b, b);
  lv4_map_bookkeeping(f, make_key ? "key_dispose" : "outcome_dispose",
      make_key ? "key" : "outcome", b, b, 2);
  fprintf(f, "  br label %%%s\n", fault);
}

static void lv4_map_alloca(FILE* f, yyjson_val* op, uint32_t b,
    const hako_llvmc_lifecycle_target_session_v2* abi) {
  const char* name = NULL;
  uint32_t size = 0, align = 0;
  if (hako_physical_counted_map_new(op)) {
    fprintf(f, "  %%direct_map%u = alloca i64, align 8\n", b);
    return;
  }
  if (lv4_is(op, "kind", "map_new") ||
      (lv4_is(op, "kind", "ordinary_call") && lv4_is(op, "result", "map"))) {
    name = "map"; size = abi->map_size; align = abi->map_align;
  }
  else if (lv4_is(op, "kind", "map_prepare_key")) { name = "key"; size = abi->key_size; align = abi->key_align; }
  else if (lv4_is(op, "kind", "map_array_index_map")) {
    name = "view"; size = (uint32_t)sizeof(NyrtMapViewStorageV1); align = (uint32_t)_Alignof(NyrtMapViewStorageV1);
  }
  else if (lv4_is(op, "kind", "map_get_text")) {
    name = "text"; size = (uint32_t)sizeof(NyrtTextViewStorageV1); align = (uint32_t)_Alignof(NyrtTextViewStorageV1);
  }
  else if (lv4_is(op, "kind", "map_field_install_indexed") || lv4_is(op, "kind", "map_field_delete_indexed") || lv4_is(op, "kind", "map_install_indexed") || lv4_is(op, "kind", "map_install_value") ||
      lv4_is(op, "kind", "map_install_text") || lv4_is(op, "kind", "map_install_empty_array") ||
      lv4_is(op, "kind", "map_install_borrowed_array") || lv4_is(op, "kind", NYRT_MAP_COUNTED_INSTALL_OPERATION_V1)) { name = "outcome"; size = abi->outcome_size; align = abi->outcome_align; }
  if (name) fprintf(f, "  %%%s%u = alloca [%u x i8], align %u\n", name, b, size, align);
  if (lv4_is(op, "kind", "map_install_borrowed_array")) {
    yyjson_val* elements = yyjson_obj_get(op, "elements");
    fprintf(f, "  %%borrowed_elements%u = alloca [%zu x ptr], align 8\n", b, yyjson_arr_size(elements));
  }
  if (lv4_is(op, "kind", "map_field_keys") || hako_physical_map_field_text_read(op) || lv4_is(op, "kind", "map_checked_get") ||
      lv4_is(op, "kind", "map_array_length") || lv4_is(op, "kind", NYRT_MAP_COUNTED_READ_OPERATION_V1)) {
    /* The kernel writes the slot only on Normal; a Fault read leaves the
     * sentinel so a stray consumer observes -1, never uninitialized stack. */
    fprintf(f, "  %%get_out%u = alloca i64, align 8\n", b);
    fprintf(f, "  store i64 -1, ptr %%get_out%u, align 8\n", b);
  }
}

/* Own checked construction and complete payload End for either placement. */
static void lv4_map_storage_globals(FILE* f, const hako_lv4_input* in) {
  fprintf(f,
      "define internal i32 @hako_map_new_storage(ptr %%frame, i64 %%site, ptr %%payload) alwaysinline {\n"
      "entry:\n"
      "  %%init = call i32 @\"nyash.map.storage_init_v1\"(ptr %%payload)\n"
      "  switch i32 %%init, label %%invalid [ i32 " HAKO_IR_DECIMAL(NYRT_FAULT_NORMAL_VALUE_V1) ", label %%initialized ]\n"
      "initialized:\n"
      "  %%status = call i32 @\"nyash.map.checked_new_v1\"(ptr %%frame, i32 %u, i64 %%site, ptr %%payload)\n"
      "  switch i32 %%status, label %%invalid [ i32 " HAKO_IR_DECIMAL(NYRT_FAULT_NORMAL_VALUE_V1) ", label %%done"
      " i32 " HAKO_IR_DECIMAL(NYRT_FAULT_FAULT_VALUE_V1) ", label %%dispose ]\n"
      "dispose:\n"
      "  call void @hako_map_dispose_storage(ptr %%payload)\n"
      "  br label %%done\n"
      "done:\n  ret i32 %%status\n"
      "invalid:\n  call void @llvm.trap()\n  unreachable\n}\n"
      "define internal i32 @hako_map_end_storage(ptr %%frame, i64 %%site, ptr %%payload) alwaysinline {\n"
      "entry:\n"
      "  %%status = call i32 @\"nyash.map.checked_end_v1\"(ptr %%frame, i64 %%site, ptr %%payload)\n"
      "  switch i32 %%status, label %%invalid [ i32 " HAKO_IR_DECIMAL(NYRT_FAULT_NORMAL_VALUE_V1) ", label %%dispose"
      " i32 " HAKO_IR_DECIMAL(NYRT_FAULT_FAULT_VALUE_V1) ", label %%dispose ]\n"
      "dispose:\n"
      "  call void @hako_map_dispose_storage(ptr %%payload)\n"
      "  ret i32 %%status\n"
      "invalid:\n  call void @llvm.trap()\n  unreachable\n}\n"
      "define internal void @hako_map_dispose_storage(ptr %%payload) alwaysinline {\n"
      "entry:\n"
      "  %%disposed = call i32 @\"nyash.map.storage_dispose_v1\"(ptr %%payload)\n"
      "  switch i32 %%disposed, label %%invalid [ i32 " HAKO_IR_DECIMAL(NYRT_FAULT_NORMAL_VALUE_V1) ", label %%done ]\n"
      "done:\n  ret void\n"
      "invalid:\n  call void @llvm.trap()\n  unreachable\n}\n", in->profile);
}

static void lv4_map_declarations(FILE* f, const hako_lv4_input* in) {
  fprintf(f,
      "declare void @llvm.trap()\n"
      "declare i32 @\"nyash.object.checked_map_field_has_v1\"(ptr, i32, i64, i64, i64, i64, ptr, ptr)\n"
      "declare i32 @\"nyash.object.checked_map_field_keys_v1\"(ptr, i32, i64, i64, i64, i64, ptr)\n"
      "declare i32 @\"nyash.array.checked_text_end_v1\"(ptr, i64, i64)\n"
      "declare i32 @\"nyash.object.checked_map_field_get_v1\"(ptr, i32, i64, i64, i64, i64, ptr, i64, ptr)\n"
      "declare i32 @\"nyash.object.checked_map_field_install_indexed_v1\"(ptr, i32, i64, i64, i64, i64, ptr, i64, i64, ptr, ptr)\n"
      "declare i32 @\"nyash.object.checked_map_field_delete_indexed_v1\"(ptr, i32, i64, i64, i64, i64, ptr, ptr)\n"
      "declare i32 @\"nyash.map.storage_init_v1\"(ptr)\n"
      "declare i32 @\"nyash.map.key_init_v1\"(ptr)\n"
      "declare i32 @\"nyash.map.outcome_init_v1\"(ptr)\n"
      "declare i32 @\"nyash.map.checked_new_v1\"(ptr, i32, i64, ptr)\n"
      "declare i32 @\"nyash.map.key_prepare_utf8_v1\"(ptr, i64, ptr, ptr, i64)\n"
      "declare i32 @\"nyash.map.checked_install_indexed_end_v1\"(ptr, i32, i64, ptr, ptr, i64, i64, ptr, ptr)\n"
      "declare i32 @\"nyash.map.checked_install_value_v1\"(ptr, i32, i64, ptr, ptr, i32, i64, ptr)\n"
      "declare i32 @\"nyash.map.checked_install_text_v1\"(ptr, i32, i64, ptr, ptr, ptr, i64, ptr)\n"
      "declare i32 @\"nyash.map.checked_install_empty_array_v1\"(ptr, i32, i64, ptr, ptr, ptr)\n"
      "declare i32 @\"nyash.map.checked_install_borrowed_array_v1\"(ptr, i32, i64, ptr, ptr, ptr, i64, ptr)\n"
      "declare i32 @\"nyash.map.outcome_end_v1\"(ptr, i64, ptr)\n"
      "declare i32 @\"nyash.map.checked_end_v1\"(ptr, i64, ptr)\n"
      "declare i32 @\"nyash.map.checked_get_i64_v1\"(ptr, i64, ptr, ptr, i64, ptr)\n"
      "declare i32 @\"nyash.map.checked_array_length_v1\"(ptr, i64, ptr, ptr, i64, ptr)\n"
      "declare i32 @\"nyash.map.checked_array_index_map_v1\"(ptr, i64, ptr, ptr, i64, i64, ptr)\n"
      "declare i32 @\"nyash.map.checked_get_text_v1\"(ptr, i64, ptr, ptr, i64, ptr)\n"
      "declare i32 @\"nyash.map.storage_dispose_v1\"(ptr)\n"
      "declare i32 @\"nyash.map.storage_move_v1\"(ptr, ptr)\n"
      "declare i32 @\"nyash.map.key_dispose_v1\"(ptr)\n"
      "declare i32 @\"nyash.map.outcome_dispose_v1\"(ptr)\n");
  if (in->counted_map_residence) fprintf(f,
      "declare i32 @\"" NYRT_MAP_COUNTED_INSTALL_SYMBOL_V1 "\"(ptr, i32, i64, ptr, ptr, i64, ptr, ptr)\n"
      "declare i32 @\"" NYRT_MAP_COUNTED_READ_SYMBOL_V1 "\"(ptr, i32, i64, ptr, ptr, i64, i64, ptr)\n");
  for (size_t fi = 0; fi < in->index_count; fi++) {
    hako_lv4_function_index* fn = &in->index[fi];
    for (size_t bi = 0; bi < fn->block_count; bi++) {
      yyjson_val* op = yyjson_obj_get(lv4_term(fn->blocks[bi].block), "operation");
      int key = lv4_is(op, "kind", "map_prepare_key");
      int text_install = lv4_is(op, "kind", "map_install_text");
      int get = lv4_is(op, "kind", "map_checked_get") || lv4_is(op, "kind", NYRT_MAP_COUNTED_READ_OPERATION_V1);
      int array_length = lv4_is(op, "kind", "map_array_length");
      int array_index = lv4_is(op, "kind", "map_array_index_map");
      int text_get = lv4_is(op, "kind", "map_get_text");
      if (!key && !text_install && !get && !array_length && !array_index && !text_get) continue;
      yyjson_val* text = yyjson_obj_get(op, "utf8");
      const unsigned char* bytes = (const unsigned char*)yyjson_get_str(text);
      size_t len = yyjson_get_len(text);
      fprintf(f, "@%s_%zu_%u = private constant [%zu x i8] c\"",
          key ? "map_key" : get ? "map_get" : array_length ? "map_array_length" : array_index ? "map_array_key" :
          text_get ? "map_text_get" : "map_text", fi, fn->blocks[bi].id, len);
      for (size_t i = 0; i < len; i++) fprintf(f, "\\%02X", bytes[i]);
      fprintf(f, "\", align 1\n");
    }
  }
}
