#ifndef NYRT_PLUGIN_INVOKE_CHECKED_V1_H
#define NYRT_PLUGIN_INVOKE_CHECKED_V1_H

#include <stdint.h>

struct nyrt_plugin_slice_v1 {
    const uint8_t *bytes;
    uint32_t length;
};

struct nyrt_plugin_value_v1 {
    uint32_t kind; /* 0 unit, 1 signed i64, 2 owned host handle */
    uint32_t reserved;
    int64_t payload;
};

struct nyrt_plugin_declaration_v1 {
    struct nyrt_plugin_slice_v1 provider;
    struct nyrt_plugin_slice_v1 library;
    struct nyrt_plugin_slice_v1 config;
    struct nyrt_plugin_slice_v1 box_name;
    struct nyrt_plugin_slice_v1 selector;
    struct nyrt_plugin_slice_v1 artifact_sha256;
    uint32_t abi_version;
    uint32_t type_id;
    uint32_t role; /* 0 prepare (birth descriptor), 1 birth, 2 method, 3 release */
    uint32_t method_id;
    const uint32_t *parameter_kinds;
    uint32_t parameter_count;
    uint32_t result_kind;
};

uint32_t nyrt_plugin_invoke_checked_v1(
    const struct nyrt_plugin_declaration_v1 *declaration,
    int64_t receiver,
    const struct nyrt_plugin_value_v1 *arguments,
    uint32_t argument_count,
    struct nyrt_plugin_value_v1 *out);

#endif
