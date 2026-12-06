#ifdef HAKO_EMIT_CARRIER_TEXT_PROBE
#include "../shims/hako_llvmc_ffi.c"

int main(void) {
  const char operand[] = "{\"kind\":\"borrowed_text\",\"value\":1}";
  yyjson_doc* doc = yyjson_read(operand, sizeof(operand) - 1, 0);
  if (!doc) return 1;
  puts("%nyrt.string.operand = type { i32, i32, ptr, i64, i64, i64, i64 }");
  puts("declare i32 @nyash.string.code_point_count_v1(ptr, ptr)");
  puts("define i32 @check_carrier_text(i32 %k1, i64 %v1, ptr %count) {");
  puts("entry:\n  %strarg0_0 = alloca %nyrt.string.operand, align 8");
  lv4_string_operand_emit(stdout, yyjson_doc_get_root(doc), 0, 0, 0);
  puts("  %status = call i32 @nyash.string.code_point_count_v1(ptr %strarg0_0, ptr %count)");
  puts("  ret i32 %status\ninvalid:\n  ret i32 2\n}");
  yyjson_doc_free(doc);
  return ferror(stdout);
}
#else
#include "../../../include/nyrt_dynamic_invocation_v1.h"
#include <stdio.h>

uint32_t check_carrier_text(uint32_t tag, uint64_t payload, int64_t* count);

uint32_t real_borrow(void *, uint64_t, uint64_t, NyrtStringOperandV1 *, uint32_t *, uint64_t *)
    __asm__("__real_nyash.dynamic.checked_borrow_tagged_v1");
uint32_t test_borrow(void *frame, uint64_t site, uint64_t token, NyrtStringOperandV1 *text,
    uint32_t *tag, uint64_t *payload)
    __asm__("__wrap_nyash.dynamic.checked_borrow_tagged_v1");
uint32_t test_borrow(void *frame, uint64_t site, uint64_t token, NyrtStringOperandV1 *text,
    uint32_t *tag, uint64_t *payload) {
  uint32_t status = real_borrow(frame, site, token, text, tag, payload);
  if (status == NYRT_FAULT_NORMAL_V1) {
    if (*tag == 4) {
      int64_t length = -1;
      if (*payload != (uintptr_t)text || text->token != token || text->kind != 5 ||
          check_carrier_text(*tag, *payload, &length) != NYRT_FAULT_NORMAL_V1 || length != 2)
        return NYRT_FAULT_INVALID_CONTRACT_V1;
    } else if ((*tag == 0 && *payload != 0) || (*tag == 1 && *payload != 7) ||
               (*tag == 2 && *payload != 1)) {
      return NYRT_FAULT_INVALID_CONTRACT_V1;
    }
    fprintf(stderr, "BORROW %u\n", *tag);
  }
  return status;
}

uint32_t real_end(void *, uint64_t, uint64_t) __asm__("__real_nyash.dynamic.checked_end_v1");
uint32_t test_end(void *frame, uint64_t site, uint64_t token)
    __asm__("__wrap_nyash.dynamic.checked_end_v1");
uint32_t test_end(void *frame, uint64_t site, uint64_t token) {
  uint32_t status = real_end(frame, site, token);
  fprintf(stderr, "END %u\n", status);
  return status;
}
#endif
