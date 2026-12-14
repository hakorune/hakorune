/* Inline ordinary-Box counter operations. No runtime export or Shared cell.
 * Retain acquires nothing on overflow; Release owns decrement and full End. */
static int lv4_counted_emit(FILE* f, yyjson_val* op,
    uint32_t block, const char* normal, const char* fault) {
  uint32_t object = lv4_u(op, "object_id"), value = lv4_u(op, "value");
  unsigned long long site = yyjson_get_uint(yyjson_obj_get(op, "site"));
  fprintf(f,
      "  %%counted_live%u = icmp ne i64 %%v%u, 0\n"
      "  br i1 %%counted_live%u, label %%counted_present%u, label %%%s\n"
      "counted_present%u:\n",
      block, value, block, block,
      yyjson_is_true(yyjson_obj_get(op, "nullable")) ? normal : "invalid", block);
  if (lv4_is(op, "kind", "counted_box_retain")) {
    fprintf(f,
        "  %%counted_ptr%u = inttoptr i64 %%v%u to ptr\n"
        "  %%counted_count%u = load i64, ptr %%counted_ptr%u, align 8\n"
        "  %%counted_valid%u = icmp ne i64 %%counted_count%u, 0\n"
        "  br i1 %%counted_valid%u, label %%counted_check%u, label %%invalid\n"
        "counted_check%u:\n"
        "  %%counted_full%u = icmp eq i64 %%counted_count%u, -1\n"
        "  br i1 %%counted_full%u, label %%counted_fault%u, label %%counted_acquire%u\n"
        "counted_acquire%u:\n"
        "  %%counted_next%u = add i64 %%counted_count%u, 1\n"
        "  store i64 %%counted_next%u, ptr %%counted_ptr%u, align 8\n"
        "  br label %%%s\n"
        "counted_fault%u:\n"
        "  %%counted_status%u = call i32 @\"nyash.fault.record_static_v1\"(ptr %%frame, i32 %u, i64 %llu, i64 0, i64 0)\n"
        "  switch i32 %%counted_status%u, label %%invalid [ i32 " HAKO_IR_DECIMAL(NYRT_FAULT_FAULT_VALUE_V1) ", label %%%s ]\n",
        block, value, block, block, block, block, block, block, block,
        block, block, block, block, block, block,
        block, block, block, block, normal, block,
        block, NYRT_FAULT_REASON_STORAGE_UNAVAILABLE_V1, site, block, fault);
  } else {
    char target[16];
    hako_counted_target placement = hako_physical_counted_target(op);
    if (placement == HAKO_COUNTED_OBJECT) snprintf(target, sizeof(target), "%u", object);
    else snprintf(target, sizeof(target), "%s", placement == HAKO_COUNTED_MAP ? "map" : "array");
    fprintf(f,
        "  %%counted_status%u = call i32 @hako_lifecycle_end_%s(ptr %%frame, i64 %%v%u, i64 %llu)\n"
        "  switch i32 %%counted_status%u, label %%invalid [ i32 " HAKO_IR_DECIMAL(NYRT_FAULT_NORMAL_VALUE_V1) ", label %%%s i32 " HAKO_IR_DECIMAL(NYRT_FAULT_FAULT_VALUE_V1) ", label %%%s ]\n",
        block, target, value, site, block, normal, fault);
  }
  return !ferror(f);
}
