/* Shared pair transport for ordinary borrows and Normal-only Birth moves. */
static void lv4_emit_nullable_actual_tags(FILE* f, const hako_lv4_input* in, yyjson_val* args, uint32_t b) {
        for (size_t i = 0; i < yyjson_arr_size(args); i++) {
          yyjson_val* arg = yyjson_arr_get(args, i);
          uint32_t value = lv4_u(arg, "value");
          if (lv4_is(arg, "kind", "nullable_typed_object"))
            fprintf(f,
                "  %%nol%u_%u_%zu = icmp ne i64 %%v%u, 0\n"
                "  %%nok%u_%u_%zu = select i1 %%nol%u_%u_%zu, i32 %u, i32 %u\n",
                value, b, i, value, value, b, i, value, b, i, lv4_typed_store_tag(in), NYRT_DYNAMIC_TAG_NULL_V1);
        }

}
static int lv4_emit_pair_actual(FILE* f, const hako_lv4_input* in, yyjson_val* arg, uint32_t b, size_t i) {
  uint32_t value = lv4_u(arg, "value");
  yyjson_val* tag = yyjson_obj_get(arg, "kind");
  if (yyjson_is_uint(tag)) {
    uint32_t raw = (uint32_t)yyjson_get_uint(tag);
    fprintf(f, ", i32 %u, i64 %%v%u", raw == NYRT_DYNAMIC_TAG_HANDLE_V1 ? lv4_typed_store_tag(in) : raw, value);
  }
  else if (lv4_is(arg, "kind", "borrowed_text"))
    fprintf(f, ", i32 %u, i64 %%textbits%u_%zu", NYRT_DYNAMIC_TAG_TEXT_V1, b, i);
  else if (lv4_is(arg, "kind", "borrowed_carrier"))
    fprintf(f, ", i32 %%bk%u_%zu, i64 %%bv%u_%zu", b, i, b, i);
  else if (lv4_is(arg, "kind", "tagged"))
    fprintf(f, ", i32 %%k%u, i64 %%v%u", value, value);
  else if (lv4_is(arg, "kind", "nullable_typed_object"))
    fprintf(f, ", i32 %%nok%u_%u_%zu, i64 %%v%u", value, b, i, value);
  else return 0;
  return 1;
}

/* A rejected Integer view has no payload to publish. The admitted Fault
 * destination is selected by the caller, including any MIR cleanup edge. */
static void lv4_emit_integer_tag_check(FILE* f, const char* tag, uint32_t block,
    size_t row, size_t operand, const char* fault_label, int record_type_error) {
  char prefix[96];
  snprintf(prefix, sizeof(prefix), "integer_kind_%u_%zu_%zu", block, row, operand);
  fprintf(f, "  %%%s_ok = icmp eq i32 %s, %u\n", prefix, tag, NYRT_DYNAMIC_TAG_I64_V1);
  if (record_type_error) {
    fprintf(f,
        "  br i1 %%%s_ok, label %%%s_next, label %%%s_fault\n%s_fault:\n"
        "  %%%s_status = call i32 @\"nyash.fault.record_static_v1\"(ptr %%frame, i32 %u, i64 0, i64 0, i64 0)\n"
        "  switch i32 %%%s_status, label %%invalid [ i32 " HAKO_IR_DECIMAL(NYRT_FAULT_FAULT_VALUE_V1) ", label %%%s ]\n",
        prefix, prefix, prefix, prefix, prefix,
        NYRT_FAULT_REASON_STRING_TYPE_ERROR_V1, prefix, fault_label);
  } else {
    fprintf(f, "  br i1 %%%s_ok, label %%%s_next, label %%%s\n",
        prefix, prefix, fault_label);
  }
  fprintf(f, "%s_next:\n", prefix);
}

static void lv4_emit_tagged_integer_check(FILE* f, uint32_t value, uint32_t block,
    size_t row, size_t operand, const char* fault_label, int record_type_error) {
  char tag[32];
  snprintf(tag, sizeof(tag), "%%k%u", value);
  lv4_emit_integer_tag_check(f, tag, block, row, operand, fault_label, record_type_error);
}

static void lv4_call_borrow_alloca(FILE* f, uint32_t b, size_t i) {
  fprintf(f,
      "  %%btext%u_%zu = alloca %%nyrt.string.operand, align 8\n"
      "  %%btag%u_%zu = alloca i32, align 4\n"
      "  %%bpayload%u_%zu = alloca i64, align 8\n",
      b,i, b,i, b,i);
}

static void lv4_emit_carrier_actual(FILE* f, uint32_t value, uint32_t b, size_t i,
    unsigned long long site) {
  fprintf(f,
      "  %%bs%u_%zu = call i32 @\"nyash.dynamic.checked_borrow_tagged_v1\"(ptr %%frame, i64 %llu, i64 %%v%u, ptr %%btext%u_%zu, ptr %%btag%u_%zu, ptr %%bpayload%u_%zu)\n"
      "  switch i32 %%bs%u_%zu, label %%invalid [ i32 " HAKO_IR_DECIMAL(NYRT_FAULT_NORMAL_VALUE_V1) ", label %%borrow%u_%zu ]\nborrow%u_%zu:\n"
      "  %%bk%u_%zu = load i32, ptr %%btag%u_%zu, align 4\n"
      "  %%bv%u_%zu = load i64, ptr %%bpayload%u_%zu, align 8\n",
      b,i,site,value,b,i,b,i,b,i, b,i,b,i,b,i, b,i,b,i, b,i,b,i);
}
