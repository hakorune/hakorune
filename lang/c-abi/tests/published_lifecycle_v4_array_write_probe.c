/* Read back a local Array after each checked write and at its End. An
 * optional injected append Fault (HAKO_TEST_APPEND_FAULT=<n>) and InvalidContract
 * on the n-th append (HAKO_TEST_APPEND_INVALID=<n>) or indexed write
 * (HAKO_TEST_WRITE_INVALID=<n>) exercise both edges. */
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include "../../../include/nyrt_fault_v1.h"

int64_t slot_len(int64_t handle) __asm__("nyash.array.slot_len_h");
int64_t slot_load(int64_t handle, int64_t index) __asm__("nyash.array.slot_load_hi");
uint32_t real_append(void*, uint64_t, int64_t, int64_t) __asm__("__real_nyash.array.checked_append_i64_v1");
uint32_t real_set(void*, uint64_t, int64_t, int64_t, int64_t) __asm__("__real_nyash.array.checked_set_i64_v1");
uint32_t real_insert(void*, uint64_t, int64_t, int64_t, int64_t) __asm__("__real_nyash.array.checked_insert_i64_v1");
void __real_nyrt_handle_release_h(int64_t);

static unsigned appends, writes, ends;

static void show(const char* label, uint64_t site, uint32_t status, int64_t handle) {
  printf("%s site=%llu status=%u [", label, (unsigned long long)site, status);
  int64_t n = slot_len(handle);
  for (int64_t i = 0; i < n; i++) printf(i ? ",%lld" : "%lld", (long long)slot_load(handle, i));
  printf("]\n");
  fflush(stdout);
}

static int nth(const char* name, unsigned count) {
  const char* value = getenv(name);
  return value && (unsigned)atoi(value) == count;
}

uint32_t wrap_append(void* frame, uint64_t site, int64_t handle, int64_t value)
    __asm__("__wrap_nyash.array.checked_append_i64_v1");
uint32_t wrap_append(void* frame, uint64_t site, int64_t handle, int64_t value) {
  ++appends;
  uint32_t status = nth("HAKO_TEST_APPEND_FAULT", appends)
      ? nyrt_fault_record_static_v1(frame, 900u, site, value, 0)
      : nth("HAKO_TEST_APPEND_INVALID", appends) ? 2u : real_append(frame, site, handle, value);
  show("APPEND", site, status, handle);
  return status;
}

static uint32_t indexed(const char* label, uint32_t (*real)(void*, uint64_t, int64_t, int64_t, int64_t),
    void* frame, uint64_t site, int64_t handle, int64_t index, int64_t value) {
  uint32_t status = nth("HAKO_TEST_WRITE_INVALID", ++writes) ? 2u : real(frame, site, handle, index, value);
  show(label, site, status, handle);
  return status;
}

uint32_t wrap_set(void*, uint64_t, int64_t, int64_t, int64_t) __asm__("__wrap_nyash.array.checked_set_i64_v1");
uint32_t wrap_set(void* frame, uint64_t site, int64_t handle, int64_t index, int64_t value) {
  return indexed("SET", real_set, frame, site, handle, index, value);
}

uint32_t wrap_insert(void*, uint64_t, int64_t, int64_t, int64_t) __asm__("__wrap_nyash.array.checked_insert_i64_v1");
uint32_t wrap_insert(void* frame, uint64_t site, int64_t handle, int64_t index, int64_t value) {
  return indexed("INSERT", real_insert, frame, site, handle, index, value);
}

void __wrap_nyrt_handle_release_h(int64_t handle) {
  ++ends;
  show("END", 0, 0, handle);
  __real_nyrt_handle_release_h(handle);
}
