/* Both checked usize boundaries on the existing signed Integer carrier. */
static void lv4_emit_usize_comparisons(FILE* f, uint32_t value, int64_t min, int64_t max,
    const char* prefix, const char* negative, const char* outside, const char* normal) {
  fprintf(f, "  %%%s_negative = icmp slt i64 %%v%u, %lld\n", prefix, value, (long long)min);
  if (max == INT64_MAX) {
    fprintf(f, "  br i1 %%%s_negative, label %%%s, label %%%s\n",
        prefix, negative, normal);
  } else {
    fprintf(f, "  br i1 %%%s_negative, label %%%s, label %%%s_upper\n%s_upper:\n",
        prefix, negative, prefix, prefix);
    fprintf(f, "  %%%s_above = icmp sgt i64 %%v%u, %lld\n",
        prefix, value, (long long)max);
    fprintf(f, "  br i1 %%%s_above, label %%%s, label %%%s\n",
        prefix, outside, normal);
  }
}

/* Bare and Invoke FieldSet retain the same reason, details and Fault edge. */
static void lv4_emit_usize_field_range(FILE* f, uint32_t b, size_t ri,
    uint32_t stored, unsigned long long site, const char* fault_label) {
  char prefix[64], negative[64], normal[64];
  snprintf(prefix, sizeof(prefix), "rc%u_%zu", b, ri);
  snprintf(negative, sizeof(negative), "rcf%u_%zu", b, ri);
  snprintf(normal, sizeof(normal), "fst%u_%zu", b, ri);
  lv4_emit_usize_comparisons(f, stored, 0, INT64_MAX, prefix, negative, negative, normal);
  fprintf(f,
      "%s:\n"
      "  %%rcs%u_%zu = call i32 @\"nyash.fault.record_static_v1\"(ptr %%frame, i32 %u, i64 %llu, i64 %%v%u, i64 0)\n"
      "  %%rco%u_%zu = icmp eq i32 %%rcs%u_%zu, " HAKO_IR_DECIMAL(NYRT_FAULT_FAULT_VALUE_V1) "\n"
      "  br i1 %%rco%u_%zu, label %%%s, label %%invalid\n%s:\n",
      negative, b, ri, NYRT_FAULT_REASON_FIELD_RANGE_V1, site, stored,
      b, ri, b, ri, b, ri, fault_label, normal);
}
