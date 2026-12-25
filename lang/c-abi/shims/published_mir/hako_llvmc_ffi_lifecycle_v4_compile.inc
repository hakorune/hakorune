/* One parsed document, one target session, one atomic object publication. */
#if !defined(_WIN32)
#include <sys/stat.h>

#if defined(HAKO_LLVMC_LIFECYCLE_TEST_SEAM)
static int lv4_test_replace_once(char** text, size_t* len, const char* old_text, const char* new_text) {
  char* at;
  size_t old_len, new_len, prefix, suffix;
  char* next;
  if (!text || !*text || !len || !old_text || !new_text) return 0;
  at = strstr(*text, old_text);
  if (!at) return 0;
  old_len = strlen(old_text);
  new_len = strlen(new_text);
  prefix = (size_t)(at - *text);
  suffix = *len - prefix - old_len;
  next = malloc(*len - old_len + new_len + 1);
  if (!next) return 0;
  memcpy(next, *text, prefix);
  memcpy(next + prefix, new_text, new_len);
  memcpy(next + prefix + new_len, at + old_len, suffix);
  next[*len - old_len + new_len] = '\0';
  free(*text);
  *text = next;
  *len = *len - old_len + new_len;
  return 1;
}

static int lv4_test_replace_body_with_verify_invalid(char** text, size_t* len) {
  static const char body[] =
      "define i64 @hako_test_verify_invalid() {\n"
      "entry:\n"
      "  %x = phi i64 [ 1, %other ]\n"
      "  ret i64 %x\n"
      "other:\n"
      "  ret i64 2\n"
      "}\n";
  char* first_newline;
  char* second_newline;
  char* next;
  size_t prefix;
  if (!text || !*text || !len) return 0;
  first_newline = strchr(*text, '\n');
  second_newline = first_newline ? strchr(first_newline + 1, '\n') : NULL;
  if (!second_newline) return 0;
  prefix = (size_t)(second_newline - *text) + 1;
  next = malloc(prefix + sizeof(body));
  if (!next) return 0;
  memcpy(next, *text, prefix);
  memcpy(next + prefix, body, sizeof(body));
  free(*text);
  *text = next;
  *len = prefix + sizeof(body) - 1;
  return 1;
}

static int lv4_test_rewrite_llvm(const char* path) {
  const char* mode = getenv("HAKO_LIFECYCLE_TEST_SEAM");
  FILE* file;
  long size;
  size_t len;
  char* text;
  int changed = 1;
  if (!mode || !strcmp(mode, "missing-library") || !strcmp(mode, "missing-symbol") ||
      !strcmp(mode, "emit-failure") ||
      !strcmp(mode, "empty-output")) return 1;
  file = fopen(path, "rb");
  if (!file || fseek(file, 0, SEEK_END) != 0) {
    if (file) fclose(file);
    return 0;
  }
  size = ftell(file);
  if (size < 0 || fseek(file, 0, SEEK_SET) != 0) {
    fclose(file);
    return 0;
  }
  len = (size_t)size;
  text = malloc(len + 1);
  if (!text || fread(text, 1, len, file) != len) {
    free(text);
    fclose(file);
    return 0;
  }
  text[len] = '\0';
  fclose(file);
  if (!strcmp(mode, "invalid-kind")) {
    changed = lv4_test_replace_once(&text, &len, ", i32 2, i64", ", i32 99, i64");
  } else if (!strcmp(mode, "invalid-bool")) {
    changed = lv4_test_replace_once(&text, &len, "add i64 0, 1", "add i64 0, 2");
  } else if (!strcmp(mode, "malformed-ir")) {
    changed = lv4_test_replace_once(&text, &len, "define ", "broken ");
  } else if (!strcmp(mode, "verify-invalid")) {
    changed = lv4_test_replace_body_with_verify_invalid(&text, &len);
  } else if (!strcmp(mode, "target-drift")) {
    changed = lv4_test_replace_once(
        &text, &len, "x86_64-unknown-linux-gnu", "i386-unknown-linux-gnu");
  }
  if (changed) {
    file = fopen(path, "wb");
    if (!file) {
      changed = 0;
    } else {
      int write_ok = fwrite(text, 1, len, file) == len;
      int close_ok = fclose(file) == 0;
      file = NULL;
      if (!write_ok || !close_ok) changed = 0;
    }
  }
  free(text);
  return changed;
}
#else
static int lv4_test_rewrite_llvm(const char* path) {
  (void)path;
  return 1;
}
#endif

static int lv4_preamble_matches(const char* path, const hako_lts_session* session) {
  FILE* f = fopen(path, "rb");
  char expected[2048], actual[2048];
  int n = snprintf(expected, sizeof(expected), "target triple = \"%s\"\ntarget datalayout = \"%s\"\n",
      session->triple, session->data_layout);
  int ok = 0;
  if (!f) return 0;
  if (n > 0 && (size_t)n < sizeof(expected) && fread(actual, 1, (size_t)n, f) == (size_t)n)
    ok = memcmp(actual, expected, (size_t)n) == 0;
  if (fclose(f) != 0) ok = 0;
  return ok;
}

static void lv4_measure_v2_census(yyjson_val* root,
    hako_llvmc_lifecycle_measurement* measurement) {
  yyjson_val* functions = yyjson_obj_get(root, "functions");
  if (!measurement || !measurement->enabled || !yyjson_is_arr(functions)) return;
  measurement->v2_functions = yyjson_arr_size(functions);
  for (size_t fi = 0; fi < measurement->v2_functions; fi++) {
    yyjson_val* function = yyjson_arr_get(functions, fi);
    yyjson_val* blocks = hako_physical_blocks(function);
    measurement->v2_blocks += yyjson_arr_size(blocks);
    yyjson_arr_iter block_iter = yyjson_arr_iter_with(blocks);
    for (size_t bi = 0; yyjson_arr_iter_has_next(&block_iter); bi++) {
      yyjson_val* rows = yyjson_obj_get(yyjson_arr_iter_next(&block_iter), "instructions");
      measurement->v2_rows += yyjson_arr_size(rows) + 1;
    }
  }
}

static void lv4_emit_measurement(const hako_llvmc_lifecycle_measurement* measurement,
    const hako_lts_session* session, int result) {
  char extra[1024];
  if (!measurement || !measurement->enabled) return;
  snprintf(extra, sizeof(extra),
      "input_revision=hako.published-lifecycle-physical-program.v2;profile=%u;native=%d;target=%s;toolchain=llvm-c-api;"
      "requested_opt_level=%u;effective_opt_level=%u;llvm_verify_count=%u;"
      "index_lifetime=invocation;parse_ns=%llu;v2_ns=%llu;v4_ns=%llu;emit_ns=%llu;library_emit_ns=%llu;"
      "v2_functions=%llu;v2_blocks=%llu;v2_rows=%llu;"
      "v4_index_functions=%llu;v4_index_blocks=%llu;v4_index_values=%llu;"
      "v4_index_resolves=%llu;v4_flow_blocks=%llu;v4_flow_rows=%llu;"
      "v4_emit_functions=%llu;v4_emit_blocks=%llu;v4_emit_rows=%llu;"
      "v4_type_lookups=%llu;v4_layout_lookups=%llu",
      measurement->profile, measurement->native,
      measurement->target_triple[0] ? measurement->target_triple : "unknown",
      session->requested_opt_level, session->effective_opt_level, session->verify_count,
      (unsigned long long)measurement->parse_ns,
      (unsigned long long)measurement->v2_ns,
      (unsigned long long)measurement->v4_ns,
      (unsigned long long)measurement->emit_ns,
      (unsigned long long)measurement->library_emit_ns,
      (unsigned long long)measurement->v2_functions,
      (unsigned long long)measurement->v2_blocks,
      (unsigned long long)measurement->v2_rows,
      (unsigned long long)measurement->v4_index_functions,
      (unsigned long long)measurement->v4_index_blocks,
      (unsigned long long)measurement->v4_index_values,
      (unsigned long long)measurement->v4_index_resolves,
      (unsigned long long)measurement->v4_flow_blocks,
      (unsigned long long)measurement->v4_flow_rows,
      (unsigned long long)measurement->v4_emit_functions,
      (unsigned long long)measurement->v4_emit_blocks,
      (unsigned long long)measurement->v4_emit_rows,
      (unsigned long long)measurement->v4_type_lookups,
      (unsigned long long)measurement->v4_layout_lookups);
  hako_llvmc_emit_route_trace("lifecycle-v4-measure",
      result == 0 ? "ok" : "fail", "invocation-local", extra);
}

#endif

/* The selected target record is not inferred from pointer width. Compare the
 * actual struct ABI and every field offset using this invocation's TargetData. */
static int lv4_direct_target_matches(const hako_lv4_input* in, const hako_lts_session* session) {
  if (!in->direct) return 1;
  hako_lts_int_type_fn int64_type = (hako_lts_int_type_fn)dlsym(session->lib, "LLVMInt64TypeInContext");
  hako_lts_pointer_type_fn pointer_type = (hako_lts_pointer_type_fn)dlsym(session->lib, "LLVMPointerTypeInContext");
  hako_lts_array_type_fn array_type = (hako_lts_array_type_fn)dlsym(session->lib, "LLVMArrayType2");
  hako_lts_struct_type_fn struct_type = (hako_lts_struct_type_fn)dlsym(session->lib, "LLVMStructTypeInContext");
  hako_lts_abi_size_fn size = (hako_lts_abi_size_fn)dlsym(session->lib, "LLVMABISizeOfType");
  hako_lts_abi_align_fn align = (hako_lts_abi_align_fn)dlsym(session->lib, "LLVMABIAlignmentOfType");
  hako_lts_element_offset_fn offset = (hako_lts_element_offset_fn)dlsym(session->lib, "LLVMOffsetOfElement");
  if (!session->context || !int64_type || !pointer_type || !array_type || !struct_type || !size || !align || !offset) return 0;
  void* context = session->context;
  void* integer = int64_type(context), *pointer = pointer_type(context, 0);
  int matched = size(session->data, pointer) == 8 && align(session->data, pointer) == 8 &&
      size(session->data, integer) == 8 && align(session->data, integer) == 8;
  for (size_t li = 0; matched && li < in->layout_count; li++) {
    yyjson_val* layout = lv4_direct_layout(in, in->layouts[li].id);
    if (!layout) continue;
    yyjson_val* plan = yyjson_obj_get(layout, "placement");
    void* fields[] = {pointer, integer, array_type(integer, lv4_u(layout, "field_count"))};
    void* structure = fields[2] ? struct_type(context, fields, 3, 0) : NULL;
    matched = structure && size(session->data, structure) == yyjson_get_uint(yyjson_obj_get(plan, "size")) &&
        align(session->data, structure) == lv4_u(plan, "align") &&
        offset(session->data, structure, 0) == yyjson_get_uint(yyjson_obj_get(plan, "parent_offset")) &&
        offset(session->data, structure, 1) == yyjson_get_uint(yyjson_obj_get(plan, "cursor_offset"));
    if (!matched && getenv("HAKO_PHYSICAL_DEBUG"))
      fprintf(stderr, "[direct-layout] object=%u fields=%u actual=%llu/%u expected=%llu/%u parent=%llu cursor=%llu\n",
          in->layouts[li].id, lv4_u(layout, "field_count"), structure ? size(session->data, structure) : 0,
          structure ? align(session->data, structure) : 0, (unsigned long long)yyjson_get_uint(yyjson_obj_get(plan, "size")),
          lv4_u(plan, "align"), structure ? offset(session->data, structure, 0) : 0,
          structure ? offset(session->data, structure, 1) : 0);
    for (uint32_t fi = 0; matched && fi < lv4_u(layout, "field_count"); fi++)
      matched = offset(session->data, structure, 2) + fi * size(session->data, integer) ==
          yyjson_get_uint(yyjson_arr_get(yyjson_obj_get(plan, "field_offsets"), fi));
  }
  if (!matched && getenv("HAKO_PHYSICAL_DEBUG"))
    fprintf(stderr, "[direct-layout] pointer=%llu/%u integer=%llu/%u target=%s\n",
        size(session->data, pointer), align(session->data, pointer), size(session->data, integer), align(session->data, integer), session->data_layout);
  return matched;
}

__attribute__((visibility("default")))
int hako_llvmc_compile_published_lifecycle_physical_v4_with_options(
    const char* json_in, const hako_llvmc_lifecycle_target_session_v2* abi,
    const hako_llvmc_lifecycle_options_v1* options, const char* obj_out, char** error) {
  if (!options) return set_err_owned(error, "[freeze:contract][compile-options/null]");
  if (options->revision != HAKO_LLVMC_LIFECYCLE_OPTIONS_REVISION ||
      options->byte_size != sizeof(*options))
    return set_err_owned(error, "[freeze:contract][compile-options/revision-size]");
  if (options->opt_level > 3u)
    return set_err_owned(error, "[freeze:contract][compile-options/opt-level]");
#if defined(_WIN32)
  return set_err_owned(error, "[freeze:contract][published-lifecycle-v4/platform]");
#else
  yyjson_doc* doc = NULL;
  hako_lv4_input input = {0};
  hako_llvmc_lifecycle_measurement measurement = {0};
  hako_lts_session session = {0};
  char *ll = NULL, *object = NULL;
  FILE* file = NULL;
  int fd = -1, rc = -1, ll_owned = 0, object_owned = 0;
  struct stat st;
  const char* failure = "input";
  uint64_t started;
  measurement.enabled = hako_llvmc_route_trace_enabled();
  session.requested_opt_level = options->opt_level;
  if (!json_in || !json_in[0] || !obj_out || !obj_out[0]) goto done;
  started = hako_llvmc_measure_now_ns();
  doc = yyjson_read_file(json_in, 0, NULL, NULL);
  measurement.parse_ns = hako_llvmc_measure_now_ns() - started;
  if (!doc) { failure = "json"; goto done; }
  lv4_measure_v2_census(yyjson_doc_get_root(doc), &measurement);
  started = hako_llvmc_measure_now_ns();
  int v2_result = hako_llvmc_validate_published_lifecycle_physical_v2_doc(
      yyjson_doc_get_root(doc), error);
  measurement.v2_ns = hako_llvmc_measure_now_ns() - started;
  if (v2_result != 0) {
    failure = NULL; goto done;
  }
  input.measurement = measurement.enabled ? &measurement : NULL;
  started = hako_llvmc_measure_now_ns();
  int v4_result = lv4_admit(yyjson_doc_get_root(doc), &input, error);
  measurement.v4_ns = hako_llvmc_measure_now_ns() - started;
  if (v4_result != 0 || hako_lts_open(abi, options->opt_level, &session, error) != 0) {
    failure = NULL; goto done;
  }
  for (size_t li = 0; li < input.layout_count; li++)
    if (lv4_layout_dynamic(input.layouts[li].row) && session.field.revision != 1u) {
      failure = "dynamic-field-target-abi"; goto done;
    }
  measurement.native = input.native;
  measurement.profile = input.direct ? 3 : input.profile;
  if (session.triple)
    snprintf(measurement.target_triple, sizeof(measurement.target_triple), "%s", session.triple);
  failure = "target";
  if (strcmp(session.triple, "x86_64-unknown-linux-gnu") != 0) goto done;
  failure = "direct-target-layout";
  if (!lv4_direct_target_matches(&input, &session)) goto done;
  failure = "temporary-file";
  size_t len = strlen(obj_out) + 32;
  ll = malloc(len); object = malloc(len);
  if (!ll || !object) goto done;
  snprintf(ll, len, "%s.ll.XXXXXX", obj_out);
  snprintf(object, len, "%s.obj.XXXXXX", obj_out);
  fd = mkstemp(ll);
  if (fd < 0) goto done;
  ll_owned = 1;
  file = fdopen(fd, "wb");
  if (!file) { close(fd); fd = -1; goto done; }
  fd = -1;
  started = hako_llvmc_measure_now_ns();
  int emitted = lv4_emit(file, &input, abi, &session);
  if (fflush(file) != 0) emitted = 0;
  if (fclose(file) != 0) emitted = 0;
  measurement.emit_ns = hako_llvmc_measure_now_ns() - started;
  file = NULL;
  failure = "module-write";
  if (!emitted || !lv4_test_rewrite_llvm(ll) || !lv4_preamble_matches(ll, &session)) goto done;
  fd = mkstemp(object);
  if (fd < 0) goto done;
  object_owned = 1;
  close(fd); fd = -1;
  failure = "library-emit";
  started = hako_llvmc_measure_now_ns();
  int library_emit_ok = hako_lts_emit_object_from_ir(&session, ll, object, error);
  measurement.library_emit_ns = hako_llvmc_measure_now_ns() - started;
  if (library_emit_ok != 0) { failure = NULL; goto done; }
  if (stat(object, &st) != 0 || st.st_size <= 0) goto done;
  failure = "publish";
  if (rename(object, obj_out) != 0) goto done;
  object_owned = 0;
  rc = 0;
done:
  if (file) fclose(file);
  if (fd >= 0) close(fd);
  if (ll) { if (ll_owned) unlink(ll); free(ll); }
  if (object) { if (object_owned) unlink(object); free(object); }
  lv4_index_close(&input);
  if (doc) yyjson_doc_free(doc);
  lv4_emit_measurement(&measurement, &session, rc);
  hako_lts_close(&session);
  if (rc != 0 && failure) {
    char message[128];
    snprintf(message, sizeof(message), "[freeze:contract][published-lifecycle-v4/%s]", failure);
    return set_err_owned(error, message);
  }
  return rc;
#endif
}

__attribute__((visibility("default")))
int hako_llvmc_compile_published_lifecycle_physical_v4(
    const char* json_in, const hako_llvmc_lifecycle_target_session_v2* abi,
    const char* obj_out, char** error) {
  const hako_llvmc_lifecycle_options_v1 options = {
      HAKO_LLVMC_LIFECYCLE_OPTIONS_REVISION, sizeof(options), 0u,
  };
  return hako_llvmc_compile_published_lifecycle_physical_v4_with_options(
      json_in, abi, &options, obj_out, error);
}
