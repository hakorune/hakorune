#include "hako_llvmc_ffi_exact_seed_backend_route_registry.inc"
#include "hako_llvmc_ffi_exact_seed_backend_route_dispatch.inc"
#include "hako_llvmc_ffi_generic_method_route_registry.inc"

/* inc-codegen-view-owner: generic_pure_view begin */
typedef struct hako_llvmc_generic_pure_function_view {
  yyjson_val* fn;
  size_t index;
  yyjson_val* metadata;
  yyjson_val* blocks;
  size_t block_count;
  hako_llvmc_entry_rune_selection selection;
  int is_entry;
} hako_llvmc_generic_pure_function_view;

typedef struct hako_llvmc_generic_pure_program_view {
  yyjson_val* functions;
  size_t function_count;
  yyjson_val* fn;
  size_t entry_index;
  yyjson_val* metadata;
  yyjson_val* blocks;
  size_t block_count;
  hako_llvmc_entry_rune_selection selection;
  hako_llvmc_generic_pure_function_view entry;
  hako_llvmc_generic_pure_function_view launch;
  int selected_dynamic;
} hako_llvmc_generic_pure_program_view;

static int hako_llvmc_read_generic_pure_function_view(
    yyjson_val* fn,
    size_t index,
    int is_entry,
    hako_llvmc_generic_pure_function_view* out) {
  yyjson_val* blocks;
  if (!out) return 0;
  memset(out, 0, sizeof(*out));
  if (!(fn && yyjson_is_obj(fn))) return 0;
  blocks = yyjson_obj_get(fn, "blocks");
  if (!(blocks && yyjson_is_arr(blocks))) return 0;
  out->fn = fn;
  out->index = index;
  out->metadata = yyjson_obj_get(fn, "metadata");
  out->blocks = blocks;
  out->block_count = yyjson_arr_size(blocks);
  if (out->block_count < 1) return 0;
  out->is_entry = is_entry ? 1 : 0;
  if (out->is_entry) {
    hako_llvmc_select_entry_runes(out->fn, &out->selection);
  }
  return 1;
}

static int hako_llvmc_read_generic_pure_program_view(
    yyjson_val* root,
    hako_llvmc_generic_pure_program_view* out) {
  yyjson_val* fns;
  hako_llvmc_selected_dynamic_identity_view selected_view;
  int selected_census;
  if (!out) return 0;
  memset(out, 0, sizeof(*out));
  fns = yyjson_obj_get(root, "functions");
  if (!(fns && yyjson_is_arr(fns))) return 0;
  out->functions = fns;
  out->function_count = yyjson_arr_size(fns);
  if (out->function_count < 1) return 0;
  selected_census = hako_llvmc_census_selected_dynamic_identity(root, &selected_view);
  if (selected_census < 0) return 0;
  out->selected_dynamic = selected_census == 1;
  if (out->selected_dynamic &&
      !hako_llvmc_read_generic_pure_function_view(
          selected_view.launch_fn,
          selected_view.launch_index,
          0,
          &out->launch)) {
    return 0;
  }
  out->fn = out->selected_dynamic
      ? selected_view.helper_fn
      : hako_llvmc_find_entry_function(fns);
  if (!(out->fn && yyjson_is_obj(out->fn))) return 0;
  out->entry_index = out->function_count;
  for (size_t i = 0; i < out->function_count; i++) {
    if (yyjson_arr_get(fns, i) == out->fn) {
      out->entry_index = i;
      break;
    }
  }
  if (out->entry_index >= out->function_count) return 0;
  if (!hako_llvmc_read_generic_pure_function_view(
          out->fn,
          out->entry_index,
          1,
          &out->entry)) {
    return 0;
  }
  if (!out->selected_dynamic) {
    out->entry.selection.process_result = hako_llvmc_read_process_result(root);
  }
  out->metadata = out->entry.metadata;
  out->blocks = out->entry.blocks;
  out->block_count = out->entry.block_count;
  out->selection = out->entry.selection;
  return 1;
}
/* inc-codegen-view-owner: generic_pure_view end */

static int hako_llvmc_read_exact_seed_backend_route_tag(
    yyjson_val* root,
    char* tag_out,
    size_t tag_out_len,
    long long* selected_value_out,
    char** err_out) {
  yyjson_val* fns;
  yyjson_val* fn;
  yyjson_val* metadata;
  yyjson_val* route;
  yyjson_val* tag_val;
  yyjson_val* source_route_val;
  yyjson_val* proof_val;
  yyjson_val* selected_value_val;
  const char* tag;
  const char* source_route;
  const char* proof;
  long long selected_value = 0;

  if (!tag_out || tag_out_len == 0) {
    return set_err_owned(err_out, "invalid exact seed backend route tag buffer");
  }
  tag_out[0] = '\0';
  fns = yyjson_obj_get(root, "functions");
  fn = hako_llvmc_find_entry_function(fns);
  if (!fn) {
    return 0;
  }

  metadata = yyjson_obj_get(fn, "metadata");
  route = metadata ? yyjson_obj_get(metadata, "exact_seed_backend_route") : NULL;
  if (!route || yyjson_is_null(route)) {
    return 0;
  }
  if (!yyjson_is_obj(route)) {
    return set_err_owned(err_out, "malformed exact_seed_backend_route metadata");
  }

  tag_val = yyjson_obj_get(route, "tag");
  source_route_val = yyjson_obj_get(route, "source_route");
  proof_val = yyjson_obj_get(route, "proof");
  selected_value_val = yyjson_obj_get(route, "selected_value");
  tag = tag_val && yyjson_is_str(tag_val) ? yyjson_get_str(tag_val) : NULL;
  source_route =
      source_route_val && yyjson_is_str(source_route_val) ? yyjson_get_str(source_route_val) : NULL;
  proof = proof_val && yyjson_is_str(proof_val) ? yyjson_get_str(proof_val) : NULL;
  if (selected_value_val && !yyjson_is_null(selected_value_val)) {
    if (!yyjson_is_num(selected_value_val)) {
      return set_err_owned(err_out, "malformed exact_seed_backend_route selected_value");
    }
    selected_value = (long long)yyjson_get_sint(selected_value_val);
  }

  if (!tag || !source_route || !proof) {
    return set_err_owned(err_out, "malformed exact_seed_backend_route fields");
  }
  if (!hako_llvmc_exact_seed_backend_route_supported(tag, source_route, proof, selected_value)) {
    return set_err_owned(err_out, "unsupported exact_seed_backend_route metadata");
  }
  if (strlen(tag) + 1 > tag_out_len) {
    return set_err_owned(err_out, "exact_seed_backend_route tag too long");
  }
  strcpy(tag_out, tag);
  if (selected_value_out) *selected_value_out = selected_value;
  return 1;
}

#include "hako_llvmc_ffi_pure_unsupported_shape_diagnostic.inc"

#include "hako_llvmc_ffi_invocation.inc"

/* Borrowed core: json_in survives only for explicit legacy downstream routes. */
/* FL-1 (decision 2026-12-15): the compat pure lowering reads an f64
 * constant through its integer reader and gets 0. Refuse the document at
 * this entry instead; only a static-v2 frame keeps f64 values as exact bits. */
static int hako_json_v1_refuse_f64_constants(yyjson_val* fns, char** err_out) {
    size_t fi, fmax, bi, bmax, ii, imax;
    yyjson_val *fn, *block, *ins;
    yyjson_arr_foreach(fns, fi, fmax, fn) {
        yyjson_val* blocks = yyjson_obj_get(fn, "blocks");
        if (!yyjson_is_arr(blocks)) continue;
        yyjson_arr_foreach(blocks, bi, bmax, block) {
            yyjson_val* insts = yyjson_obj_get(block, "instructions");
            if (!yyjson_is_arr(insts)) continue;
            yyjson_arr_foreach(insts, ii, imax, ins) {
                yyjson_val* value = yyjson_obj_get(ins, "value");
                yyjson_val* type = value ? yyjson_obj_get(value, "type") : NULL;
                const char* op = yyjson_get_str(yyjson_obj_get(ins, "op"));
                if (!op || strcmp(op, "const") != 0 || !yyjson_is_str(type)
                    || strcmp(yyjson_get_str(type), "f64") != 0) {
                    continue;
                }
                const char* name = yyjson_get_str(yyjson_obj_get(fn, "name"));
                char buf[256];
                snprintf(buf, sizeof(buf),
                    "[freeze:contract][float-execution/unsupported] function=%s block=%lld instruction_index=%zu operator=const operands=[f64]",
                    name ? name : "?", (long long)yyjson_get_sint(yyjson_obj_get(block, "id")), ii);
                return set_err_owned(err_out, buf);
            }
        }
    }
    return 0;
}

static int compile_doc_compat_pure(struct HakoLlvmcInvocation* invocation,
                                 const char* json_in, const char* obj_out, char** err_out) {
  yyjson_doc* document = invocation->document;
  hako_llvmc_invocation_capture_fast(invocation);
  const struct NamedAllocationOutcomes* named_outcomes = &invocation->outcomes;
  const struct HakoLlvmcAllocationConfig* allocation_config = &invocation->config;
  // Phase 21.2: validate v1 JSON, try generic pure lowering (CFG/phi),
  // then fall back to a few pattern lowers, and finally to AOT helper.
  yyjson_val* document_root = yyjson_doc_get_root(document);
  struct HakoPtfbModuleCensus ptfb_census;
  struct HakoPtfbTargetMachineSession ptfb_session;
  int ptfb_contract_bound = 0;
  memset(&ptfb_census, 0, sizeof(ptfb_census));
  hako_llvmc_ptfb_session_zero(&ptfb_session);
  if (hako_llvmc_physical_options_is_explicit(&invocation->options) &&
      strcmp(hako_llvmc_compile_recipe_for(&invocation->options), "pure-first") != 0) {
    return set_err_owned(err_out, "[freeze:contract][compile-options/recipe-unconsumed]");
  }
  struct HakoLlvmcPureUnsupportedShapeDiagnostic pure_unsupported_diag;
  hako_llvmc_pure_unsupported_shape_init(&pure_unsupported_diag);
#define note_pure_unsupported_shape_detail(...) \
  hako_llvmc_pure_unsupported_shape_note_detail(&pure_unsupported_diag, __VA_ARGS__)
#define note_pure_unsupported_shape(...) \
  hako_llvmc_pure_unsupported_shape_note(&pure_unsupported_diag, __VA_ARGS__)
#define note_pure_unsupported_shape_route_detail(...) \
  hako_llvmc_pure_unsupported_shape_note_route_detail(&pure_unsupported_diag, __VA_ARGS__)
#define emit_pure_unsupported_shape_inventory() \
  hako_llvmc_pure_unsupported_shape_emit(&pure_unsupported_diag)

  if (hako_json_v1_validate_root(document_root, err_out) != 0) return -1;
  if (!invocation->static_v2.frame &&
      hako_json_v1_refuse_f64_constants(yyjson_obj_get(document_root, "functions"), err_out) != 0) {
    return -1;
  }
  if (hako_llvmc_collect_pinned_text_module_census_root(document_root, &ptfb_census, err_out) != 0) {
    return -1;
  }
  ptfb_contract_bound = ptfb_census.contract_count > 0;

  do {
    yyjson_val* root = document_root;
    yyjson_val* fns = yyjson_obj_get(root, "functions");
    yyjson_val* fn0 = hako_llvmc_find_entry_function(fns);
    hako_llvmc_log_selected_entry_runes(fn0);
  } while (0);

  {
    char exact_seed_tag[64];
    long long exact_seed_selected_value = 0;
    int exact_seed_route =
        hako_llvmc_read_exact_seed_backend_route_tag(
            document_root,
            exact_seed_tag,
            sizeof(exact_seed_tag),
            &exact_seed_selected_value,
            err_out);
    if (exact_seed_route < 0) {
      return -1;
    }
    if (exact_seed_route > 0) {
      if (hako_llvmc_published_call_rows_active(
              &invocation->published_call_rows)) {
        return set_err_owned(err_out,
            "[freeze:contract][published-mir-static-method] exact-seed route forbidden for typed rows");
      }
      if (ptfb_contract_bound) {
        return set_err_owned(
            err_out,
            "contract-bound module cannot use exact-seed or legacy dispatch");
      }
      if (hako_llvmc_route_trace_enabled()) {
        hako_llvmc_emit_route_trace(
            "exact_seed_backend_route",
            "hit",
            "mir_route_metadata",
            exact_seed_tag);
      }
      return hako_llvmc_dispatch_exact_seed_backend_route(
          json_in,
          obj_out,
          exact_seed_tag,
          exact_seed_selected_value,
          &invocation->options,
          err_out);
    }
  }

  hako_llvmc_invocation_capture_legacy_capi(
      invocation,
      !ptfb_contract_bound &&
          !hako_llvmc_published_call_rows_active(
              &invocation->published_call_rows));

  /* Selected Dynamic must not fall through to a no-parameter or harness lane. */
  do {
    yyjson_val* signature_root = document_root;
    if (!hako_llvmc_selected_dynamic_entry_signature_gate(signature_root)) {
      return set_err_owned(
          err_out,
          "selected Dynamic entry requires exactly four unique nonnegative formal ValueIds");
    }
    if (!hako_llvmc_c1_validate_projection(signature_root)) {
      return set_err_owned(
          err_out,
          "selected Dynamic CheckedCallOut projection is missing or inconsistent");
    }
  } while (0);

    // --- Generic CFG/PHI lowering (minimal i64 subset) ---
    // Supported ops: const/compare/branch/jump/ret/phi, mir_call (Array/Map minimal, Global print)
    do {
      yyjson_val* root = document_root;
      hako_llvmc_generic_pure_program_view* program = &invocation->program;
      if (!hako_llvmc_invocation_observe_program(invocation)) {
        if (hako_llvmc_route_trace_enabled()) {
          hako_llvmc_emit_route_trace(
              "generic_pure_program_view",
              "skip",
              "program_view_unavailable",
              "functions/entry/blocks");
        }
        break;
      }
      hako_llvmc_generic_pure_function_view* active_function = &program->entry;
      yyjson_val* fn0 = active_function->fn;
      yyjson_val* fn_metadata = active_function->metadata;
      yyjson_val* blocks = active_function->blocks;
      size_t generic_pure_block_count = active_function->block_count;
      hako_llvmc_entry_rune_selection selection = active_function->selection;
      struct HakoLlvmcC1PredecessorProjectionV1 c1_predecessor_projection;
      if (program->selected_dynamic) {
        /* Only the dedicated launch emitter may apply a process projection. */
        selection.symbol = NULL;
        selection.process_result = HAKO_PROCESS_RESULT_COMPAT;
      }
      if (!hako_llvmc_c1_prepare_predecessor_projection_v1(
              fn0, fn_metadata, program->selected_dynamic,
              &c1_predecessor_projection)) {
        return set_err_owned(
            err_out,
            "selected Dynamic C1 physical predecessor projection is inconsistent");
      }
      enum { T_NONE=0, T_I64=1, T_I1=2 };
      #include "hako_llvmc_ffi_origin_kind_vocabulary.inc"
      #include "hako_llvmc_ffi_generic_pure_lowering_state.inc"

      // small helpers
      #define ARR_LEN(a) ((int)(sizeof(a)/sizeof((a)[0])))
      auto long long read_int(yyjson_val* obj, const char* key);
      auto const char* read_str(yyjson_val* obj, const char* key);
      /* inc-codegen-view-owner: generic_pure_view begin */
      struct GenericPureBlockView {
        yyjson_val* block;
        yyjson_val* instructions;
        size_t instruction_count;
        long long id;
      };
      auto int read_generic_pure_block_view(size_t bi, struct GenericPureBlockView* out) {
        yyjson_val* b = bi < generic_pure_block_count ? yyjson_arr_get(blocks, bi) : NULL;
        yyjson_val* insts = b ? yyjson_obj_get(b, "instructions") : NULL;
        if (!out) return 0;
        memset(out, 0, sizeof(*out));
        if (!insts || !yyjson_is_arr(insts)) return 0;
        out->block = b;
        out->instructions = insts;
        out->instruction_count = yyjson_arr_size(insts);
        out->id = read_int(b, "id");
        return 1;
      }
      auto int read_generic_pure_function_block_view(
          const hako_llvmc_generic_pure_function_view* fn_view,
          size_t bi,
          struct GenericPureBlockView* out) {
        yyjson_val* saved_blocks = blocks;
        size_t saved_generic_pure_block_count = generic_pure_block_count;
        int ok = 0;
        if (!fn_view) return 0;
        blocks = fn_view->blocks;
        generic_pure_block_count = fn_view->block_count;
        ok = read_generic_pure_block_view(bi, out);
        blocks = saved_blocks;
        generic_pure_block_count = saved_generic_pure_block_count;
        return ok;
      }
      /* inc-codegen-view-owner: generic_pure_view end */
      auto void note_generic_capacity_overflow(const char* reason) {
        if (generic_capacity_overflow) return;
        generic_capacity_overflow = 1;
        snprintf(
            generic_capacity_overflow_reason,
            sizeof(generic_capacity_overflow_reason),
            "%s",
            (reason && reason[0]) ? reason : "generic_pure_inventory_full");
      }
      auto int generic_capacity_ok(void) {
        const char* name = fn0 ? read_str(fn0, "name") : NULL;
        if (!generic_capacity_overflow) return 1;
        note_pure_unsupported_shape_detail(
            -1,
            0,
            "capacity",
            generic_capacity_overflow_reason,
            NULL,
            NULL,
            name,
            generic_capacity_overflow_reason);
        return 0;
      }
      #include "hako_llvmc_ffi_boxed_sum_abi_plan.inc"
      #include "hako_llvmc_ffi_compiler_state.inc"
      #include "hako_llvmc_ffi_typed_object_plan.inc"
      #include "hako_llvmc_ffi_value_representation_metadata.inc"
      auto struct BlockPhi* ensure_phi_block(long long bid){ for (int i=0;i<phi_n;i++){ if (phis[i].bid==bid) return &phis[i]; } if (phi_n<ARR_LEN(phis)){ phis[phi_n].bid=bid; phis[phi_n].rec_n=0; return &phis[phi_n++]; } note_generic_capacity_overflow("generic_phi_block_inventory_full"); return NULL; }
      auto long long read_int(yyjson_val* obj, const char* key){ yyjson_val* v= yyjson_obj_get(obj,key); return v? (long long)yyjson_get_sint(v) : 0; }
      auto const char* read_str(yyjson_val* obj, const char* key){ yyjson_val* v= yyjson_obj_get(obj,key); return v? yyjson_get_str(v) : NULL; }
      struct TypedObjectFieldRoute {
        const char* symbol;
        int native_direct;
        int checked;
      };

      auto int read_typed_object_field_route(
          long long bid, size_t ii, int plan_index, const char* field, long long slot,
          const char* storage, int store, struct TypedObjectFieldRoute* out) {
        yyjson_val* rows = fn_metadata ? yyjson_obj_get(fn_metadata, "route_decisions") : NULL;
        const char* semantic = store ? "FieldSet" : "FieldGet";
        yyjson_val* plan = typed_object_plan_at_index(root, plan_index);
        const char* box_name = plan ? read_str(plan, "box_name") : NULL;
        *out = (struct TypedObjectFieldRoute){0};
        if (yyjson_is_arr(rows)) {
          for (size_t i = 0; i < yyjson_arr_size(rows); ++i) {
            yyjson_val* row = yyjson_arr_get(rows, i);
            const char* kind = read_str(row, "source_plan_kind");
            long long block, index, selected_slot;
            if (!kind || strcmp(kind, "TypedObjectExactSlotRoute") ||
                !hako_llvmc_json_read_i64_field(row, "block", &block) || block != bid ||
                !hako_llvmc_json_read_i64_field(row, "instruction_index", &index) ||
                index != (long long)ii) continue;
            const char* op = read_str(row, "semantic_op");
            const char* field_id = read_str(row, "field_id");
            const char* receiver = read_str(row, "receiver_box_name");
            const char* selected_storage = read_str(row, "selected_storage");
            const char* form = read_str(row, "selected_lowering_form");
            const char* symbol = read_str(row, "selected_bridge_symbol");
            if (out->symbol || !op || strcmp(op, semantic) ||
                !field_id || strcmp(field_id, field) ||
                !receiver || !box_name || strcmp(receiver, box_name) ||
                !hako_llvmc_json_read_i64_field(row, "selected_slot", &selected_slot) ||
                selected_slot != slot || !selected_storage ||
                (strcmp(selected_storage, storage) &&
                 (strcmp(selected_storage, "i64") || strcmp(storage, "isize")) &&
                 (strcmp(selected_storage, "u64") || strcmp(storage, "usize"))) ||
                !form || (strcmp(form, "native_direct") && strcmp(form, "exact_helper_bridge")) ||
                !llvm_quoted_symbol_name_is_safe(symbol)) return 0;
            out->symbol = symbol;
            out->checked = 1;
            out->native_direct = !strcmp(form, "native_direct");
          }
        }
        if (out->symbol) return 1;
        if (!typed_object_storage_is_legacy_i64(storage) &&
            !typed_object_storage_is_handle(storage)) return 0;
        out->symbol = store ? "nyash.object.field_set_hii" : "nyash.object.field_get_hii";
        return 1;
      }

      auto size_t generic_pure_function_param_count(yyjson_val* fn) {
        yyjson_val* params = fn ? yyjson_obj_get(fn, "params") : NULL;
        return (params && yyjson_is_arr(params)) ? yyjson_arr_size(params) : 0;
      }
      auto char* concat_owned_string_consts(const char* lhs, size_t lhs_len, const char* rhs, size_t rhs_len) {
        if (rhs_len == SIZE_MAX || lhs_len > SIZE_MAX - rhs_len - 1) return NULL;
        char* out = (char*)malloc(lhs_len + rhs_len + 1);
        if (!out) return NULL;
        if (lhs_len) memcpy(out, lhs, lhs_len);
        if (rhs_len) memcpy(out + lhs_len, rhs, rhs_len);
        out[lhs_len + rhs_len] = '\0';
        return out;
      }
      auto int put_str_const_owned(long long r, char* v, size_t byte_len) {
        if (!v) return 0;
        if (owned_str_consts_n >= ARR_LEN(owned_str_consts)) {
          note_generic_capacity_overflow("generic_owned_string_const_inventory_full");
          free(v);
          return 0;
        }
        if (!put_str_const(r, v, byte_len)) {
          free(v);
          return 0;
        }
        owned_str_consts[owned_str_consts_n++] = v;
        return 1;
      }
      auto void free_owned_str_consts(void) {
        for (size_t i = 0; i < owned_str_consts_n; i++) {
          free(owned_str_consts[i]);
          owned_str_consts[i] = NULL;
        }
        owned_str_consts_n = 0;
      }
      #include "hako_llvmc_ffi_array_string_origin_promotion.inc"
      #include "hako_llvmc_ffi_indexof_observer_state.inc"
      #include "hako_llvmc_ffi_array_string_window_policy.inc"
      #include "hako_llvmc_ffi_array_slot_emit.inc"
      #include "hako_llvmc_ffi_mir_call_need_vocab.inc"
      #include "hako_llvmc_ffi_indexof_observer_lowering.inc"
      #include "hako_llvmc_ffi_array_text_edit_metadata.inc"
      #include "hako_llvmc_ffi_array_text_loop_session_metadata.inc"
      #include "hako_llvmc_ffi_string_dead_text_region_metadata.inc"
      #include "hako_llvmc_ffi_string_chain_terms.inc"
      #include "hako_llvmc_ffi_string_candidate_plan_readers.inc"
      #include "hako_llvmc_ffi_mir_call_surface_policy.inc"
      #include "hako_llvmc_ffi_string_concat_lowering.inc"
      #include "hako_llvmc_ffi_string_chain_policy.inc"
      #include "hako_llvmc_ffi_const_string_hoist.inc"
      #include "hako_llvmc_ffi_core_method_metadata.inc"
      #include "hako_llvmc_ffi_global_call_route_registry.inc"
      #include "hako_llvmc_ffi_lowering_plan_metadata.inc"
      #include "hako_llvmc_ffi_extern_call_route_registry.inc"
      #include "hako_llvmc_ffi_generic_method_result_metadata.inc"
      struct PhysicalDefinitionPlan* definition_plan = &invocation->definitions;
      #include "hako_llvmc_ffi_module_leaf_function_emit.inc"
      #include "hako_llvmc_ffi_same_module_function_plan.inc"
      auto void emit_module_function_declarations(FILE* f) {
        /*
         * Planned module symbols are emitted as definitions below. LLVM 18 treats
         * a same-name declare+define pair in textual IR as a redefinition, while
         * forward calls to later definitions do not require declarations.
         */
        (void)f;
      }
      #include "hako_llvmc_ffi_mir_call_route_policy.inc"
      #include "hako_llvmc_ffi_mir_call_need_policy.inc"
      #include "hako_llvmc_ffi_mir_call_prepass.inc"
      #include "hako_llvmc_ffi_mir_call_shell.inc"
      #define HAKO_LLVM_READONLY_ATTRS " nounwind readonly willreturn"
      char llpath[1024] = {0};
      FILE* f = NULL;
      #include "hako_llvmc_ffi_pure_compile_generic_lowering.inc"
      #undef consts
      #undef consts_n
      #undef const_by_reg
      #undef const_by_reg_present
      #undef str_consts
      #undef str_consts_n
      #undef owned_str_consts
      #undef owned_str_consts_n
      #undef str_const_box_skip
      #undef str_const_box_skip_n
      #undef str_const_box_emitted
      #undef str_const_box_emitted_n
      #undef types
      #undef types_n
      #undef copy_alias
      #undef copy_alias_n
      #undef scan_origin
      #undef scan_origin_n
      #undef origin
      #undef origin_n
      #undef typed_object_bindings
      #undef typed_object_bindings_n
      #undef boxed_sum_bindings
      #undef boxed_sum_bindings_n
      #undef phis
      #undef phi_n
      #undef generic_walk_trace_budget
      #undef generic_call_trace_budget
      #undef generic_method_trace_budget
      #undef generic_capacity_overflow
      #undef generic_capacity_overflow_reason
  if (ptfb_contract_bound) {
    return set_err_owned(
        err_out,
        "contract-bound module cannot use compatibility replay");
  }
  hako_llvmc_emit_route_replay("none", "unsupported_pure_shape");
  emit_pure_unsupported_shape_inventory();
#undef note_pure_unsupported_shape_detail
#undef note_pure_unsupported_shape
#undef note_pure_unsupported_shape_route_detail
#undef emit_pure_unsupported_shape_inventory
  return hako_llvmc_pure_unsupported_shape_set_error(err_out, &pure_unsupported_diag);
}

/* Sole document owner for the existing pure-first file ingress. */
static int compile_json_compat_pure_profile(
    const char* json_in,
    const char* obj_out,
    char** err_out,
    enum HakoLlvmcIngressProfile ingress_profile) {
  yyjson_doc* document = hako_json_v1_read_owned_file(json_in, err_out);
  if (!document) return -1;
  struct HakoLlvmcInvocation invocation;
  hako_llvmc_invocation_init(
      &invocation,
      document,
      hako_llvmc_capture_allocation_config(),
      ingress_profile);
  int rc = compile_doc_compat_pure(&invocation, json_in, obj_out, err_out);
  hako_llvmc_invocation_destroy(&invocation);
  return rc;
}

/* Selected Boundary callers receive the strict profile at the existing
 * recipe-aware export; no dispatcher or semantic product is duplicated. */
static int compile_json_pure_first_selected(
    const char* json_in, const char* obj_out, char** err_out) {
  return compile_json_compat_pure_profile(
      json_in,
      obj_out,
      err_out,
      HAKO_LLVMC_INGRESS_BOUNDARY_PURE_FIRST);
}

static int compile_json_with_options_profile(
    const char* json_in,
    const char* obj_out,
    const hako_llvmc_physical_contract_v1* contract,
    char** err_out) {
  yyjson_doc* document;
  struct HakoLlvmcPhysicalOptions options = {0};
  struct HakoLlvmcInvocation invocation;
  enum HakoLlvmcIngressProfile ingress_profile;
  int rc;
  if (!json_in || !obj_out || !contract) {
    return set_err_owned(err_out, "[freeze:contract][compile-options/input]");
  }
  if (contract->ingress_profile == HAKO_LLVMC_PHYSICAL_PROFILE_GENERIC_COMPAT) {
    ingress_profile = HAKO_LLVMC_INGRESS_GENERIC_COMPAT;
  } else if (contract->ingress_profile == HAKO_LLVMC_PHYSICAL_PROFILE_BOUNDARY_PURE_FIRST) {
    ingress_profile = HAKO_LLVMC_INGRESS_BOUNDARY_PURE_FIRST;
  } else {
    return set_err_owned(err_out, "[freeze:contract][compile-options/profile]");
  }
  if (hako_llvmc_physical_options_copy(
          &options, contract, err_out) != 0) {
    return -1;
  }
  document = hako_json_v1_read_owned_file(json_in, err_out);
  if (!document) {
    hako_llvmc_physical_options_destroy(&options);
    return -1;
  }
  hako_llvmc_invocation_init(
      &invocation,
      document,
      hako_llvmc_capture_allocation_config(),
      ingress_profile);
  /* The options copy is the only value that may cross into lowering. */
  invocation.options = options;
  options = (struct HakoLlvmcPhysicalOptions){0};
  rc = compile_doc_compat_pure(&invocation, json_in, obj_out, err_out);
  hako_llvmc_invocation_destroy(&invocation);
  return rc;
}

__attribute__((visibility("default")))
int hako_llvmc_compile_json_with_options_v1(
    const char* json_in,
    const char* obj_out,
    const hako_llvmc_physical_contract_v1* contract,
    char** err_out) {
  return compile_json_with_options_profile(json_in, obj_out, contract, err_out);
}

__attribute__((visibility("default")))
int hako_llvmc_link_obj(const char* obj_in, const char* exe_out, const char* extra_ldflags, char** err_out) {
  return forward_link_obj_to_aot(obj_in, exe_out, extra_ldflags, err_out);
}

__attribute__((visibility("default")))
int hako_llvmc_link_obj_v2(
    const char* obj_in,
    const char* exe_out,
    const char* runtime_archive_path,
    const char* extra_ldflags,
    char** err_out) {
  return forward_link_obj_to_aot_v2(
      obj_in, exe_out, runtime_archive_path, extra_ldflags, err_out);
}
