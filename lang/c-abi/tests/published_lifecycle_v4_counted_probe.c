/* Observation of the issued object's existing storage and Fault events. */
#include <assert.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include "../../../include/nyrt_fault_v1.h"
#include "../../../include/nyrt_observe_v1.h"

static unsigned allocations, ends, releases, reclaims, faults;
static uint64_t *pending_header, *observed_header;

void* __real_malloc(size_t size);
void __real_free(void* address);
void real_event(uint32_t representation, uint32_t event)
    __asm__("__real_nyash.observe.object_storage_event_v1");
uint32_t real_init(void* frame) __asm__("__real_nyash.fault.frame_init_v1");
int32_t real_report(const void* frame) __asm__("__real_nyash.fault.report_final_v1");

static void counts(void) {
  printf("OBJECT alloc=%u end=%u free=%u reclaim=%u fault=%u\n",
      allocations, ends, releases, reclaims, faults);
}

uint32_t wrap_init(void* frame) __asm__("__wrap_nyash.fault.frame_init_v1");
uint32_t wrap_init(void* frame) {
  assert(atexit(counts) == 0);
  return real_init(frame);
}

void* __wrap_malloc(size_t size) {
  void* address = __real_malloc(size);
  if (size == 32) pending_header = address;
  return address;
}

void __wrap_free(void* address) {
  if (address && address == observed_header) observed_header = NULL;
  __real_free(address);
}

void wrap_event(uint32_t representation, uint32_t event)
    __asm__("__wrap_nyash.observe.object_storage_event_v1");
void wrap_event(uint32_t representation, uint32_t event) {
  if (representation == NYRT_OBSERVE_DIRECT) {
    switch (event) {
      case NYRT_OBSERVE_ALLOC:
        assert(pending_header && !observed_header);
        observed_header = pending_header;
        pending_header = NULL;
        ++allocations;
        break;
      case NYRT_OBSERVE_END:
        assert(observed_header && *observed_header == 0);
        ++ends;
        break;
      case NYRT_OBSERVE_FREE: ++releases; break;
      case NYRT_OBSERVE_RECLAIM: ++reclaims; break;
    }
  }
  real_event(representation, event);
}

int32_t wrap_report(const void* frame) __asm__("__wrap_nyash.fault.report_final_v1");
int32_t wrap_report(const void* frame) {
  const NyrtFaultFrameV1* report = frame;
  ++faults;
  printf("FAULT reason=%u site=%llu\n",
      report->primary.reason, (unsigned long long)report->primary.site);
  return real_report(frame);
}
