/* Count carrier Ends around a real Print of an Array read. The optional Faults
 * exercise the generated cleanup; they are not a model of real I/O failure. */
#include "../../../include/nyrt_fault_v1.h"
#include <stdint.h>
#include <stdio.h>

uint32_t real_get(void*, uint64_t, int64_t, int64_t, uint64_t*)
    __asm__("__real_nyash.dynamic.checked_array_get_v1");
uint32_t test_get(void*, uint64_t, int64_t, int64_t, uint64_t*)
    __asm__("__wrap_nyash.dynamic.checked_array_get_v1");
uint32_t test_get(void* frame, uint64_t site, int64_t array, int64_t index, uint64_t* out) {
#ifdef TEST_FAIL_GET
  return nyrt_fault_record_static_v1(frame, 9401, site, 0, 0);
#else
  return real_get(frame, site, array, index, out);
#endif
}

uint32_t real_print(void*, uint64_t, const void*) __asm__("__real_nyash.string.checked_print_v1");
uint32_t test_print(void*, uint64_t, const void*) __asm__("__wrap_nyash.string.checked_print_v1");
uint32_t test_print(void* frame, uint64_t site, const void* value) {
#ifdef TEST_FAIL_PRINT
  return nyrt_fault_record_static_v1(frame, 9402, site, 0, 0);
#else
  return real_print(frame, site, value);
#endif
}

uint32_t real_end(void*, uint64_t, uint64_t) __asm__("__real_nyash.dynamic.checked_end_v1");
uint32_t test_end(void*, uint64_t, uint64_t) __asm__("__wrap_nyash.dynamic.checked_end_v1");
uint32_t test_end(void* frame, uint64_t site, uint64_t token) {
  uint32_t status = real_end(frame, site, token);
  fprintf(stderr, "END %u\n", status);
  return status;
}
