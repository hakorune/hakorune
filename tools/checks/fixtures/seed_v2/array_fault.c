/* Observer linked only into the two seed regression fixtures. */
#include "nyrt_fault_v1.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static struct {
    uintptr_t out_address;
    int64_t handle;
} observed_arrays[7];
static unsigned attempts;

static int selected(const char *mode) {
    const char *setting = getenv("AB1_TEST_FAULT");
    return setting && strcmp(setting, mode) == 0;
}

static uint32_t inject_fault(void *frame, uint64_t site) {
    return nyrt_fault_record_static_v1(
        frame, NYRT_FAULT_REASON_STORAGE_UNAVAILABLE_V1, site, 0, 0);
}

uint32_t real_new(void *, uint64_t, int64_t *) __asm__("__real_nyash.array.checked_new_v1");
uint32_t wrap_new(void *, uint64_t, int64_t *) __asm__("__wrap_nyash.array.checked_new_v1");
uint32_t wrap_new(void *frame, uint64_t site, int64_t *out) {
    if (attempts == sizeof(observed_arrays) / sizeof(observed_arrays[0])) {
        abort();
    }
    unsigned index = attempts++;
    observed_arrays[index].out_address = (uintptr_t)out;
    if (index == 0 && selected("new-first")) {
        /* No handle or Normal-only result is produced on this edge. */
        fprintf(stderr, "new_fault %u\n", index + 1);
        return inject_fault(frame, site);
    }
    uint32_t status = real_new(frame, site, out);
    if (status == NYRT_FAULT_NORMAL_V1) {
        observed_arrays[index].handle = *out;
        fprintf(stderr, "new %u\n", index + 1);
    }
    return status;
}

static unsigned array_number(int64_t handle) {
    for (unsigned i = 0; i < attempts; ++i) {
        if (observed_arrays[i].out_address && observed_arrays[i].handle == handle) {
            return i + 1;
        }
    }
    abort();
}

uint32_t real_empty_end(void *, uint64_t, int64_t) __asm__("__real_nyash.array.checked_empty_end_v1");
uint32_t wrap_empty_end(void *, uint64_t, int64_t) __asm__("__wrap_nyash.array.checked_empty_end_v1");
uint32_t wrap_empty_end(void *frame, uint64_t site, int64_t handle) {
    unsigned number = array_number(handle);
    uint32_t status = real_empty_end(frame, site, handle);
    fprintf(stderr, "end_empty %u %u\n", number, status);
    /* Fail the reported End only after the real End consumes the handle. */
    if (status == NYRT_FAULT_NORMAL_V1 && number == 1 && selected("old-end")) {
        return inject_fault(frame, site);
    }
    return status;
}

uint32_t real_text_end(void *, uint64_t, int64_t) __asm__("__real_nyash.array.checked_text_end_v1");
uint32_t wrap_text_end(void *, uint64_t, int64_t) __asm__("__wrap_nyash.array.checked_text_end_v1");
uint32_t wrap_text_end(void *frame, uint64_t site, int64_t handle) {
    unsigned number = array_number(handle);
    uint32_t status = real_text_end(frame, site, handle);
    fprintf(stderr, "end_text %u %u\n", number, status);
    return status;
}

void __real_free(void *);
void __wrap_free(void *pointer) {
    /* The counted Array projection places the out-slot after its i64 header.
       Compare addresses only. The actual free always uses the original ptr. */
    for (unsigned i = 0; pointer && i < attempts; ++i) {
        if (observed_arrays[i].out_address == (uintptr_t)pointer + sizeof(int64_t)) {
            observed_arrays[i].out_address = 0;
            fprintf(stderr, "free %u\n", i + 1);
            break;
        }
    }
    __real_free(pointer);
}
