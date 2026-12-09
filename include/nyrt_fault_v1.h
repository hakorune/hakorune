#ifndef NYRT_FAULT_V1_H
#define NYRT_FAULT_V1_H

#include <stddef.h>
#include <stdint.h>

/* Selected I64 process projection, after normal Home cleanup.
 * details = { actual signed i64, 0 }; site is issued by the physical input. */
#define NYRT_FAULT_REASON_EXIT_CODE_OUT_OF_RANGE_V1 102u
/* Non-owning process result projection. details = { result kind, 0 };
 * result kind 1 is Bool, 2 is Float. */
#define NYRT_FAULT_REASON_UNSUPPORTED_PROCESS_RESULT_V1 116u
/* Exact FieldSet type failure; details = { expected kind, actual kind }. */
#define NYRT_FAULT_REASON_FIELD_TYPE_MISMATCH_V1 103u
/* Exact FieldSet numeric range failure; details = { actual signed i64, 0 }. */
#define NYRT_FAULT_REASON_FIELD_RANGE_V1 113u
/* Selected exact return violation; details = { violation class, actual }. */
#define NYRT_FAULT_REASON_RETURN_CONTRACT_VIOLATION_V1 115u
#define NYRT_RETURN_NEGATIVE_TO_UNSIGNED_V1 1
#define NYRT_RETURN_OUT_OF_RANGE_V1 2
#define NYRT_RETURN_RUNTIME_TYPE_MISMATCH_V1 3
/* Checked Map scalar read found a present non-i64 payload; details = {0,0}. */
#define NYRT_FAULT_REASON_MAP_NON_SCALAR_READ_V1 104u

/* Checked Array element tags; source enum discriminants are not this ABI. */
#define NYRT_ARRAY_ELEMENT_I8_V1 1u
#define NYRT_ARRAY_ELEMENT_I16_V1 2u
#define NYRT_ARRAY_ELEMENT_I32_V1 3u
#define NYRT_ARRAY_ELEMENT_I64_V1 4u
#define NYRT_ARRAY_ELEMENT_U8_V1 5u
#define NYRT_ARRAY_ELEMENT_U16_V1 6u
#define NYRT_ARRAY_ELEMENT_U32_V1 7u
/* details: conflict={requested tag,0}; adoption={index,subtype};
 * append={subtype,0}. */
#define NYRT_FAULT_REASON_ARRAY_CLAIM_CONFLICT_V1 200u
#define NYRT_FAULT_REASON_ARRAY_EXISTING_ELEMENT_MISMATCH_V1 201u
#define NYRT_FAULT_REASON_ARRAY_APPEND_ELEMENT_MISMATCH_V1 202u
#define NYRT_ARRAY_TYPE_MISMATCH_V1 1
#define NYRT_ARRAY_NEGATIVE_TO_UNSIGNED_V1 2
#define NYRT_ARRAY_OUT_OF_RANGE_V1 3

/* Internal synchronous ABI. Fields are runtime-owned, never copied/mutated by
 * generated code. Storage must be fresh, aligned and uniquely owned at init;
 * after init it remains live until dispose, including through borrowed calls.
 * Null checks do not validate dangling, misaligned or undersized pointers.
 * Diagnostic message pointers have Rust-private allocation provenance.
 * No caller may install borrowed/malloc/registry bytes in these fields. */
typedef struct NyrtFaultDiagnosticV1 {
    uint32_t reason;
    uint32_t reserved;
    uint64_t site;
    int64_t details[2];
    uint8_t *runtime_private_message;
    size_t runtime_private_message_len;
} NyrtFaultDiagnosticV1;

typedef struct NyrtFaultFrameV1 {
    uint32_t abi_version;
    uint32_t primary_present;
    uint32_t suppressed_len;
    uint32_t omitted;
    NyrtFaultDiagnosticV1 primary;
    NyrtFaultDiagnosticV1 suppressed[8];
} NyrtFaultFrameV1;

#if defined(__cplusplus)
#define NYRT_FAULT_ASSERT static_assert
#else
#define NYRT_FAULT_ASSERT _Static_assert
#endif
NYRT_FAULT_ASSERT(offsetof(NyrtFaultDiagnosticV1, site) == 8, "fault site offset");
NYRT_FAULT_ASSERT(offsetof(NyrtFaultDiagnosticV1, details) == 16, "fault detail offset");
NYRT_FAULT_ASSERT(offsetof(NyrtFaultDiagnosticV1, runtime_private_message) == 32,
                  "fault residence offset");
NYRT_FAULT_ASSERT(sizeof(NyrtFaultDiagnosticV1) == 32 + sizeof(void *) + sizeof(size_t),
                  "fault diagnostic size");
NYRT_FAULT_ASSERT(offsetof(NyrtFaultFrameV1, primary) == 16, "fault primary offset");
NYRT_FAULT_ASSERT(offsetof(NyrtFaultFrameV1, suppressed) == 16 + sizeof(NyrtFaultDiagnosticV1),
                  "fault suppressed offset");
NYRT_FAULT_ASSERT(sizeof(NyrtFaultFrameV1) == 16 + 9 * sizeof(NyrtFaultDiagnosticV1),
                  "fault frame size");
#undef NYRT_FAULT_ASSERT

enum {
    NYRT_FAULT_ABI_VERSION_V1 = 1,
    NYRT_FAULT_NORMAL_V1 = 0,
    NYRT_FAULT_FAULT_V1 = 1,
    /* Broken physical contract, NOT a source Fault or a cleanup successor. */
    NYRT_FAULT_INVALID_CONTRACT_V1 = 2
};

#ifdef __cplusplus
extern "C" {
#endif
/* Checked expression String physical ABI. Source proof and Normal/Fault End
 * order remain compiler-owned. Every pointer is live/aligned/nonoverlapping;
 * static text uses exact UTF-8 byte length (NUL is ordinary data). Inactive
 * operand fields and reserved must be zero. Owned pairs are never copied into
 * independently owned values; borrowing never consumes the pair. */
#define NYRT_STRING_STATIC_TEXT_V1 1u
#define NYRT_STRING_OWNED_TEXT_V1 2u
#define NYRT_STRING_NORMAL_INTEGER_V1 3u
#define NYRT_STRING_TAGGED_DYNAMIC_V1 4u
#define NYRT_FAULT_REASON_STRING_WRITE_FAILED_V1 300u
#define NYRT_FAULT_REASON_STRING_ALLOCATION_FAILED_V1 301u
#define NYRT_FAULT_REASON_STRING_TYPE_ERROR_V1 302u
typedef struct NyrtStringOperandV1 {
    uint32_t kind;
    uint32_t reserved;
    const uint8_t *bytes;
    size_t len;
    uint64_t handle;
    uint64_t token;
    int64_t integer;
} NyrtStringOperandV1;
typedef struct NyrtOwnedStringV1 {
    uint64_t handle;
    uint64_t token;
} NyrtOwnedStringV1;
/* Add accepts String + String, signed NormalInteger, one synchronous tagged
 * dynamic value (reserved=source tag 0 Null, 1 I64, 2 Bool, 3 Box; payload is
 * integer), or a live opaque dynamic carrier token. The carrier is borrowed,
 * retains its own End obligation, and is never decoded as a handle/integer.
 * Nullish values record TypeError Fault. Normal publishes
 * one fresh pair, even for empty operands. Failure leaves both out words untouched.
 * Print borrows String/NormalInteger and appends one newline. Writer failure
 * records Fault; the caller still Ends all earlier Normal acquisitions.
 * End validates generation and consumes exactly once, including during Fault
 * cleanup. Identity mismatch is InvalidContract and preserves a valid pair.
 * Allocator termination is fatal, not a returned Fault. */
uint32_t nyrt_string_checked_add_v1(void *, uint64_t,
    const NyrtStringOperandV1 *, const NyrtStringOperandV1 *, NyrtOwnedStringV1 *)
    __asm__("nyash.string.checked_add_v1");
uint32_t nyrt_string_checked_print_v1(void *, uint64_t, const NyrtStringOperandV1 *)
    __asm__("nyash.string.checked_print_v1");
uint32_t nyrt_string_checked_end_v1(void *, uint64_t, uint64_t, uint64_t)
    __asm__("nyash.string.checked_end_v1");
/* Fixed CodePoint operations, independent of legacy indexing env switches.
 * Length counts CPs; IndexOf is a CP index, empty=0 and missing=-1 Normal.
 * Substring clamps each endpoint independently; start>=end yields empty.
 * Full/empty slices still publish a fresh pair; inputs stay borrowed/live.
 * Only Normal writes out. Integer-kind Text operands are InvalidContract. */
/* String comparison is exact scalar-sequence equality / lexicographic order,
 * proper prefix first, without Unicode normalization or locale collation.
 * Both operands are Text-only borrows. Normal writes one Bool word (0 or 1);
 * InvalidContract preserves out and every owned pair. No result lease. */
#define NYRT_STRING_COMPARE_EQ_V1 0u
#define NYRT_STRING_COMPARE_NE_V1 1u
#define NYRT_STRING_COMPARE_LT_V1 2u
#define NYRT_STRING_COMPARE_LE_V1 3u
#define NYRT_STRING_COMPARE_GT_V1 4u
#define NYRT_STRING_COMPARE_GE_V1 5u
/* Exact Text-only read: 0 writes a Bool word, 2 preserves it, never 1. */
uint32_t nyrt_string_compare_text_v1(uint32_t, const NyrtStringOperandV1 *, const NyrtStringOperandV1 *, int64_t *)
    __asm__("nyash.string.compare_text_v1");
uint32_t nyrt_string_checked_compare_v1(void *, uint64_t, uint32_t,
    const NyrtStringOperandV1 *, const NyrtStringOperandV1 *, int64_t *)
    __asm__("nyash.string.checked_compare_v1");
/* Borrow-only Unicode code point count: 0 writes out; 2 leaves out unchanged. */
uint32_t nyrt_string_code_point_count_v1(const NyrtStringOperandV1 *, int64_t *)
    __asm__("nyash.string.code_point_count_v1");
uint32_t nyrt_string_code_point_index_of_v1(const NyrtStringOperandV1* value,
    const NyrtStringOperandV1* needle, int64_t* out) __asm__("nyash.string.code_point_index_of_v1");
uint32_t nyrt_string_code_point_index_of_from_v1(const NyrtStringOperandV1* value,
    const NyrtStringOperandV1* needle, int64_t from, int64_t* out)
    __asm__("nyash.string.code_point_index_of_from_v1");
uint32_t nyrt_string_code_point_last_index_of_from_v1(const NyrtStringOperandV1* value,
    const NyrtStringOperandV1* needle, int64_t from, int64_t* out)
    __asm__("nyash.string.code_point_last_index_of_from_v1");
/* Text-only borrowed input; Normal publishes an independent pair, never Ends input. */
uint32_t nyrt_string_checked_materialize_v1(void *, uint64_t, const NyrtStringOperandV1 *, NyrtOwnedStringV1 *)
    __asm__("nyash.string.checked_materialize_v1");
uint32_t nyrt_string_checked_substring_v1(void *, uint64_t, const NyrtStringOperandV1 *, int64_t, int64_t, NyrtOwnedStringV1 *)
    __asm__("nyash.string.checked_substring_v1");
/* Exact runtime Integer check for each index. A tagged dynamic operand must
 * carry tag 1; all other source tags record TypeError before output publish. */
uint32_t nyrt_string_checked_substring_operands_v1(void *, uint64_t,
    const NyrtStringOperandV1 *, const NyrtStringOperandV1 *, const NyrtStringOperandV1 *, NyrtOwnedStringV1 *)
    __asm__("nyash.string.checked_substring_operands_v1");

uint32_t nyrt_fault_frame_init_v1(void *) __asm__("nyash.fault.frame_init_v1");
uint32_t nyrt_fault_record_static_v1(void *, uint32_t, uint64_t, int64_t, int64_t)
    __asm__("nyash.fault.record_static_v1");
/* Final entry reports before disposal. Disposal invalidates the frame and
 * releases each retained message once; it does not free caller storage. */
uint32_t nyrt_fault_frame_dispose_v1(void *) __asm__("nyash.fault.frame_dispose_v1");
/* Final entry only: reporting status, NOT Normal/Fault. 0=reported,
 * -1=invalid frame, -2=sink failure. Dispose remains mandatory after failure. */
int32_t nyrt_fault_report_final_v1(const void *) __asm__("nyash.fault.report_final_v1");
/* profile 1=SafeMutex, 2=SingleThreadExact. Layout tags are exact i64 (1)
 * or checked Dynamic (12); count zero permits NULL. Pointers must not overlap.
 * InvalidContract never records a source Fault. Result is written only Normal.
 * No operation infers source permissions; generated callers supply published
 * definition/type/layout and destruction admission. */
uint32_t nyrt_object_checked_new_v1(void *, uint32_t, uint64_t, int64_t,
    const uint32_t *, size_t, int64_t *) __asm__("nyash.object.checked_new_v1");
uint32_t nyrt_object_checked_field_set_v1(void *, uint32_t, uint64_t, int64_t,
    int64_t, size_t, int64_t) __asm__("nyash.object.checked_field_set_v1");
/* Exact source read: Normal writes out; InvalidContract leaves it unchanged.
 * Never returns source Fault, records a diagnostic or substitutes zero. */
uint32_t nyrt_object_checked_field_get_i64_v1(uint32_t, int64_t, int64_t,
    size_t, int64_t *) __asm__("nyash.object.checked_field_get_i64_v1");
/* Fallible exact received read: same checked-object Fault 100/101 law as Set.
 * Normal alone writes out. InvalidContract and Fault preserve the out-slot. */
uint32_t nyrt_object_checked_field_get_fallible_i64_v1(void *, uint32_t, uint64_t,
    int64_t, int64_t, size_t, int64_t *)
    __asm__("nyash.object.checked_field_get_fallible_i64_v1");
/* Selected object-field residence: payload and outcome are one atomic store.
 * Null=0, Fresh=1, Forward=2; payload never establishes ownership. Installation
 * requires an unassigned slot; scalar writers cannot overwrite it. The source
 * caller authorizes transfer/borrowing and keeps Forward support alive.
 * Reads write all columns only on Normal; reserved is always zero. */
typedef struct NyrtObjectResidenceV1 {
  int64_t value;
  uint32_t outcome;
  uint32_t reserved;
} NyrtObjectResidenceV1;
uint32_t nyrt_object_checked_residence_set_v1(void *, uint32_t, uint64_t,
    int64_t, int64_t, size_t, int64_t, int64_t, uint32_t)
    __asm__("nyash.object.checked_residence_set_v1");
uint32_t nyrt_object_checked_residence_get_v1(uint32_t, int64_t, int64_t,
    size_t, int64_t, NyrtObjectResidenceV1 *)
    __asm__("nyash.object.checked_residence_get_v1");
/* Checked Dynamic strong-slot extension. Optional target descriptor words are
 * {bytes=32,version=1,value size/align,outcome size/align,end descriptor size/align},
 * encoded little-endian. Admit this descriptor before emitting these entries.
 * Outcome placement is fresh/aligned and distinct from every input/frame.
 * Value copies are BORROWED observations, never new Home/Text obligations.
 * Descriptor is an immutable live published constant binding kind/profile/type
 * and the source-selected complete End. A null descriptor explicitly requests
 * a no-Home scalar residence. Unique Text/object/Array residences are admitted;
 * stored borrowed, Shared, self-contained carrier and Map profiles remain
 * unsupported here. Even scalar payloads do not imply no carrier obligation.
 * Replace Normal consumes candidate and publishes Ready(old), including Empty.
 * Failure leaves candidate caller-owned and outcome Unissued. End consumes
 * Ready BEFORE callback, releases every lock, and preserves first Fault.
 * No callback runs in Drop. Ready cannot dispose; Consumed cannot End twice.
 * Take leaves known Empty and returns the same current obligation. The source
 * destructor still owns parent fini, reverse declaration order and outer End.
 * Plain reclaim refuses nonempty Dynamic fields. Empty/kind mismatch reads
 * Fault without writing out. Get kind=0 is a tagged borrow observation for a
 * source-proved tag test (such as null comparison), never Empty/default output
 * or an owning Dynamic result. No failed-read retry selects this observation.
 * Compatibility getters/setters never admit this ABI. */
extern const unsigned char nyash_object_field_abi_descriptor_v1[32];
#define NYRT_OBJECT_STORAGE_DYNAMIC_V1 12u
#define NYRT_FIELD_EMPTY_V1 0u
#define NYRT_FIELD_NULL_V1 1u
#define NYRT_FIELD_I64_V1 2u
#define NYRT_FIELD_BOOL_V1 3u
#define NYRT_FIELD_TEXT_V1 4u
#define NYRT_FIELD_OBJECT_V1 5u
#define NYRT_FIELD_ARRAY_V1 6u
typedef struct NyrtDynamicFieldValueV1 {
    uint32_t kind, reserved;
    int64_t value;
    uint64_t token;
} NyrtDynamicFieldValueV1;
typedef uint32_t (*NyrtDynamicFieldEndV1)(void *, uint64_t, const NyrtDynamicFieldValueV1 *);
typedef struct NyrtDynamicFieldEndDescriptorV1 {
    uint32_t profile, kind;
    int64_t type_id;
    NyrtDynamicFieldEndV1 end;
} NyrtDynamicFieldEndDescriptorV1;
/* Complete source End has attempted every field in reverse order and consumed
 * detached outcomes, with hook completed or NoHook. This is outer-only and
 * still refuses nonempty Dynamic slots. PlainI64 admission is unchanged. */
uint32_t nyrt_object_home_release_completed_fields_v1(void *, uint32_t, uint64_t,
    int64_t, int64_t) __asm__("nyash.object.home_release_completed_fields_v1");
uint32_t nyrt_object_field_outcome_init_v1(void *) __asm__("nyash.object.field_outcome_init_v1");
uint32_t nyrt_object_checked_dynamic_replace_v1(void *, uint32_t, uint64_t,
    int64_t, int64_t, size_t, const NyrtDynamicFieldValueV1 *,
    const NyrtDynamicFieldEndDescriptorV1 *, void *) __asm__("nyash.object.checked_dynamic_replace_v1");
/* First-write variant: require Empty under the same guard before commit. */
uint32_t nyrt_object_checked_dynamic_initialize_v1(void *, uint32_t, uint64_t,
    int64_t, int64_t, size_t, const NyrtDynamicFieldValueV1 *,
    const NyrtDynamicFieldEndDescriptorV1 *, void *) __asm__("nyash.object.checked_dynamic_initialize_v1");
uint32_t nyrt_object_checked_dynamic_get_v1(void *, uint32_t, uint64_t,
    int64_t, int64_t, size_t, uint32_t, NyrtDynamicFieldValueV1 *) __asm__("nyash.object.checked_dynamic_get_v1");
/* Borrow Null or an exact object class from the same live Dynamic residence.
 * nullable=0 requires a nonnull source refinement; nullable=1 admits Null.
 * No Home is acquired; output is written only on Normal. */
uint32_t nyrt_object_checked_object_field_borrow_v1(void *, uint32_t, uint64_t,
    int64_t, int64_t, size_t, int64_t, uint32_t, int64_t *) __asm__("nyash.object.checked_object_field_borrow_v1");
uint32_t nyrt_object_checked_dynamic_take_v1(void *, uint32_t, uint64_t,
    int64_t, int64_t, size_t, void *) __asm__("nyash.object.checked_dynamic_take_v1");
/* SafeMutex only: source-exclusive initialized Live Map -> stable field Home.
 * Requires Empty atomically; every Fault preserves source and destination.
 * Normal publishes the detached Empty outcome.
 * Borrow requires a retained exact field loan, excludes replacement/End, and
 * never grants ownership. Generic Dynamic get/replace do not accept Maps. */
uint32_t nyrt_object_checked_map_field_install_v1(void *, uint32_t, uint64_t,
    int64_t, int64_t, size_t, void *, void *) __asm__("nyash.object.checked_map_field_install_v1");
uint32_t nyrt_object_checked_map_field_borrow_v1(void *, uint32_t, uint64_t,
    int64_t, int64_t, size_t, void **) __asm__("nyash.object.checked_map_field_borrow_v1");
/* Synchronous field borrow then exact Text-key presence. Out is Bool 0/1 on
 * Normal only; no Map view or Text ownership escapes. The caller must evaluate
 * receiver/key source effects in order and retain the receiver through return. */
uint32_t nyrt_object_checked_map_field_has_v1(void *, uint32_t, uint64_t,
    int64_t, int64_t, size_t, const NyrtStringOperandV1 *, int64_t *)
    __asm__("nyash.object.checked_map_field_has_v1");
/* Same checked field borrow, then independent keys snapshot. Normal alone
 * publishes a Text Array, ended with array.checked_text_end_v1 by its caller. */
uint32_t nyrt_object_checked_map_field_keys_v1(void *, uint32_t, uint64_t,
    int64_t, int64_t, size_t, int64_t *)
    __asm__("nyash.object.checked_map_field_keys_v1");
/* Same field/Text admission, then class-qualified indexed borrow. Only missing
 * returns Normal/0; present wrong kind/class Faults. Normal returns a nonowning
 * handle, with no claim/End authority. Source retains exact holder/key/slot
 * support through the final use; Fault/Invalid leaves out unchanged. */
uint32_t nyrt_object_checked_map_field_get_v1(void *, uint32_t, uint64_t,
    int64_t, int64_t, size_t, const NyrtStringOperandV1 *, int64_t, int64_t *)
    __asm__("nyash.object.checked_map_field_get_v1");
/* Field receiver then Text key, same complete-End indexed install protocol.
 * Outcome must be initialized/unissued and nonoverlapping. Precommit Fault
 * keeps candidate caller-owned; Normal transfers it once. Old End is explicit
 * map.outcome_end: its later Fault never restores the replaced entry.
 * Descriptor must outlive the installed residence; SafeMutex only. */
uint32_t nyrt_object_checked_map_field_install_indexed_v1(void *, uint32_t, uint64_t,
    int64_t, int64_t, size_t, const NyrtStringOperandV1 *, int64_t, int64_t,
    const NyrtDynamicFieldEndDescriptorV1 *, void *)
    __asm__("nyash.object.checked_map_field_install_indexed_v1");
/* Field receiver then Text key: detach the entry into an initialized, unissued
 * outcome (empty if absent). Normal publishes only that outcome; the detached
 * payload's complete End is the caller's explicit map.outcome_end. */
uint32_t nyrt_object_checked_map_field_delete_indexed_v1(void *, uint32_t, uint64_t,
    int64_t, int64_t, size_t, const NyrtStringOperandV1 *, void *)
    __asm__("nyash.object.checked_map_field_delete_indexed_v1");
uint32_t nyrt_object_field_outcome_end_v1(void *, uint64_t, void *) __asm__("nyash.object.field_outcome_end_v1");
uint32_t nyrt_object_field_outcome_dispose_v1(void *) __asm__("nyash.object.field_outcome_dispose_v1");
uint32_t nyrt_object_reclaim_unpublished_v1(void *, uint32_t, uint64_t, int64_t,
    int64_t) __asm__("nyash.object.reclaim_unpublished_v1");
uint32_t nyrt_object_home_release_plain_i64_v1(void *, uint32_t, uint64_t, int64_t,
    int64_t) __asm__("nyash.object.home_release_plain_i64_v1");
/* Native Array only: same live aligned exclusive frame/nonoverlapping pointer
 * contract as above. New writes its out-slot only on Normal. Bool is exactly
 * uint32 0/1; F64 is double, I64 is never a handle-or-integer carrier.
 * Returned contract failures record Fault and preserve Array state. Malformed
 * frame/tag/Bool/handle yields InvalidContract without mutation or recording.
 * Success does not clear a previous Fault. Fatal allocator failure/OS kill
 * has no returned-result or cleanup guarantee. Release uses nyrt_handle_release_h. */
uint32_t nyrt_array_checked_new_v1(void *, uint64_t, int64_t *)
    __asm__("nyash.array.checked_new_v1");
/* Independently source-proved unclaimed Boxed(empty) only. Retires once before
 * registry release; other profiles/state reject without consumption. This is
 * not a general Array End or a source ownership/emptiness issuer. */
uint32_t nyrt_array_checked_empty_end_v1(void *, uint64_t, int64_t)
    __asm__("nyash.array.checked_empty_end_v1");
/* Source-selected Text residence only: canonical String values / native Text
 * storage, unclaimed, retired once, detached values dropped outside state gate.
 * Numeric/mixed/object payloads reject without consumption. */
uint32_t nyrt_array_checked_text_end_v1(void *, uint64_t, int64_t)
    __asm__("nyash.array.checked_text_end_v1");
/* Whole immutable Main ingress snapshot. UTF-8 slices may contain NUL.
 * Normal alone publishes out. Before publication all elements stay local RAII. */
typedef struct { const uint8_t *data; size_t length; } nyrt_script_argument_utf8_v1;
uint32_t nyrt_array_checked_script_arguments_new_v1(void *, uint64_t,
    const nyrt_script_argument_utf8_v1 *, size_t, int64_t *)
    __asm__("nyash.array.checked_script_arguments_new_v1");
uint32_t nyrt_array_checked_claim_v1(void *, uint64_t, int64_t, uint32_t)
    __asm__("nyash.array.checked_claim_v1");
uint32_t nyrt_array_checked_append_i64_v1(void *, uint64_t, int64_t, int64_t)
    __asm__("nyash.array.checked_append_i64_v1");
uint32_t nyrt_array_checked_append_bool_v1(void *, uint64_t, int64_t, uint32_t)
    __asm__("nyash.array.checked_append_bool_v1");
uint32_t nyrt_array_checked_append_f64_v1(void *, uint64_t, int64_t, double)
    __asm__("nyash.array.checked_append_f64_v1");
/* Strict Static/Owned Text operand; copies into the Array without consuming
 * the input pair. Receiver is checked before descriptor decode, and typed
 * element mismatch records the existing append Fault without mutation. */
uint32_t nyrt_array_checked_append_text_v1(void *, uint64_t, int64_t,
    const NyrtStringOperandV1 *) __asm__("nyash.array.checked_append_text_v1");
/* Borrow a live Dynamic result; the caller retains its End on all outcomes. */
uint32_t nyrt_array_checked_append_dynamic_v1(void *, uint64_t, int64_t, uint64_t)
    __asm__("nyash.array.checked_append_dynamic_v1");
/* Source-issued append-only object slots. Descriptor is an immutable live AOT
 * constant; its address and all fields must be identical at every operation.
 * Profiles: 1=SafeMutex, 2=SingleThreadExact; nullable is exactly 0/1.
 * Child indexed handles are negative, null is zero, Array handles positive.
 * Normal append is the sole transfer point; refusal preserves the candidate.
 * Reservation failure records Fault205 before commit. Get publishes only on
 * Normal; missing/null is zero, invalid descriptor/state never publishes.
 * End callback ABI matches the canonical compiled complete End, runs outside
 * Array AND registry locks and must record returned Fault in the same frame.
 * End continues after Fault, then retires the Array residence. InvalidContract
 * is unrecoverable; Ending/Ended cannot revive. This physical descriptor does
 * not issue source transfer authority or replace compiler final bindings. */
typedef uint32_t (*NyrtArrayOwnedEndV1)(void *, int64_t, uint64_t);
typedef struct NyrtArrayOwnedDescriptorV1 {
    uint32_t profile;
    uint32_t nullable;
    int64_t type_id;
    NyrtArrayOwnedEndV1 end;
} NyrtArrayOwnedDescriptorV1;
/* Compiler-issued immutable descriptor; profile selects the payload store,
 * while the Shared cell and each of its handle tokens are thread-confined.
 * New transfers only on Normal; Release consumes on Normal and Fault. */
typedef struct NyrtSharedDescriptorV1 {
    uint32_t abi;
    uint32_t profile;
    int64_t type_id;
    uint32_t (*end)(void *, int64_t, uint64_t);
} NyrtSharedDescriptorV1;
uint32_t nyrt_shared_checked_new_v1(void *, uint64_t, const NyrtSharedDescriptorV1 *, int64_t, int64_t *)
    __asm__("nyash.shared.checked_new_v1");
uint32_t nyrt_shared_checked_clone_v1(void *, uint64_t, const NyrtSharedDescriptorV1 *, int64_t, int64_t *)
    __asm__("nyash.shared.checked_clone_v1");
uint32_t nyrt_shared_checked_borrow_v1(void *, uint64_t, const NyrtSharedDescriptorV1 *, int64_t, int64_t *)
    __asm__("nyash.shared.checked_borrow_v1");
uint32_t nyrt_shared_checked_release_v1(void *, uint64_t, const NyrtSharedDescriptorV1 *, int64_t)
    __asm__("nyash.shared.checked_release_v1");
uint32_t nyrt_array_checked_owned_claim_v1(void *, uint64_t, int64_t, const NyrtArrayOwnedDescriptorV1 *)
    __asm__("nyash.array.checked_owned_claim_v1");
uint32_t nyrt_array_checked_owned_append_v1(void *, uint64_t, int64_t, const NyrtArrayOwnedDescriptorV1 *, int64_t)
    __asm__("nyash.array.checked_owned_append_v1");
uint32_t nyrt_array_checked_owned_get_v1(void *, uint64_t, int64_t, const NyrtArrayOwnedDescriptorV1 *, int64_t, int64_t *)
    __asm__("nyash.array.checked_owned_get_v1");
uint32_t nyrt_array_checked_owned_end_v1(void *, uint64_t, int64_t, const NyrtArrayOwnedDescriptorV1 *)
    __asm__("nyash.array.checked_owned_end_v1");
/* Separate append-only opaque Dynamic carrier profile. The immutable AOT
 * descriptor is {version=1,reserved=0}; it never carries an object End thunk.
 * Claim applies to an empty residence. End detaches the owner's obligations
 * before releasing the handle. This profile does not expose Get or clone. */
typedef struct NyrtArrayDynamicCarrierDescriptorV1 {
    uint32_t version;
    uint32_t reserved;
} NyrtArrayDynamicCarrierDescriptorV1;
uint32_t nyrt_array_checked_carrier_claim_v1(void *, uint64_t, int64_t,
    const NyrtArrayDynamicCarrierDescriptorV1 *) __asm__("nyash.array.checked_carrier_claim_v1");
uint32_t nyrt_array_checked_carrier_end_v1(void *, uint64_t, int64_t,
    const NyrtArrayDynamicCarrierDescriptorV1 *) __asm__("nyash.array.checked_carrier_end_v1");
/* Checked Map ABI: opaque region sizes/alignment come only from descriptor V2.
 * All regions are initialized, aligned, nonoverlapping and synchronous. Init
 * requires fresh unique bytes, not a live value. Key UTF-8 prepare precedes child
 * evaluation; a null byte pointer is permitted only at length zero. Ready key
 * may be cancelled by dispose. Live Map/Ready outcome disposal rejects.
 * End callbacks retain no mutable ABI borrows; outcomes consume before end.
 * Native key cancellation never issues source Home/finalization semantics. */
uint32_t nyrt_map_storage_init_v1(void *) __asm__("nyash.map.storage_init_v1");
uint32_t nyrt_map_checked_new_v1(void *, uint32_t, uint64_t, void *) __asm__("nyash.map.checked_new_v1");
uint32_t nyrt_map_key_init_v1(void *) __asm__("nyash.map.key_init_v1");
uint32_t nyrt_map_key_prepare_utf8_v1(void *, uint64_t, void *, const uint8_t *, size_t) __asm__("nyash.map.key_prepare_utf8_v1");
uint32_t nyrt_map_key_dispose_v1(void *) __asm__("nyash.map.key_dispose_v1");
uint32_t nyrt_map_outcome_init_v1(void *) __asm__("nyash.map.outcome_init_v1");
uint32_t nyrt_map_checked_install_indexed_v1(void *, uint32_t, uint64_t, void *, void *, int64_t, int64_t, void *) __asm__("nyash.map.checked_install_indexed_v1");
/* Complete source End, outside Map locks, borrowed through the same FaultFrame.
 * Immutable descriptor is retained on commit; rejection leaves caller Home intact.
 * The legacy indexed entry above remains numeric/NoHook only. */
uint32_t nyrt_map_checked_install_indexed_end_v1(void *, uint32_t, uint64_t, void *, void *, int64_t, int64_t, const NyrtDynamicFieldEndDescriptorV1 *, void *) __asm__("nyash.map.checked_install_indexed_end_v1");
/* Borrowed Array payload. `elements` points to `len` live Map storage
 * pointers owned by the caller's MapLocal cleanup; the installed residence
 * never ends those child Maps. */
uint32_t nyrt_map_checked_install_borrowed_array_v1(void *, uint32_t, uint64_t, void *, void *, const void *const *, size_t, void *) __asm__("nyash.map.checked_install_borrowed_array_v1");
/* Checked Map value kinds. Bool payload is exactly 0 or 1. The borrowed-handle
 * kind stores a non-consuming handle snapshot: the map never owns the target
 * and an i64 read on the entry records Fault 104. */
#define NYRT_MAP_VALUE_I64 1u
#define NYRT_MAP_VALUE_BOOL 2u
#define NYRT_MAP_VALUE_BORROWED_HANDLE 3u
uint32_t nyrt_map_checked_install_value_v1(void *, uint32_t, uint64_t, void *, void *, uint32_t, int64_t, void *) __asm__("nyash.map.checked_install_value_v1");
/* Checked Map scalar read: Normal writes the i64 to out. A missing key
 * records Fault 114 (details {0,0}) and a present non-i64 payload records
 * Fault 104; both leave out unchanged.
 * The key is validated UTF-8 caller input — no key storage is consumed.
 * The read never ends, moves, or borrows the map lease. */
uint32_t nyrt_map_checked_get_i64_v1(void *, uint64_t, void *, const uint8_t *, size_t, int64_t *) __asm__("nyash.map.checked_get_i64_v1");
/* Presence is kind-independent and writes exactly 0/1. Indexed borrow writes
 * zero for missing, or the existing nonowning handle of the requested type.
 * Wrong payload/class records Fault101; every failure leaves out unchanged.
 * UTF-8 keys share key_prepare normalization. Neither read issues a Home or
 * exposes the complete-End descriptor. Caller must keep the SAME Map entry
 * and holder live; instantaneous native identity validation is not that proof.
 * Indexed borrow supports only profile1 (SafeMutex) and positive type ids. */
uint32_t nyrt_map_checked_has_v1(void *, uint64_t, void *, const uint8_t *, size_t, int64_t *) __asm__("nyash.map.checked_has_v1");
/* Checked native Map pointer -> fresh, sorted public-text keys Array handle.
 * Map/payloads are unchanged. Normal alone publishes out; the source-selected
 * caller owns the independent Array and ends it with checked_text_end_v1.
 * This never accepts a legacy MapBox host handle. */
uint32_t nyrt_map_checked_keys_v1(void *, uint64_t, void *, int64_t *)
    __asm__("nyash.map.checked_keys_v1");
uint32_t nyrt_map_checked_borrow_indexed_v1(void *, uint32_t, uint64_t, void *, const uint8_t *, size_t, int64_t, int64_t *) __asm__("nyash.map.checked_borrow_indexed_v1");
/* T2-alpha borrowed read descriptors. Storage is caller-owned and fresh; the
 * descriptors carry no End authority and are consumed only by the next read.
 * The selected lifecycle emitter allocates these with the target Map storage
 * size/alignment, which is required to be at least these fixed layouts. */
typedef struct NyrtMapViewStorageV1 {
    uint64_t magic;
    uint32_t state;
    uint32_t reserved;
    void *parent_map;
    const void *child_map;
} NyrtMapViewStorageV1;
typedef struct NyrtTextViewStorageV1 {
    uint64_t magic;
    uint32_t state;
    uint32_t reserved;
    const uint8_t *bytes;
    size_t len;
} NyrtTextViewStorageV1;
/* ArrayIndexMap faults: missing=105, bounds=106, non-array=107, non-map=108. */
#define NYRT_FAULT_REASON_MAP_ARRAY_MISSING_V1 105u
#define NYRT_FAULT_REASON_MAP_ARRAY_BOUNDS_V1 106u
#define NYRT_FAULT_REASON_MAP_ARRAY_NON_ARRAY_V1 107u
#define NYRT_FAULT_REASON_MAP_ARRAY_NON_MAP_V1 108u
/* MapGetText faults: missing=109, present non-text=110. */
#define NYRT_FAULT_REASON_MAP_TEXT_MISSING_V1 109u
#define NYRT_FAULT_REASON_MAP_TEXT_NON_TEXT_V1 110u
/* Checked Map scalar read found no entry for the key; details = {0,0}.
 * Check presence with checked_has_v1 first. (Decision 2026-11-13.) */
#define NYRT_FAULT_REASON_MAP_SCALAR_MISSING_V1 114u
/* ArrayLength faults: missing=111, present non-array=112. */
#define NYRT_FAULT_REASON_MAP_ARRAY_LENGTH_MISSING_V1 111u
#define NYRT_FAULT_REASON_MAP_ARRAY_LENGTH_NON_ARRAY_V1 112u
uint32_t nyrt_map_checked_array_index_map_v1(void *, uint64_t, void *, const uint8_t *, size_t, int64_t, void *) __asm__("nyash.map.checked_array_index_map_v1");
uint32_t nyrt_map_checked_get_text_v1(void *, uint64_t, void *, const uint8_t *, size_t, void *) __asm__("nyash.map.checked_get_text_v1");
uint32_t nyrt_map_checked_array_length_v1(void *, uint64_t, void *, const uint8_t *, size_t, int64_t *) __asm__("nyash.map.checked_array_length_v1");
uint32_t nyrt_map_outcome_end_v1(void *, uint64_t, void *) __asm__("nyash.map.outcome_end_v1");
uint32_t nyrt_map_outcome_dispose_v1(void *) __asm__("nyash.map.outcome_dispose_v1");
uint32_t nyrt_map_checked_end_v1(void *, uint64_t, void *) __asm__("nyash.map.checked_end_v1");
uint32_t nyrt_map_storage_dispose_v1(void *) __asm__("nyash.map.storage_dispose_v1");
#ifdef __cplusplus
}
#endif

#endif
