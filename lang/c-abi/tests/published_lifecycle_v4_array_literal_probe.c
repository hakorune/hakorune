/* Count Array releases around the real Text appends of an Array literal. The
 * optional Fault exercises the generated cleanup of the incomplete Array. */
#include "../../../include/nyrt_fault_v1.h"
#include <stdint.h>
#include <stdio.h>

uint32_t real_append(void*, uint64_t, int64_t, const void*)
    __asm__("__real_nyash.array.checked_append_text_v1");
uint32_t test_append(void*, uint64_t, int64_t, const void*)
    __asm__("__wrap_nyash.array.checked_append_text_v1");
uint32_t test_append(void* frame, uint64_t site, int64_t array, const void* value) {
  static int calls;
  ++calls;
#ifdef TEST_FAIL_APPEND
  if (calls == TEST_FAIL_APPEND) return nyrt_fault_record_static_v1(frame, 9403, site, 0, 0);
#endif
  return real_append(frame, site, array, value);
}

void __real_nyrt_handle_release_h(int64_t);
void __wrap_nyrt_handle_release_h(int64_t handle) {
  fprintf(stderr, "RELEASE\n");
  __real_nyrt_handle_release_h(handle);
}
