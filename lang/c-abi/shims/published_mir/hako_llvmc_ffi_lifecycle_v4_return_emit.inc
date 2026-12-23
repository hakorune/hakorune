static void lv4_emit_contract_fault(FILE* f, const char* label,
    unsigned long long site, unsigned cause, const char* actual) {
  fprintf(f,
      "%s:\n"
      "  %%%s_status = call i32 @\"nyash.fault.record_static_v1\"(ptr %%frame, i32 %u, i64 %llu, i64 %u, i64 %s)\n"
      "  switch i32 %%%s_status, label %%invalid [ i32 " HAKO_IR_DECIMAL(NYRT_FAULT_FAULT_VALUE_V1) ", label %%fault ]\n",
      label, label, NYRT_FAULT_REASON_RETURN_CONTRACT_VIOLATION_V1,
      site, cause, actual, label);
}

/* The decoder already bound each site to its function and exact Return. */
static int lv4_emit_return_contract(FILE* f, const hako_lv4_input* in,
    yyjson_val* fn, size_t fi, yyjson_val* term, uint32_t block) {
  yyjson_val* checked = yyjson_obj_get(term, "contract_site");
  if (!checked) return 1;
  yyjson_val* contracts = yyjson_obj_get(in->root, "return_contracts");
  yyjson_val* contract = NULL;
  for (size_t i = 0; i < yyjson_arr_size(contracts); i++) {
    yyjson_val* row = yyjson_arr_get(contracts, i);
    if (lv4_u(row, "function") == fi) {
      contract = row;
      break;
    }
  }
  if (!contract) return 0;
  uint32_t value = lv4_u(term, "value");
  int kind = lv4_input_type(in, fn, value);
  if (kind != LV4_I64 && kind != LV4_TAGGED) return 0;
  int64_t min = (int64_t)yyjson_get_uint(yyjson_obj_get(contract, "min"));
  int64_t max = (int64_t)yyjson_get_uint(yyjson_obj_get(contract, "max"));
  unsigned long long site = (unsigned long long)yyjson_get_uint(checked);
  char prefix[64], negative[64], outside[64], normal[64], actual[64];
  snprintf(prefix, sizeof(prefix), "ret_range_%u", block);
  snprintf(negative, sizeof(negative), "ret_negative_%u", block);
  snprintf(outside, sizeof(outside), "ret_outside_%u", block);
  snprintf(normal, sizeof(normal), "ret_checked_%u", block);
  if (kind == LV4_TAGGED) {
    char mismatch[64];
    snprintf(mismatch, sizeof(mismatch), "ret_type_%u", block);
    snprintf(actual, sizeof(actual), "%%ret_actual_kind_%u", block);
    fprintf(f,
        "  %s = zext i32 %%k%u to i64\n"
        "  %%ret_integer_%u = icmp eq i32 %%k%u, %u\n"
        "  br i1 %%ret_integer_%u, label %%ret_numeric_%u, label %%%s\n",
        actual, value, block, value, NYRT_DYNAMIC_TAG_I64_V1, block, block, mismatch);
    lv4_emit_contract_fault(f, mismatch, site, NYRT_RETURN_RUNTIME_TYPE_MISMATCH_V1, actual);
    fprintf(f, "ret_numeric_%u:\n", block);
  }
  lv4_emit_usize_comparisons(f, value, min, max, prefix, negative, outside, normal);
  snprintf(actual, sizeof(actual), "%%v%u", value);
  lv4_emit_contract_fault(f, negative, site, NYRT_RETURN_NEGATIVE_TO_UNSIGNED_V1, actual);
  if (max != INT64_MAX)
    lv4_emit_contract_fault(f, outside, site, NYRT_RETURN_OUT_OF_RANGE_V1, actual);
  fprintf(f, "%s:\n", normal);
  return 1;
}

/* Return output from the existing admitted function. This child issues no
 * identity, lease, result role, or source permission; ferror stays with owner. */
static int lv4_emit_return(FILE* f, const hako_lv4_input* in,
    yyjson_val* fn, size_t fi, yyjson_val* term, uint32_t b, size_t ri,
    int birth, int ordinary_map, int ordinary) {
  if (!lv4_emit_return_contract(f, in, fn, fi, term, b)) return 0;
  if (birth || lv4_is(fn, "role", "ordinary_unit")) fprintf(f, "  ret i32 " HAKO_IR_DECIMAL(NYRT_FAULT_NORMAL_VALUE_V1) "\n");
  else if (lv4_is(fn, "role", "ordinary_nullable_text") &&
      lv4_is(lv4_def(fn, lv4_u(term, "value")), "op", "const_null")) {
    /* The null pair (0, 0) owns nothing; the common Fault path writes neither. */
    fprintf(f,
        "  store i64 0, ptr %%out_text, align 8\n"
        "  %%return_token%u = getelementptr inbounds %%nyrt.string.owned, ptr %%out_text, i32 0, i32 1\n"
        "  store i64 0, ptr %%return_token%u, align 8\n  ret i32 " HAKO_IR_DECIMAL(NYRT_FAULT_NORMAL_VALUE_V1) "\n", b, b);
  }
  else if (lv4_is(fn, "role", "ordinary_text") || lv4_is(fn, "role", "ordinary_nullable_text")) {
    uint32_t value = lv4_u(term, "value");
    /* Both words belong to one live source residence. Only the admitted
       Normal Return moves them; the common Fault path writes neither. */
    fprintf(f,
        "  store i64 %%v%u, ptr %%out_text, align 8\n"
        "  %%return_token%u = getelementptr inbounds %%nyrt.string.owned, ptr %%out_text, i32 0, i32 1\n"
        "  store i64 %%t%u, ptr %%return_token%u, align 8\n  ret i32 " HAKO_IR_DECIMAL(NYRT_FAULT_NORMAL_VALUE_V1) "\n",
        value, b, value, b);
  }
  else if (ordinary_map) {
    /* Move the live lease into caller-owned storage, then dispose the
       moved-from slot. The caller owns the resulting live map. */
    uint32_t value = lv4_u(term, "value");
    fprintf(f,
        "  %%mv%u = call i32 @\"nyash.map.storage_move_v1\"(ptr %%out_map, ptr %%v%u)\n"
        "  %%mv_ok%u = icmp eq i32 %%mv%u, " HAKO_IR_DECIMAL(NYRT_FAULT_NORMAL_VALUE_V1) "\n"
        "  br i1 %%mv_ok%u, label %%mv_step%u, label %%invalid\nmv_step%u:\n"
        "  %%md%u = call i32 @\"nyash.map.storage_dispose_v1\"(ptr %%v%u)\n"
        "  %%md_ok%u = icmp eq i32 %%md%u, " HAKO_IR_DECIMAL(NYRT_FAULT_NORMAL_VALUE_V1) "\n"
        "  br i1 %%md_ok%u, label %%mv_done%u, label %%invalid\nmv_done%u:\n"
        "  ret i32 " HAKO_IR_DECIMAL(NYRT_FAULT_NORMAL_VALUE_V1) "\n",
        b, value, b, b, b, b, b, b, value, b, b, b, b, b);
  }
  else if (ordinary) {
    uint32_t value = lv4_u(term, "value");
    if (!yyjson_obj_get(term, "contract_site") && lv4_is(fn, "role", "ordinary_i64") &&
        lv4_input_type(in, fn, value) == LV4_TAGGED) {
      /* Return admission has already discharged the function's obligations. */
      lv4_emit_tagged_integer_check(f, value, b, ri, 0, "fault", 1);
    }
    if (hako_physical_object_result_role(fn) && !lv4_emit_object_return_outcome(f, in, fn, term, b)) return 0;
    fprintf(f, "  store i64 %%v%u, ptr %%out_i64, align 8\n  ret i32 " HAKO_IR_DECIMAL(NYRT_FAULT_NORMAL_VALUE_V1) "\n", value);
  }
  else if (lv4_is(fn, "role", "root_unsupported")) {
    /* Evaluation and cleanup are done, and no earlier Fault reached here. */
    fprintf(f,
        "  %%record%u = call i32 @\"nyash.fault.record_static_v1\"(ptr %%frame, i32 %u, i64 %llu, i64 %u, i64 0)\n"
        "  %%record_ok%u = icmp eq i32 %%record%u, " HAKO_IR_DECIMAL(NYRT_FAULT_FAULT_VALUE_V1) "\n"
        "  br i1 %%record_ok%u, label %%fault, label %%invalid\n",
        b, NYRT_FAULT_REASON_UNSUPPORTED_PROCESS_RESULT_V1, (unsigned long long)in->result_site,
        hako_physical_result_kind(fn), b, b, b);
  }
  else if (lv4_is(fn, "role", "root_unit")) {
    fprintf(f,
        "  %%disposed%u = call i32 @\"nyash.fault.frame_dispose_v1\"(ptr %%frame)\n"
        "  %%dispose_ok%u = icmp eq i32 %%disposed%u, " HAKO_IR_DECIMAL(NYRT_FAULT_NORMAL_VALUE_V1) "\n"
        "  %%result%u = select i1 %%dispose_ok%u, i64 0, i64 " HAKO_IR_DECIMAL(NYRT_PROCESS_FAULT_EXIT_V1) "\n"
        "  ret i64 %%result%u\n", b, b, b, b, b, b);
  } else {
    uint32_t value = lv4_u(term, "value");
    fprintf(f,
        "  %%range_ok%u = icmp ule i64 %%v%u, 255\n"
        "  br i1 %%range_ok%u, label %%exit%u, label %%range%u\nexit%u:\n"
        "  %%disposed%u = call i32 @\"nyash.fault.frame_dispose_v1\"(ptr %%frame)\n"
        "  %%dispose_ok%u = icmp eq i32 %%disposed%u, " HAKO_IR_DECIMAL(NYRT_FAULT_NORMAL_VALUE_V1) "\n"
        "  %%result%u = select i1 %%dispose_ok%u, i64 %%v%u, i64 " HAKO_IR_DECIMAL(NYRT_PROCESS_FAULT_EXIT_V1) "\n"
        "  ret i64 %%result%u\nrange%u:\n"
        "  %%record%u = call i32 @\"nyash.fault.record_static_v1\"(ptr %%frame, i32 %u, i64 %llu, i64 %%v%u, i64 0)\n"
        "  %%record_ok%u = icmp eq i32 %%record%u, " HAKO_IR_DECIMAL(NYRT_FAULT_FAULT_VALUE_V1) "\n"
        "  br i1 %%record_ok%u, label %%fault, label %%invalid\n",
        b, value, b, b, b, b, b, b, b, b, b, value, b, b,
        b, NYRT_FAULT_REASON_EXIT_CODE_OUT_OF_RANGE_V1, (unsigned long long)in->result_site, value, b, b, b);
  }
  return !ferror(f);
}
