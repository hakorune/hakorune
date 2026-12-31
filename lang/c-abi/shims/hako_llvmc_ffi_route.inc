/* Reuse the existing direct-harness process boundary.  In particular,
 * Windows runs the command through an explicit CreateProcessA(cmd.exe /S /C)
 * wrapper so quoted compiler paths remain intact when the invocation-owned
 * input, output, or log directory contains spaces. */
#include "hako_aot_child_process.inc"

static const char* hako_llvmc_capture_harness_compiler(char** err_out) {
  const char* llvmc = getenv("NYASH_NY_LLVM_COMPILER");
  if (!llvmc || !*llvmc) llvmc = "target/release/ny-llvmc";
  if (!hako_llvmc_file_exists(llvmc)) {
    hako_set_last_error("NOT_FOUND");
    set_err_owned(err_out, "ny-llvmc not found (NYASH_NY_LLVM_COMPILER)");
    return NULL;
  }
  return llvmc;
}

static int compile_json_compat_harness_execute(const char* llvmc,
    const char* json_in, const char* obj_out, char** err_out) {
  hako_llvmc_harness_log log = {{0}, 0};
  char cmd[4096];
  char* first_line;
  int n;
  int rc;
  struct HakoAotDirectHarnessEnv child_env;
  if (hako_llvmc_harness_log_build_template(
          log.path, sizeof(log.path)) != 0) {
    hako_set_last_error("FAILED");
    return set_err_owned(err_out, "hako_llvmc harness log path too long");
  }
  n = snprintf(
      cmd,
      sizeof(cmd),
      "\"%s\" --driver harness --in \"%s\" --emit obj --out \"%s\" 2> \"%s\"",
      llvmc,
      json_in,
      obj_out,
      log.path);
  if (n <= 0 || (size_t)n >= sizeof(cmd)) {
    hako_set_last_error("FAILED");
    return set_err_owned(err_out, "hako_llvmc harness compile command too long");
  }
  if (hako_llvmc_harness_log_reserve(&log) != 0) {
    hako_llvmc_harness_log_cleanup(&log);
    hako_set_last_error("FAILED");
    return set_err_owned(err_out, "hako_llvmc harness log create failed");
  }
  n = snprintf(
      cmd,
      sizeof(cmd),
      "\"%s\" --driver harness --in \"%s\" --emit obj --out \"%s\" 2> \"%s\"",
      llvmc,
      json_in,
      obj_out,
      log.path);
  if (n <= 0 || (size_t)n >= sizeof(cmd)) {
    hako_llvmc_harness_log_cleanup(&log);
    hako_set_last_error("FAILED");
    return set_err_owned(err_out, "hako_llvmc harness compile command too long");
  }
  remove(obj_out);
  hako_aot_capture_direct_harness_env(&child_env);
  rc = hako_aot_run_direct_harness_process(cmd, &child_env);
  hako_llvmc_emit_route_trace(
      "child",
      (rc == 0 && hako_llvmc_file_exists(obj_out)) ? "success" : "failure",
      "ny-llvmc",
      "driver=harness");
  if (rc == 0 && hako_llvmc_file_exists(obj_out)) {
    hako_llvmc_harness_log_cleanup(&log);
    return 0;
  }
  hako_set_last_error("FAILED");
  first_line = hako_llvmc_read_first_line_owned(log.path);
  hako_llvmc_harness_log_cleanup(&log);
  if (first_line) {
    if (err_out) {
      *err_out = first_line;
    } else {
      free(first_line);
    }
    return -1;
  }
  if (rc == 0) {
    return set_err_owned(err_out, "ny-llvmc harness compile finished without object");
  }
  return set_err_owned(err_out, "ny-llvmc harness compile failed");
}

static yyjson_val* hako_llvmc_find_entry_function(yyjson_val* fns) {
  size_t i;
  yyjson_val* fallback = NULL;
  if (!(fns && yyjson_is_arr(fns))) {
    return NULL;
  }
  for (i = 0; i < yyjson_arr_size(fns); i++) {
    yyjson_val* candidate = yyjson_arr_get(fns, i);
    const char* name = candidate ? yyjson_get_str(yyjson_obj_get(candidate, "name")) : NULL;
    if (!name) {
      continue;
    }
    if (strcmp(name, "main") == 0) {
      return candidate;
    }
    if (!fallback && strcmp(name, "ny_main") == 0) {
      fallback = candidate;
    }
  }
  /* Only a named entry: a component (no `main`) has none, and the first
   * function is never taken in its place. */
  return fallback;
}

/*
 * Selected Dynamic has two physical identities.  Keep this census beside the
 * ordinary entry finder, but never make the ordinary finder choose the
 * selected helper.  The returned view borrows the one parsed JSON document;
 * it does not copy metadata or invent a launch-to-helper call.
 */
typedef struct hako_llvmc_selected_dynamic_identity_view {
  yyjson_val* launch_fn;
  size_t launch_index;
  yyjson_val* helper_fn;
  size_t helper_index;
  yyjson_val* helper_metadata;
} hako_llvmc_selected_dynamic_identity_view;

static int hako_llvmc_selected_dynamic_metadata_flags(
    yyjson_val* fn,
    int* has_receipt,
    int* has_admission) {
  yyjson_val* metadata = fn ? yyjson_obj_get(fn, "metadata") : NULL;
  yyjson_val* receipt = metadata ? yyjson_obj_get(metadata, "a_prime_i64_physical_receipt") : NULL;
  yyjson_val* admission = metadata
      ? yyjson_obj_get(metadata, "dynamic_v2_aot_call_admission_v2")
      : NULL;
  if (has_receipt) *has_receipt = receipt && yyjson_is_obj(receipt);
  if (has_admission) *has_admission = admission && yyjson_is_obj(admission);
  if ((receipt && !yyjson_is_obj(receipt)) ||
      (admission && !yyjson_is_obj(admission))) return -1;
  return 0;
}

static int hako_llvmc_selected_dynamic_parameter_signature_valid(yyjson_val* fn) {
  yyjson_val* params = fn ? yyjson_obj_get(fn, "params") : NULL;
  size_t count;
  long long values[4];
  if (!(params && yyjson_is_arr(params))) return 0;
  count = yyjson_arr_size(params);
  if (count != 4) return 0;
  for (size_t i = 0; i < count; i++) {
    yyjson_val* value = yyjson_arr_get(params, i);
    if (!(value && yyjson_is_int(value))) return 0;
    values[i] = (long long)yyjson_get_sint(value);
    if (values[i] < 0) return 0;
    for (size_t prior = 0; prior < i; prior++) {
      if (values[prior] == values[i]) return 0;
    }
  }
  return 1;
}

/* 1 = selected dual view, 0 = ordinary module, -1 = malformed selected view. */
static int hako_llvmc_census_selected_dynamic_identity(
    yyjson_val* root,
    hako_llvmc_selected_dynamic_identity_view* out) {
  yyjson_val* fns = root ? yyjson_obj_get(root, "functions") : NULL;
  size_t launch_count = 0;
  size_t helper_count = 0;
  int launch_has_zero_params = 0;
  if (out) memset(out, 0, sizeof(*out));
  if (!(fns && yyjson_is_arr(fns))) return -1;

  for (size_t i = 0; i < yyjson_arr_size(fns); i++) {
    yyjson_val* fn = yyjson_arr_get(fns, i);
    yyjson_val* params = fn ? yyjson_obj_get(fn, "params") : NULL;
    yyjson_val* metadata = fn ? yyjson_obj_get(fn, "metadata") : NULL;
    const char* name = fn ? yyjson_get_str(yyjson_obj_get(fn, "name")) : NULL;
    int has_receipt = 0;
    int has_admission = 0;
    int marker_status = hako_llvmc_selected_dynamic_metadata_flags(
        fn, &has_receipt, &has_admission);
    if (!name || marker_status < 0) return -1;

    if (strcmp(name, "main") == 0 || strcmp(name, "ny_main") == 0) {
      launch_count++;
      if (launch_count == 1) {
        launch_has_zero_params =
            params && yyjson_is_arr(params) && yyjson_arr_size(params) == 0;
        if (out) {
          out->launch_fn = fn;
          out->launch_index = i;
        }
      }
      if (has_receipt || has_admission) return -1;
    }

    if (has_receipt || has_admission) {
      if (!has_receipt || !has_admission || helper_count != 0 ||
          !hako_llvmc_selected_dynamic_parameter_signature_valid(fn)) return -1;
      helper_count++;
      if (out) {
        out->helper_fn = fn;
        out->helper_index = i;
        out->helper_metadata = metadata;
      }
    }
  }

  if (helper_count == 0) return 0;
  if (launch_count != 1 || !launch_has_zero_params || helper_count != 1 || !out ||
      out->launch_fn == out->helper_fn) return -1;
  return 1;
}

static int hako_llvmc_rune_trace_enabled(void) {
  const char* v = getenv("NYASH_RUNE_TRACE");
  return (v && v[0] == '1');
}

static const char* hako_llvmc_selected_rune_name(yyjson_val* rune) {
  yyjson_val* name = rune ? yyjson_obj_get(rune, "name") : NULL;
  return (name && yyjson_is_str(name)) ? yyjson_get_str(name) : NULL;
}

static const char* hako_llvmc_selected_rune_arg0(yyjson_val* rune) {
  yyjson_val* args = rune ? yyjson_obj_get(rune, "args") : NULL;
  if (!(args && yyjson_is_arr(args) && yyjson_arr_size(args) > 0)) {
    return NULL;
  }
  yyjson_val* arg0 = yyjson_arr_get(args, 0);
  return (arg0 && yyjson_is_str(arg0)) ? yyjson_get_str(arg0) : NULL;
}

static void hako_llvmc_select_entry_runes(
    yyjson_val* fn0,
    hako_llvmc_entry_rune_selection* out) {
  yyjson_val* attrs;
  yyjson_val* runes;
  size_t i;
  if (!out) {
    return;
  }
  out->symbol = NULL;
  out->callconv = NULL;
  out->process_result = HAKO_PROCESS_RESULT_COMPAT;
  if (!(fn0 && yyjson_is_obj(fn0))) {
    return;
  }
  attrs = yyjson_obj_get(fn0, "attrs");
  if (!(attrs && yyjson_is_obj(attrs))) {
    return;
  }
  runes = yyjson_obj_get(attrs, "runes");
  if (!(runes && yyjson_is_arr(runes))) {
    return;
  }

  for (i = 0; i < yyjson_arr_size(runes); i++) {
    yyjson_val* rune = yyjson_arr_get(runes, i);
    const char* name = hako_llvmc_selected_rune_name(rune);
    if (!name) {
      continue;
    }
    if (!out->symbol && strcmp(name, "Symbol") == 0) {
      out->symbol = hako_llvmc_selected_rune_arg0(rune);
    } else if (!out->callconv && strcmp(name, "CallConv") == 0) {
      out->callconv = hako_llvmc_selected_rune_arg0(rune);
    }
  }
}

/* Only process-bound private emission sets this document-level field. */
static hako_llvmc_process_result hako_llvmc_read_process_result(yyjson_val* root) {
  const char* projection = yyjson_get_str(yyjson_obj_get(root, "process_result_projection"));
  if (projection) {
    if (strcmp(projection, "integer") == 0) return HAKO_PROCESS_RESULT_INTEGER;
    if (strcmp(projection, "bool") == 0) return HAKO_PROCESS_RESULT_BOOL;
    if (strcmp(projection, "float") == 0) return HAKO_PROCESS_RESULT_FLOAT;
    if (strcmp(projection, "string") == 0) return HAKO_PROCESS_RESULT_STRING;
    if (strcmp(projection, "array") == 0) return HAKO_PROCESS_RESULT_ARRAY;
  }
  return HAKO_PROCESS_RESULT_COMPAT;
}

static const char* hako_llvmc_entry_symbol_default(void) {
  return "ny_main";
}

static const char* hako_llvmc_effective_entry_symbol(
    const hako_llvmc_entry_rune_selection* selection) {
  if (selection && selection->symbol && selection->symbol[0]) {
    return selection->symbol;
  }
  return hako_llvmc_entry_symbol_default();
}

static const char* hako_llvmc_entry_callconv_prefix(
    const hako_llvmc_entry_rune_selection* selection) {
  const char* callconv = selection ? selection->callconv : NULL;
  if (!callconv || !callconv[0]) {
    return "";
  }
  if (strcmp(callconv, "c") == 0 || strcmp(callconv, "ccc") == 0) {
    return "";
  }
  return "";
}

static int hako_llvmc_internal_process_entry_body(
    const hako_llvmc_entry_rune_selection* selection) {
  return selection && selection->process_result != HAKO_PROCESS_RESULT_COMPAT &&
      strcmp(hako_llvmc_effective_entry_symbol(selection), hako_llvmc_entry_symbol_default()) == 0;
}

static const char* hako_llvmc_entry_body_symbol(
    const hako_llvmc_entry_rune_selection* selection) {
  return hako_llvmc_internal_process_entry_body(selection)
      ? "__hako_process_entry_body"
      : hako_llvmc_effective_entry_symbol(selection);
}

static void hako_llvmc_emit_entry_header(
    FILE* f,
    const hako_llvmc_entry_rune_selection* selection) {
  const char* linkage = hako_llvmc_internal_process_entry_body(selection) ? "internal " : "";
  const char* callconv_prefix = hako_llvmc_entry_callconv_prefix(selection);
  fprintf(f, "define %s%si64 @\"%s\"() {\n",
      linkage, callconv_prefix, hako_llvmc_entry_body_symbol(selection));
}

/*
 * Selected Dynamic entry signatures are a physical projection of the MIR
 * function parameter list.  Keep the historical no-parameter header above
 * for the old seed lane; the selected lane must never silently reuse it.
 */
static int hako_llvmc_selected_dynamic_admission_present(yyjson_val* fn) {
  yyjson_val* metadata = fn ? yyjson_obj_get(fn, "metadata") : NULL;
  yyjson_val* admission = metadata
      ? yyjson_obj_get(metadata, "dynamic_v2_aot_call_admission_v2")
      : NULL;
  return admission && yyjson_is_obj(admission);
}

static int hako_llvmc_selected_dynamic_entry_signature_gate(yyjson_val* root) {
  hako_llvmc_selected_dynamic_identity_view view;
  return hako_llvmc_census_selected_dynamic_identity(root, &view) >= 0;
}

static int llvm_quoted_symbol_name_is_safe(const char* name);

static int hako_llvmc_emit_selected_dynamic_entry_header(
    FILE* f,
    const hako_llvmc_entry_rune_selection* selection,
    yyjson_val* fn) {
  yyjson_val* params = fn ? yyjson_obj_get(fn, "params") : NULL;
  yyjson_val* name = fn ? yyjson_obj_get(fn, "name") : NULL;
  const char* symbol = yyjson_get_str(name);
  const char* callconv_prefix = hako_llvmc_entry_callconv_prefix(selection);
  if (!f || !llvm_quoted_symbol_name_is_safe(symbol) ||
      yyjson_get_len(name) != strlen(symbol) ||
      !hako_llvmc_selected_dynamic_parameter_signature_valid(fn)) return 0;
  fprintf(f, "define %si64 @\"%s\"(", callconv_prefix, symbol);
  for (size_t i = 0; i < 4; i++) {
    yyjson_val* value = yyjson_arr_get(params, i);
    long long reg = (long long)yyjson_get_sint(value);
    fprintf(f, "%si64 %%r%lld", i ? ", " : "", reg);
  }
  fprintf(f, ") {\n");
  return 1;
}

static void hako_llvmc_emit_entry_alias_if_needed(
    FILE* f,
    const hako_llvmc_entry_rune_selection* selection) {
  const char* symbol = hako_llvmc_entry_body_symbol(selection);
  if (strcmp(symbol, hako_llvmc_entry_symbol_default()) == 0) {
    return;
  }
  fprintf(f, "\ndefine i64 @ny_main() {\n");
  fprintf(f, "entry:\n");
  fprintf(f, "  %%entry_alias = call i64 @\"%s\"()\n", symbol);
  if (!selection || selection->process_result == HAKO_PROCESS_RESULT_COMPAT) {
    fprintf(f, "  ret i64 %%entry_alias\n}\n");
    return;
  }

  unsigned reason;
  char detail[32];
  if (selection->process_result == HAKO_PROCESS_RESULT_INTEGER) {
    fprintf(f,
        "  %%entry_in_range = icmp ule i64 %%entry_alias, 255\n"
        "  br i1 %%entry_in_range, label %%normal, label %%fault\n"
        "normal:\n"
        "  ret i64 %%entry_alias\n");
    reason = NYRT_FAULT_REASON_EXIT_CODE_OUT_OF_RANGE_V1;
    snprintf(detail, sizeof(detail), "%%entry_alias");
  } else {
    fprintf(f, "  br label %%fault\n");
    reason = NYRT_FAULT_REASON_UNSUPPORTED_PROCESS_RESULT_V1;
    snprintf(detail, sizeof(detail), "%d", (int)selection->process_result);
  }
  /* Entry has completed its existing evaluation and cleanup. This frame
   * belongs only to the process projection and uses the existing Fault ABI. */
  fprintf(f,
      "fault:\n"
      "  %%process_frame = alloca [%zu x i8], align %zu\n"
      "  %%init = call i32 @\"nyash.fault.frame_init_v1\"(ptr %%process_frame)\n"
      "  %%initialized = icmp eq i32 %%init, " HAKO_IR_DECIMAL(NYRT_FAULT_NORMAL_VALUE_V1) "\n"
      "  br i1 %%initialized, label %%record, label %%exit_fault\n"
      "record:\n"
      "  %%recorded = call i32 @\"nyash.fault.record_static_v1\"(ptr %%process_frame, i32 %u, i64 0, i64 %s, i64 0)\n"
      "  %%is_fault = icmp eq i32 %%recorded, " HAKO_IR_DECIMAL(NYRT_FAULT_FAULT_VALUE_V1) "\n"
      "  br i1 %%is_fault, label %%report, label %%dispose\n"
      "report:\n"
      "  call i32 @\"nyash.fault.report_final_v1\"(ptr %%process_frame)\n"
      "  br label %%dispose\n"
      "dispose:\n"
      "  call i32 @\"nyash.fault.frame_dispose_v1\"(ptr %%process_frame)\n"
      "  br label %%exit_fault\n"
      "exit_fault:\n"
      "  ret i64 " HAKO_IR_DECIMAL(NYRT_PROCESS_FAULT_EXIT_V1) "\n}\n"
      "declare i32 @\"nyash.fault.frame_init_v1\"(ptr)\n"
      "declare i32 @\"nyash.fault.record_static_v1\"(ptr, i32, i64, i64, i64)\n"
      "declare i32 @\"nyash.fault.report_final_v1\"(ptr)\n"
      "declare i32 @\"nyash.fault.frame_dispose_v1\"(ptr)\n",
      sizeof(NyrtFaultFrameV1), _Alignof(NyrtFaultFrameV1), reason, detail);
}

static void hako_llvmc_log_selected_entry_runes(yyjson_val* fn0) {
  hako_llvmc_entry_rune_selection selection;
  if (!hako_llvmc_rune_trace_enabled()) {
    return;
  }
  hako_llvmc_select_entry_runes(fn0, &selection);
  if (selection.symbol || selection.callconv) {
    fprintf(stderr, "[rune/entry] selected attrs");
    if (selection.symbol) {
      fprintf(stderr, " Symbol(%s)", selection.symbol);
    }
    if (selection.callconv) {
      fprintf(stderr, " CallConv(%s)", selection.callconv);
    }
    fprintf(stderr, "\n");
  }
}

static int hako_llvmc_forward_link_to_aot_without_ffi(
    const char* obj_in,
    const char* exe_out,
    const char* extra_ldflags,
    char** err_out) {
  return hako_aot_link_obj_for_llvmc(
      obj_in,
      exe_out,
      NULL,
      extra_ldflags,
      HAKO_AOT_LINK_INVOCATION_COMPAT_V1,
      err_out);
}

static int hako_llvmc_forward_link_to_aot_v2_without_ffi(
    const char* obj_in,
    const char* exe_out,
    const char* runtime_archive_path,
    const char* extra_ldflags,
    char** err_out) {
  return hako_aot_link_obj_for_llvmc(
      obj_in,
      exe_out,
      runtime_archive_path,
      extra_ldflags,
      HAKO_AOT_LINK_INVOCATION_EXPLICIT_V2,
      err_out);
}

static int forward_link_obj_to_aot(const char* obj_in, const char* exe_out, const char* extra_ldflags, char** err_out) {
  return hako_llvmc_forward_link_to_aot_without_ffi(obj_in, exe_out, extra_ldflags, err_out);
}

static int forward_link_obj_to_aot_v2(
    const char* obj_in,
    const char* exe_out,
    const char* runtime_archive_path,
    const char* extra_ldflags,
    char** err_out) {
  return hako_llvmc_forward_link_to_aot_v2_without_ffi(
      obj_in, exe_out, runtime_archive_path, extra_ldflags, err_out);
}

static int compile_json_pure_first_selected(const char* json_in, const char* obj_out, char** err_out);
static int compile_json_with_options_profile(
    const char* json_in,
    const char* obj_out,
    const hako_llvmc_physical_contract_v1* contract,
    char** err_out);
struct HakoLlvmcInvocation;
static int compile_doc_compat_pure(struct HakoLlvmcInvocation* invocation,
    const char* json_in, const char* obj_out, char** err_out);

static const char* hako_llvmc_generic_compat_opt_level(void) {
  const char* level = hako_llvmc_opt_level();
  if (level && level[0] == '1') return "1";
  if (level && level[0] == '2') return "2";
  if (level && level[0] == '3') return "3";
  return "0";
}

static int compile_json_public_generic_options(
    const char* json_in,
    const char* obj_out,
    char** err_out) {
  const hako_llvmc_physical_contract_v1 contract = {
      HAKO_LLVMC_PHYSICAL_CONTRACT_REVISION,
      sizeof(hako_llvmc_physical_contract_v1),
      HAKO_LLVMC_PHYSICAL_PROFILE_GENERIC_COMPAT,
      0,
      "pure-first",
      "none",
      hako_llvmc_generic_compat_opt_level(),
      hako_llvmc_resolve_tool("NYASH_NY_LLVM_OPT_TOOL", "opt-18", "opt"),
      hako_llvmc_resolve_tool("NYASH_NY_LLVM_LLC_TOOL", "llc-18", "llc"),
      hako_llvmc_llc_flags(),
      NULL,
  };
  return compile_json_with_options_profile(json_in, obj_out, &contract, err_out);
}

static int hako_llvmc_require_pure_first_recipe(char** err_out) {
  const char* recipe = hako_llvmc_backend_compile_recipe();
  if (recipe && strcmp(recipe, "pure-first") == 0) {
    return 0;
  }
  hako_set_last_error("UNSUPPORTED");
  return set_err_owned(
      err_out,
      "[freeze:route][generic-capi-recipe-required] set HAKO_BACKEND_COMPILE_RECIPE=pure-first");
}

static int hako_llvmc_reject_ambient_harness_replay(char** err_out) {
  if (!hako_llvmc_ambient_harness_replay_requested()) {
    return 0;
  }
  hako_set_last_error("UNSUPPORTED");
  return set_err_owned(
      err_out,
      "[freeze:route][generic-capi-compat-admission-required] use hako_llvmc_compile_json_compat_harness");
}

// Exported symbols expected by hako_aot.c when loading libhako_llvmc_ffi.so
// Signature must match: int (*)(const char*, const char*, char**)
__attribute__((visibility("default")))
int hako_llvmc_compile_json(const char* json_in, const char* obj_out, char** err_out) {
  if (hako_llvmc_legacy_capi_pure_alias_enabled()) {
    hako_llvmc_warn_legacy_capi_pure_alias_once();
    return set_err_owned(
        err_out,
        "[freeze:contract][env/hako_capi_pure_retired] HAKO_CAPI_PURE is retired; use HAKO_BACKEND_COMPILE_RECIPE=pure-first");
  }
  if (hako_llvmc_require_pure_first_recipe(err_out) != 0) {
    return -1;
  }
  if (hako_llvmc_reject_ambient_harness_replay(err_out) != 0) {
    return -1;
  }
  return compile_json_public_generic_options(json_in, obj_out, err_out);
}

// Recipe-aware daily callers use this explicit pure-first transport entry so
// generic route selection stays outside the C shim.
__attribute__((visibility("default")))
int hako_llvmc_compile_json_pure_first(const char* json_in, const char* obj_out, char** err_out) {
  if (hako_llvmc_reject_ambient_harness_replay(err_out) != 0) {
    return -1;
  }
  return compile_json_pure_first_selected(json_in, obj_out, err_out);
}

// Canonical published-MIR ingress.  The module body is still read from the
// existing physical JSON transport for this bounded cohort, but selected
// published call targets are consumed exclusively from the typed rows.
// There is no retry through the generic JSON/name route for a selected row.
__attribute__((visibility("default")))
int hako_llvmc_validate_published_lifecycle_physical_v2(
    const char* json_in, char** err_out) {
  yyjson_doc* doc;
  int rc;
  if (!json_in || !json_in[0])
    return set_err_owned(err_out, "[freeze:contract][published-lifecycle-physical-parser/input]");
  doc = yyjson_read_file(json_in, 0, NULL, NULL);
  if (!doc)
    return set_err_owned(err_out, "[freeze:contract][published-lifecycle-physical-parser/json]");
  rc = hako_llvmc_validate_published_lifecycle_physical_v2_doc(yyjson_doc_get_root(doc), err_out);
  yyjson_doc_free(doc);
  return rc;
}

// Explicit compatibility ABI.  It does not read replay environment state;
// reaching this symbol is itself the named admission.
__attribute__((visibility("default")))
int hako_llvmc_compile_json_compat_harness(
    const char* json_in,
    const char* obj_out,
    char** err_out) {
  const char* llvmc = hako_llvmc_capture_harness_compiler(err_out);
  if (!llvmc) return -1;
  hako_llvmc_physical_contract_v1 contract = {0};
  struct HakoLlvmcPhysicalOptions options = {0};
  contract.revision = HAKO_LLVMC_PHYSICAL_CONTRACT_REVISION;
  contract.byte_size = sizeof(contract);
  contract.ingress_profile = HAKO_LLVMC_PHYSICAL_PROFILE_EXPLICIT_HARNESS;
  contract.llvmc_path = llvmc;
  if (hako_llvmc_physical_options_copy_named_harness(&options, &contract, err_out) != 0) {
    hako_set_last_error("FAILED");
    return -1;
  }
  int result = compile_json_compat_harness_execute(options.llvmc_path, json_in, obj_out, err_out);
  hako_llvmc_physical_options_destroy(&options);
  return result;
}
