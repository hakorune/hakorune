/* Exact physical obligations on supplied CFG edges. Not a source Home. */
enum { LV4_INDEXED_SAFE_MUTEX = 1, LV4_LIVE = 1, LV4_LOCAL_VALUE_ARRAY_LIVE = 515 };
enum { LV4_FLOW_RECEIVER_MISMATCH = -2, LV4_CONDITIONAL_OBJECT = 260 };
_Static_assert(LV4_CONDITIONAL_OBJECT < LV4_TRANSFER_BASE, "Mixed/Map states overlap");

static int lv4_indexed_live(hako_lv4_function_index* fn, uint32_t id, int kind,
    const hako_lv4_state* state, uint32_t object, int check_object) {
  hako_lv4_value* value = lv4_index_value(fn, id);
  if (!value || value->kind != kind || (check_object && (!value->object_id_set || value->object_id != object))) return 0;
  /* Borrowed operand (-2): a receiver handle lives for the whole call. */
  if (value->origin == -2) return kind == LV4_HANDLE;
  return value->origin >= 0 && state[value->origin] == LV4_LIVE;
}

/* A checked-map read operand: a live owned lease, or a caller-owned MapBox
 * formal (origin -2) borrowed for the whole call. Only the read lane uses
 * this predicate — install and end lanes keep lv4_indexed_live, so borrowed
 * storage is never mutated or ended. */
static int lv4_indexed_map_readable(hako_lv4_function_index* fn, uint32_t id,
    const hako_lv4_state* state) {
  hako_lv4_value* value = lv4_index_value(fn, id);
  if (!value || (value->kind != LV4_MAP && !(value->kind == LV4_COUNTED && value->counted_map))) return 0;
  if (value->origin == -2) return 1;
  return value->origin >= 0 && state[value->origin] == LV4_LIVE;
}

#include "hako_llvmc_ffi_lifecycle_v4_plugin_flow.inc"
#include "hako_llvmc_ffi_lifecycle_v4_map_support.inc"
#include "hako_llvmc_ffi_lifecycle_v4_field_borrow.inc"

#include "hako_llvmc_ffi_lifecycle_v4_owned_array_flow.inc"

#include "hako_llvmc_ffi_lifecycle_v4_indexed_birth_fields.inc"

/* Wrapper arguments and Map keys snapshots are ordinary Array handles.
 * Neither producer yields an indexed object, Map or owned-object descriptor. */
static hako_lv4_value* lv4_array_result_root(hako_lv4_function_index* fn, uint32_t id,
    const char* producer_kind) {
  hako_lv4_value* root = lv4_value_alias_root(fn, lv4_index_value(fn, id));
  if (!root || root->kind != LV4_HANDLE || root->origin < 0 ||
      !lv4_is(root->instruction, "op", "invoke_normal_result")) return NULL;
  hako_lv4_block* origin = lv4_index_block(fn, lv4_u(root->instruction, "invoke_block"));
  return origin && lv4_is(yyjson_obj_get(lv4_term(origin->block), "operation"),
      "kind", producer_kind) ? root : NULL;
}

#include "hako_llvmc_ffi_lifecycle_v4_borrowed_result_anchor.inc"
#include "hako_llvmc_ffi_lifecycle_v4_field_dependency_liveness.inc"
#include "hako_llvmc_ffi_lifecycle_v4_mixed_result_flow.inc"

#include "hako_llvmc_ffi_lifecycle_v4_shared_flow.inc"

#include "hako_llvmc_ffi_lifecycle_v4_received_field_read.inc"
#include "hako_llvmc_ffi_lifecycle_v4_field_array_flow.inc"
#include "hako_llvmc_ffi_lifecycle_v4_counted_flow.inc"
#include "hako_llvmc_ffi_lifecycle_v4_indexed_rows.inc"

#include "hako_llvmc_ffi_lifecycle_v4_flow_workspace.inc"


#include "hako_llvmc_ffi_lifecycle_v4_indexed_return.inc"

static int lv4_indexed_flow_block(const hako_lv4_input* in, size_t fi, size_t bi,
    hako_lv4_worklist* work) {
  hako_lv4_function_index* fn = &in->index[fi];
  yyjson_val* blocks = hako_physical_blocks(fn->function);
  yyjson_val* block = yyjson_arr_get(blocks, bi);
  yyjson_val* term = lv4_term(block);
  size_t count = lv4_state_count(fn), stride = work->stride, use_position = yyjson_arr_size(yyjson_obj_get(block, "instructions"));
  int faulted = work->faults[bi];
  if (in->measurement) in->measurement->v4_flow_blocks++;
  hako_lv4_state *state = work->scratch, *normal = state + stride;
  memcpy(state, work->states + bi * stride, stride * sizeof(*state));
  int birth = lv4_is(fn->function, "role", "birth_unit");
  int ordinary = lv4_is_ordinary(fn->function);
  if (!lv4_indexed_rows(in, fn, block, state, faulted, birth)) return 0;
  if (lv4_is(term, "op", "return") || lv4_is(term, "op", "return_fault")) {
    if (fn->has_counted) {
      for (size_t i = 0; i < fn->value_count; i++) {
        const hako_lv4_value* value = &fn->values[i];
        if (value->kind == LV4_COUNTED && state[value->origin]) {
          work->counted_error = "counted-live-at-return";
          return 0;
        }
      }
    }
    return lv4_indexed_return(in, fn, term, state, faulted);
  }
  memcpy(normal, state, stride * sizeof(*state));
  int failed = faulted;
  if (lv4_is(term, "op", "invoke")) {
    yyjson_val* op = yyjson_obj_get(term, "operation");
    failed = 1;
    if (lv4_string_pending(state, count) && !(lv4_is(op, "kind", "string_end") || lv4_is(op, "kind", "string_end_if_owned"))) return 0;
    if ((lv4_string_held(state, count) || lv4_string_call_pending(state, count)) && (lv4_is(op, "kind", "ordinary_call") ||
        hako_physical_array_text_append(op) || hako_physical_map_field_text_access(op) || (hako_physical_string_kind(yyjson_get_str(yyjson_obj_get(op, "kind"))) && !(lv4_is(op, "kind", "string_end") || lv4_is(op, "kind", "string_end_if_owned"))))) return 0;
    if (hako_physical_counted_kind(yyjson_get_str(yyjson_obj_get(op, "kind")))) {
      if (!lv4_counted_step(in, fn, op, lv4_u(block, "id"), faulted, state, normal)) {
        work->counted_error = "counted-invalid-slot";
        return 0;
      }
    } else if (lv4_is(op, "kind", "plugin_invoke")) {
      if (fi || birth || ordinary || !lv4_plugin_step(in, fn, op, bi, faulted, state, normal)) return 0;
    } else if (lv4_shared_kind(op)) {
      if (!lv4_shared_step(in, fn, op, block, birth, faulted, state, normal, bi)) return 0;
    } else if (lv4_owned_array_kind(op)) {
      if (birth || !lv4_owned_array_step(in, fn, op, faulted, state, normal, bi)) return 0;
    } else if (lv4_carrier_array_kind(op)) {
      if (birth || !lv4_carrier_array_step(fn, op, faulted, state, normal)) return 0;
    } else if (lv4_is(op, "kind", "map_field_keys")) {
      if (faulted || birth || state[bi] || in->profile != LV4_INDEXED_SAFE_MUTEX ||
          !lv4_birth_dynamic(in, op) || lv4_slot(in, op) < 0 ||
          !lv4_readable_object(in, fn, lv4_u(op, "base"), state, lv4_u(block, "id"),
              lv4_u(op, "object_id"), 1)) return 0;
      normal[bi] = LV4_LIVE;
    } else if (lv4_is(op, "kind", "string_field_materialize")) {
      if (faulted || birth || state[bi] || !lv4_birth_dynamic(in, op) ||
          !lv4_received_field_readable(in, fn, op, state, lv4_u(block, "id"), use_position) ||
          !lv4_string_push(state, count, &normal[bi])) return 0;
    } else if (!hako_physical_array_text_append(op) && hako_physical_string_operand_count(op)) {
      if ((birth && !hako_physical_string_kind(yyjson_get_str(yyjson_obj_get(op, "kind")))) || faulted || state[bi]) return 0;
      if (hako_physical_map_field_text_access(op) && (in->profile != LV4_INDEXED_SAFE_MUTEX ||
          !lv4_birth_dynamic(in, op) || lv4_slot(in, op) < 0 ||
          !lv4_readable_object(in, fn, lv4_u(op, "base"), state, lv4_u(block, "id"),
              lv4_u(op, "object_id"), 1))) return 0;
      if (!lv4_string_invoke_operands_live(fn, op, state)) return 0;
      if (lv4_is(op, "kind", "map_field_install_indexed")) {
        hako_lv4_value* candidate = lv4_index_value(fn, lv4_u(op, "value"));
        if (!candidate || candidate->origin < 0 ||
            !lv4_indexed_live(fn, candidate->id, LV4_HANDLE, state, lv4_u(op, "payload_object_id"), 1) ||
            !lv4_field_install_disjoint(fn, lv4_u(op, "base"), candidate->id)) return 0;
        /* The field owns the child only on Normal; pre-commit Fault keeps
         * the caller's Home. Detached old-value End cannot reacquire it. */
        normal[candidate->origin] = 0;
      }
      if (hako_physical_string_result(yyjson_get_str(yyjson_obj_get(op, "kind"))) == 1 &&
          !lv4_string_push(state, count, &normal[bi])) return 0;
      if (hako_physical_string_result(yyjson_get_str(yyjson_obj_get(op, "kind"))) >= 2 || hako_physical_map_field_text_access(op)) normal[bi] = LV4_LIVE;
    } else if (lv4_is(op, "kind", "string_end") || lv4_is(op, "kind", "string_end_if_owned")) {
      hako_lv4_value* value = lv4_index_value(fn, lv4_u(op, "value"));
      int conditional = lv4_is(op, "kind", "string_end_if_owned");
      if (!value || (!conditional && value->kind != LV4_OWNED_STRING) ||
          (conditional && !lv4_text_readable(fn, value, state))) return 0;
      int origin = conditional ? lv4_text_origin(fn, value) : value->origin;
      if (origin != -1 && !lv4_string_end_paths(state, normal, count, origin, faulted)) return 0;
    } else if (lv4_is(op, "kind", "ordinary_call")) {
      yyjson_val* call = yyjson_obj_get(op, "call");
      yyjson_val* args = yyjson_obj_get(call, "args");
      uint32_t target = lv4_u(call, "target");
      yyjson_val* callee = (target < in->index_count) ? in->index[target].function : NULL;
      yyjson_val* receiver = yyjson_obj_get(call, "receiver");
      int callee_has_receiver = callee && yyjson_is_uint(yyjson_obj_get(callee, "receiver"));
      int want_unit = lv4_is(op, "result", "unit");
      /* A zero-argument Unit call in Birth must carry either a committed
         child field loan or an exact, still unpublished parent receiver. */
      int birth_i64 = birth && lv4_is(op, "result", "i64");
      hako_lv4_value* birth_receiver = receiver && yyjson_is_uint(receiver) ?
          lv4_index_value(fn, (uint32_t)yyjson_get_uint(receiver)) : NULL;
      int birth_unit = birth && want_unit && callee_has_receiver && !yyjson_arr_size(args) &&
          (lv4_birth_field_borrow_live(in, fn, lv4_value_alias_root(fn, birth_receiver),
              state, lv4_u(block, "id")) ||
           lv4_birth_parent_unit(in, fn, birth_receiver, &in->index[target], state, lv4_u(block, "id")));
      if ((fi && !ordinary && !birth_i64 && !birth_unit) || faulted || state[bi] || !target || target >= in->index_count ||
          !hako_physical_string(yyjson_obj_get(callee, "role"),
              hako_physical_ordinary_result_role(yyjson_obj_get(op, "result"))) ||
          (callee_has_receiver != (receiver && !yyjson_is_null(receiver))) ||
          yyjson_arr_size(args) != yyjson_arr_size(yyjson_obj_get(in->index[target].function, "params"))) return 0;
      if (callee_has_receiver) {
        if (!yyjson_is_uint(receiver) || !in->index[target].receiver_object_set) return 0;
        hako_lv4_value* receiver_value = lv4_index_value(fn, lv4_u(call, "receiver"));
        if (!lv4_borrowed_receiver_readable(in, fn, receiver_value, op, state,
                lv4_u(block, "id"), use_position, in->index[target].receiver_object))
          return LV4_FLOW_RECEIVER_MISMATCH;
      }
      {
        yyjson_val* cparams = yyjson_obj_get(in->index[target].function, "params");
        for (size_t i = 0; i < yyjson_arr_size(args); i++) {
          yyjson_val* arg = yyjson_arr_get(args, i);
          hako_lv4_value* value = lv4_index_value(fn, lv4_u(arg, "value"));
          /* Corroborated pair per ordinal: a caller-owned live map lease
             spelled "map" rides the edge borrowed against a "map" formal;
             the loan consumes nothing and the caller still owns End. Every
             other pair stays i64, and a map claim on either side alone is
             ABI drift, never a silent scalar fill. */
          const char* repr = yyjson_get_str(yyjson_obj_get(
              yyjson_arr_get(cparams, i), "representation"));
          const char* arg_kind = yyjson_get_str(yyjson_obj_get(arg, "kind"));
          if (lv4_is(arg, "kind", "borrowed_carrier")) {
            if (in->index[target].has_owned_parameters || !lv4_dynamic_carrier_live(value, state)) return 0;
            continue;
          }
          if (lv4_is(yyjson_arr_get(cparams, i), "ownership", "take")) {
            hako_lv4_value* root = lv4_take_call_argument_root(in, fn, call, i, lv4_u(block, "id"));
            if (!root || root->origin < 0 || (size_t)root->origin >= count ||
                state[root->origin] != LV4_LIVE) return 0;
            /* Entry consumes on both edges; alias repetition sees a spent origin. */
            normal[root->origin] = state[root->origin] = 0;
            continue;
          }
          if (repr && !strcmp(repr, "borrowed_kind_payload_v1")) {
            yyjson_val* kind = yyjson_obj_get(arg, "kind");
            yyjson_val* view = yyjson_obj_get(yyjson_arr_get(cparams, i), "object_view");
            unsigned finite_domain = hako_physical_finite_domain(yyjson_arr_get(cparams, i));
            int class_domain = yyjson_is_uint(view);
            int nonnull_domain = yyjson_is_true(yyjson_obj_get(yyjson_arr_get(cparams, i), "object_nonnull_view"));
            if (nonnull_domain && yyjson_is_uint(kind) && yyjson_get_uint(kind) != 3) return 0;
            int text_domain = yyjson_is_true(yyjson_obj_get(yyjson_arr_get(cparams, i), "text_view"));
            int integer_domain = yyjson_is_true(yyjson_obj_get(yyjson_arr_get(cparams, i), "integer_view"));
            int bool_domain = yyjson_is_true(yyjson_obj_get(yyjson_arr_get(cparams, i), "bool_view"));
            /* An opaque borrowed pair keeps its original tag through this
               Call. The emitter checks kind==1 on the caller's own Fault
               edge; an already-projected I64 cannot masquerade as tagged. */
            yyjson_val* source_param = lv4_borrowed_formal_parameter(fn, value);
            int checked_integer_pair = integer_domain && arg_kind && !strcmp(arg_kind, "tagged") &&
                lv4_borrowed_tagged_formal(fn, value) && source_param &&
                yyjson_is_null(yyjson_obj_get(source_param, "object_view"));
            if (bool_domain && (!yyjson_is_uint(kind) || yyjson_get_uint(kind) != NYRT_DYNAMIC_TAG_BOOL_V1 ||
                !value || value->kind != LV4_BOOL)) return 0;
            if (integer_domain && !checked_integer_pair && (!yyjson_is_uint(kind) || yyjson_get_uint(kind) != NYRT_DYNAMIC_TAG_I64_V1 ||
                !value || value->kind != LV4_I64)) return 0;
            if (arg_kind && !strcmp(arg_kind, "borrowed_text")) {
              yyjson_val* operand = yyjson_obj_get(arg, "operand");
              if (!(hako_physical_input_domain(yyjson_arr_get(cparams, i)) & (1u << NYRT_DYNAMIC_TAG_TEXT_V1)) || class_domain ||
                  !(lv4_is(operand, "kind", "static_text") || lv4_is(operand, "kind", "owned_string")) ||
                  !lv4_string_indexed_operand(fn, operand, state)) return 0;
              continue; /* Caller owns the pair through either Call outcome. */
            }
            if (arg_kind && !strcmp(arg_kind, "tagged")) {
              if (nonnull_domain && !lv4_nonnull_object_formal(fn, value, (uint32_t)yyjson_get_uint(view))) return 0;
              unsigned incoming = hako_physical_input_domain(lv4_borrowed_formal_parameter(fn, value));
              if (finite_domain && (!incoming || (incoming & ~finite_domain))) return 0;
              if (!finite_domain && !text_domain && (incoming & (1u << NYRT_DYNAMIC_TAG_TEXT_V1))) return 0;
              if ((!finite_domain && !(text_domain ? lv4_borrowed_text_formal(fn, value) : lv4_borrowed_tagged_formal(fn, value))) ||
                  (class_domain && !lv4_borrowed_object_formal(fn, value, (uint32_t)yyjson_get_uint(view)))) return 0;
            } else if (arg_kind && !strcmp(arg_kind, "nullable_typed_object")) {
              /* A caller-owned received nullable lends its handle lane
                 borrowed: the Void sentinel or a live lease — never a
                 spent origin, never a forwarded tagged carrier. The ABI
                 owner selects tag 0/3 at runtime. */
              if (finite_domain || nonnull_domain) return 0;
              int array_borrow = value && value->kind == LV4_SLOT_BORROW;
              if (value && value->kind == LV4_BORROWED_OBJECT) {
                if (!lv4_borrowed_argument_readable(in, fn, value, op, state,
                    lv4_u(block, "id"), use_position,
                    class_domain ? (uint32_t)yyjson_get_uint(view) : 0, class_domain)) return 0;
              } else if (value && value->kind == LV4_MIXED_OBJECT) {
                /* Preserve the conditional obligation. Fresh and the SAME
                   fixed-formal actual both agree with the receiving domain;
                   nested Mixed anchors share one decreasing recursion budget. */
                if (!lv4_mixed_result_readable_depth(in, fn, value, state, lv4_u(block, "id"),
                    fn->value_count + 1, class_domain ? (uint32_t)yyjson_get_uint(view) : 0,
                    class_domain)) return 0;
              } else if (array_borrow && lv4_object_field_borrow_operation(fn, value)) {
                /* A nullable object field borrow lends its handle lane for this Call. */
                if ((class_domain && (!value->object_id_set || value->object_id != yyjson_get_uint(view))) ||
                    !lv4_slot_borrow_readable(in, fn, value, state, lv4_u(block, "id"))) return 0;
              } else if (array_borrow) {
                if (!class_domain || !lv4_owned_array_borrow_live(fn, value, state) ||
                    !value->object_id_set || value->object_id != yyjson_get_uint(view)) return 0;
              } else if (value && value->kind == LV4_HANDLE && value->origin == LV4_OWNED_FIELD_BORROW) {
                if ((class_domain && (!value->object_id_set || value->object_id != yyjson_get_uint(view))) ||
                    !lv4_nullable_field_loan_readable(in, fn, value->id, state,
                        lv4_u(block, "id"), class_domain ? (uint32_t)yyjson_get_uint(view) : 0,
                        class_domain)) return 0;
              } else if (!value || value->kind != LV4_HANDLE || value->origin < 0 ||
                  state[value->origin] != LV4_LIVE) return 0;
              /* A nullable spelling cannot erase a known New/Copy class.
                 Unknown acquired call-result class is checked in prologue. */
              if (class_domain && lv4_borrowed_typed_live(in, fn, value, state) &&
                  value->object_id != yyjson_get_uint(view)) return 0;
            } else if (yyjson_is_uint(kind)) {
              uint64_t tag = yyjson_get_uint(kind);
              /* A provided field lends its nonnull child only through the
                 same live-parent/unique-writer/unchanged-interval proof as a
                 receiver. BorrowForCall consumes no lease on either edge. */
              int provided_borrow = tag == NYRT_DYNAMIC_TAG_HANDLE_V1 && value && value->kind == LV4_HANDLE &&
                  value->origin == LV4_OWNED_FIELD_BORROW && value->object_id_set &&
                  lv4_readable_object(in, fn, value->id, state, lv4_u(block, "id"), value->object_id, 1);
              if (finite_domain && (tag > NYRT_DYNAMIC_TAG_TEXT_V1 || !(finite_domain & (1u << tag)))) return 0;
              if (class_domain && (tag != NYRT_DYNAMIC_TAG_NULL_V1 && tag != NYRT_DYNAMIC_TAG_HANDLE_V1)) return 0;
              /* Tag 0 admits the exact const_null producer only — a
                 forged zero payload never spells the null actual. */
              if (!value ||
                  (tag == NYRT_DYNAMIC_TAG_NULL_V1 &&
                      !lv4_is(value->instruction, "op", "const_null")) ||
                  (tag == NYRT_DYNAMIC_TAG_I64_V1 && value->kind != LV4_I64) ||
                  (tag == NYRT_DYNAMIC_TAG_BOOL_V1 && value->kind != LV4_BOOL) ||
                  (tag == NYRT_DYNAMIC_TAG_HANDLE_V1 && !lv4_borrowed_typed_live(in, fn, value, state) && !provided_borrow) ||
                  tag > NYRT_DYNAMIC_TAG_HANDLE_V1) return 0;
              if (class_domain && tag == NYRT_DYNAMIC_TAG_HANDLE_V1 && value->object_id != yyjson_get_uint(view)) return 0;
            } else return 0;
            continue; /* BorrowForCall: no lease state is consumed. */
          }
          int want = repr && !strcmp(repr, "i64") ? LV4_I64
              : repr && !strcmp(repr, "map") ? LV4_MAP : LV4_BAD;
          if (!value || value->kind != want) return 0;
          if (want == LV4_MAP) {
            if (!arg_kind || strcmp(arg_kind, "map") ||
                !lv4_indexed_live(fn, value->id, LV4_MAP, state, 0, 0) ||
                !lv4_map_support_allowed(fn, state, value->id, NULL, NULL, 0))
              return 0;
          } else if (!arg_kind || strcmp(arg_kind, "i64")) return 0;
        }
      }
      if (lv4_is(op, "result", "text")) {
        yyjson_val* cleanup = yyjson_obj_get(op, "text_argument_cleanup");
        size_t size = yyjson_arr_size(cleanup);
        if (!size) {
          if (!lv4_string_push(state, count, &normal[bi])) return 0;
        } else {
          hako_lv4_state top = lv4_string_domain_top(state, count, LV4_STRING_RANK_BASE, LV4_STRING_HOME_BASE);
          if (size > top - LV4_STRING_RANK_BASE || top + 1 >= LV4_STRING_HOME_BASE) return 0;
          for (size_t i = 0; i < size; i++) {
            hako_lv4_value* arg = lv4_index_value(fn, (uint32_t)yyjson_get_uint(yyjson_arr_get(cleanup, i)));
            if (!arg || arg->kind != LV4_OWNED_STRING || arg->origin < 0 || (size_t)arg->origin >= count ||
                state[arg->origin] != top - i) return 0;
            normal[arg->origin] = state[arg->origin] + 1;
          }
          normal[bi] = (top - size + 1) | LV4_STRING_CALL_HELD;
        }
      } else if (lv4_is(op, "result", "nullable_text") || lv4_is(op, "result", "dynamic_carrier")) {
        /* Normal either receives the callee token or publishes the legacy pair. */
        normal[bi] = LV4_DYNAMIC_CARRIER_LIVE;
      } else if (!want_unit && !lv4_is(op, "result", "borrowed_nullable_handle"))
        normal[bi] = lv4_is(op, "result", "mixed_handle") ? LV4_CONDITIONAL_OBJECT : LV4_LIVE;
    } else if (lv4_is(op, "kind", "dynamic_array_get")) {
      hako_lv4_value* index = lv4_index_value(fn, lv4_u(op, "index"));
      if ((fi && !ordinary && !birth) || birth || faulted || state[bi] ||
          (!lv4_field_array_readable(in, fn, lv4_u(op, "array"), state, lv4_u(block, "id")) &&
              !lv4_local_value_array_live(fn, lv4_u(op, "array"), state)) ||
          !index || index->kind != LV4_I64) return 0;
      normal[bi] = LV4_DYNAMIC_CARRIER_LIVE;
    } else if (lv4_is(op, "kind", "dynamic_invoke")) {
      if ((fi && !ordinary && !birth) || birth || faulted || state[bi] ||
          !lv4_dynamic_invoke_operands_live(in, fn, op, state)) return 0;
      normal[bi] = LV4_DYNAMIC_CARRIER_LIVE;
    } else if (lv4_is(op, "kind", "dynamic_carrier_integer")) {
      hako_lv4_value* carrier = lv4_index_value(fn, lv4_u(op, "carrier"));
      if (birth || faulted || state[bi] || !lv4_dynamic_carrier_live(carrier, state)) return 0;
      normal[bi] = LV4_LIVE;
    } else if (lv4_is(op, "kind", "dynamic_materialize_borrowed")) {
      if (!lv4_is(fn->function, "role", "ordinary_dynamic_carrier") || faulted || state[bi]) return 0;
      if (!lv4_materialization_operand(fn, op)) return 0;
      normal[bi] = LV4_DYNAMIC_CARRIER_LIVE;
    } else if (lv4_is(op, "kind", "dynamic_borrowed_integer")) {
      if (birth || faulted || state[bi] || !lv4_original_borrowed_formal(fn, lv4_u(op, "tagged"))) return 0;
      normal[bi] = LV4_LIVE;
    } else if (lv4_is(op, "kind", "dynamic_carrier_sub_i64")) {
      hako_lv4_value* carrier = lv4_index_value(fn, lv4_u(op, "carrier"));
      hako_lv4_value* rhs = lv4_index_value(fn, lv4_u(op, "rhs"));
      if (birth || faulted || state[bi] || !lv4_dynamic_carrier_live(carrier, state) ||
          !rhs || rhs->kind != LV4_I64) return 0;
      /* The input carrier stays live; Normal owns a fresh result carrier. */
      normal[bi] = LV4_DYNAMIC_CARRIER_LIVE;
    } else if (lv4_is(op, "kind", "dynamic_carrier_end")) {
      hako_lv4_value* carrier = lv4_index_value(fn, lv4_u(op, "carrier"));
      if (birth || !carrier || carrier->kind != LV4_DYNAMIC_CARRIER || carrier->origin < 0 ||
          state[carrier->origin] != LV4_DYNAMIC_CARRIER_LIVE) return 0;
      /* Runtime End consumes even when it records Fault; the Fault edge must
         never retry this same carrier. */
      normal[carrier->origin] = state[carrier->origin] = 0;
    } else if (lv4_is(op, "kind", "new_box") || lv4_is(op, "kind", "map_new") ||
        lv4_is(op, "kind", "map_prepare_key")) {
      /* A provider `new <Child>` inside a birth unit issues the child
         allocation on the shared frame, so `new_box` is admitted there:
         the produced lease is still a caller-owned in-flight handle. */
      if ((fi && !ordinary && !birth) || faulted || state[bi]) return 0;
      if (hako_physical_counted_map_new(op) && (birth || !in->counted_map)) return 0;
      if (lv4_is(op, "kind", "new_box") && !lv4_layout(in, lv4_u(op, "object_id"))) return 0;
      if (hako_physical_map_kind(yyjson_get_str(yyjson_obj_get(op, "kind"))) &&
          in->profile != LV4_INDEXED_SAFE_MUTEX) return 0;
      normal[bi] = LV4_LIVE;
    } else if (lv4_is(op, "kind", "script_arguments_new")) {
      if (fi || faulted || state[bi]) return 0;
      normal[bi] = LV4_LIVE;
    } else if (lv4_is(op, "kind", "array_new")) {
      /* A provider `new ArrayBox()` inside a birth unit (or ordinary
         function) issues a live handle lease; a following field store
         moves it into the object slot or a release discharges it. */
      if ((fi && !ordinary && !birth) || faulted || state[bi]) return 0;
      int local = lv4_local_value_array_origin(fn, (ptrdiff_t)bi, 0);
      if (birth && local) return 0;
      normal[bi] = local ? LV4_LOCAL_VALUE_ARRAY_LIVE : LV4_LIVE;
    } else if (lv4_is(op, "kind", "array_append")) {
      if (faulted || birth || !lv4_array_append_valid(in, fn, op, state, lv4_u(block, "id")))
        return 0;
      /* Copy/borrow only: both outcomes keep parent and input obligations. */
    } else if (lv4_is(op, "kind", "birth_call")) {
      yyjson_val* call = yyjson_obj_get(op, "call");
      yyjson_val* args = yyjson_obj_get(call, "args");
      uint32_t target = lv4_u(call, "target");
      /* A birth caller invokes its child's own birth unit on the in-flight
         handle; the lease survives the call for the field store below. */
      if ((fi && !ordinary && !birth) || faulted || !target || target >= in->index_count ||
          !lv4_is(in->index[target].function, "role", "birth_unit") ||
          !lv4_indexed_live(fn, lv4_u(call, "receiver"), LV4_HANDLE, state,
              in->index[target].receiver_object, 1)) return 0;
      for (size_t i = 0; i < yyjson_arr_size(args); i++) {
        yyjson_val* arg = yyjson_arr_get(args, i);
        hako_lv4_value* value = lv4_index_value(fn, lv4_u(arg, "value"));
        /* A dominated `new`-argument view spells "tagged": the value must
           be this caller's own borrowed kind/payload formal — the same
           proof the checked-compare lane owns — and the emitted kind==1
           branch discharges the i64 read at the call edge. */
        const char* arg_kind = yyjson_get_str(yyjson_obj_get(arg, "kind"));
        if (arg_kind && !strcmp(arg_kind, "borrowed_text")) {
          yyjson_val* param = yyjson_arr_get(yyjson_obj_get(in->index[target].function, "params"), i);
          if (!lv4_is(param, "representation", "borrowed_kind_payload_v1") ||
              !yyjson_is_true(yyjson_obj_get(param, "text_view")) ||
              !(lv4_is(yyjson_obj_get(arg, "operand"), "kind", "static_text") ||
                lv4_is(yyjson_obj_get(arg, "operand"), "kind", "owned_string") ||
                lv4_is(yyjson_obj_get(arg, "operand"), "kind", "borrowed_text")) ||
              !lv4_string_indexed_operand(fn, yyjson_obj_get(arg, "operand"), state)) return 0;
          continue;
        }
        if (arg_kind && !strcmp(arg_kind, "nullable_typed_object")) {
          if (value && value->kind == LV4_MIXED_OBJECT) {
            if (value->origin < 0 || (size_t)value->origin >= count ||
                normal[value->origin] != LV4_CONDITIONAL_OBJECT ||
                !lv4_mixed_birth_actual(in, fn, target, i, value, state, lv4_u(block, "id"))) return 0;
            normal[value->origin] = 0; /* Fault retains the original obligation. */
            continue;
          }
          if (!value || value->origin < 0 ||
              !lv4_indexed_live(fn, value->id, LV4_HANDLE, state, 0, 0) ||
              normal[value->origin] != LV4_LIVE ||
              !lv4_birth_actual_object(in, fn, target, i, value, 1)) return 0;
          normal[value->origin] = 0;
          continue;
        }
        if (arg_kind) {
          if (strcmp(arg_kind, "tagged") || !lv4_borrowed_tagged_formal(fn, value))
            return 0;
          continue;
        }
        /* arg kind is exact: 0 is the const_null producer (the same pin
           the ordinary borrowed lane owns), 1 is i64, 2 is bool, 3 is an
           owned handle moving into the callee's nullable pair formal —
           the move completes on the invoke's Normal edge, so Fault keeps
           the lease live for the caller's own unwind discharge. Anything
           else, including a missing field or a forged zero payload,
           rejects rather than defaulting. */
        uint32_t numeric_kind = lv4_u(arg, "kind");
        if (!value ||
            (numeric_kind == 0 &&
                !lv4_is(value->instruction, "op", "const_null")) ||
            (numeric_kind != 0 && numeric_kind != 1 && numeric_kind != 2 &&
                numeric_kind != 3) ||
            (numeric_kind == 1 && value->kind != LV4_I64) ||
            (numeric_kind == 2 && value->kind != LV4_BOOL) ||
            (numeric_kind == 3 &&
                (value->origin < 0 ||
                 !lv4_indexed_live(fn, value->id, LV4_HANDLE, state, 0, 0) ||
                 !lv4_birth_actual_object(in, fn, target, i, value, 0))) ||
            (numeric_kind == 0 && value->kind != LV4_HANDLE)) return 0;
        if (numeric_kind == 3) {
          if (normal[value->origin] != LV4_LIVE) return 0;
          normal[value->origin] = 0;
        }
      }
    } else if (lv4_is(op, "kind", "object_field_borrow")) {
      hako_lv4_value* base = lv4_index_value(fn, lv4_u(op, "base"));
      int guarded_map = base && base->kind == LV4_SLOT_BORROW && base->object_id_set &&
          base->object_id == lv4_u(op, "object_id") && lv4_map_slot_guarded(fn, base, lv4_u(block, "id")) &&
          lv4_slot_borrow_readable(in, fn, base, state, lv4_u(block, "id"));
      if (faulted || birth || !(lv4_birth_dynamic(in, op) || lv4_typed_field_read_admitted(in, fn, op, lv4_u(block, "id"))) || lv4_slot(in, op) < 0 ||
          !lv4_layout(in, lv4_u(op, "expected_object_id")) ||
          !(guarded_map || lv4_readable_object(in, fn, lv4_u(op, "base"), state, lv4_u(block, "id"), lv4_u(op, "object_id"), 1))) return 0;
      normal[bi] = LV4_LIVE;
    } else if (lv4_is(op, "kind", "field_get")) {
      if (faulted || birth || !lv4_received_field_readable(in, fn, op, state, lv4_u(block, "id"), use_position)) return 0;
      hako_lv4_value* view = lv4_index_value(fn, lv4_u(op, "base"));
      if (view && view->kind == LV4_SHARED_BORROW) normal[view->origin] = state[view->origin] = 0;
      /* The receiver's original nullable/conditional obligation is untouched.
         The I64 result is available exclusively on Normal. */
      normal[bi] = LV4_LIVE;
    } else if (lv4_is(op, "kind", "field_set")) {
      if (!birth && !lv4_direct_initialized(in, fn, lv4_index_value(fn, lv4_u(op, "base")), lv4_u(block, "id"))) return 0;
      hako_lv4_value* value = lv4_index_value(fn, lv4_u(op, "value"));
      hako_lv4_value* base = lv4_index_value(fn, lv4_u(op, "base"));
      yyjson_val* range = yyjson_obj_get(op, "exact_numeric_runtime_check");
      const int store_kind = hako_physical_dynamic_store_kind(op, NULL);
      if (store_kind == HAKO_DYN_STORE_TEXT_REPLACE) {
        if (birth || faulted || !value || value->kind != LV4_OWNED_STRING ||
            !lv4_birth_dynamic(in, op) || !lv4_is(range, "kind", "none") ||
            !lv4_received_field_readable(in, fn, op, state, lv4_u(block, "id"), use_position) ||
            !lv4_string_transfer_temporary(state, normal, count, value->origin)) return 0;
        /* Commit failure disposes the taken candidate inside the transaction.
           Commit success transfers it to the slot even if the old End faults. */
        state[value->origin] = 0;
      } else if (store_kind == HAKO_DYN_STORE_ARRAY_INIT || store_kind == HAKO_DYN_STORE_OBJECT_INIT) {
        /* The source-selected tag and residence travel separately. A
           nullable object formal initializes an exact Dynamic Object Home
           in Birth; Null remains a non-owning tag, and the caller transfers
           a non-null actual only when Birth returns Normal. */
        int nullable_object = lv4_is(op, "value_tag", "nullable_object") &&
            lv4_is(op, "residence", "object_home");
        if (lv4_is(op, "value_tag", "object") && lv4_is(op, "residence", "object_home")) {
          /* A live provider child moves into the Dynamic slot on Normal;
             Fault keeps it live for the existing Birth cleanup. */
          uint32_t child_object = lv4_u(op, "residence_object_id");
          if (!birth || faulted || !value || value->kind != LV4_HANDLE || value->origin < 0 ||
              !lv4_layout(in, child_object) || !lv4_birth_dynamic(in, op) ||
              !lv4_is(range, "kind", "none") ||
              !lv4_indexed_live(fn, value->id, LV4_HANDLE, state, child_object, 1) ||
              !lv4_birth_commit(in, fn, op, normal, bi, 0)) return 0;
          normal[value->origin] = 0;
        } else if (nullable_object) {
          yyjson_val* params = yyjson_obj_get(fn->function, "params");
          uint32_t child_object = lv4_u(op, "residence_object_id");
          int formal = 0;
          for (size_t pi = 0; pi < yyjson_arr_size(params); pi++) {
            yyjson_val* param = yyjson_arr_get(params, pi);
            if (lv4_u(param, "value") == lv4_u(op, "value") &&
                lv4_is(param, "representation", "nullable_kind_payload_v1")) formal++;
          }
          if (!birth || faulted || !value || value->origin != -3 || value->kind != LV4_HANDLE ||
              formal != 1 ||
              !lv4_layout(in, child_object) || !lv4_birth_dynamic(in, op) ||
              !lv4_is(range, "kind", "none") ||
              !lv4_birth_commit(in, fn, op, normal, bi, 0)) return 0;
        } else {
        /* An empty Array Home may move into a Dynamic slot on Normal from a
           root or ordinary function; Fault retains it for existing cleanup. */
        int root = lv4_is(fn->function, "role", "root_i64") ||
            lv4_is(fn->function, "role", "root_unit");
        hako_lv4_value* array_home = value ? lv4_owned_array_root(fn, value->id) : NULL;
        int array_value = value && lv4_birth_array_value(fn, value);
        int array_live = value && (lv4_owned_array_holder_live(fn, value->id, state) ||
            lv4_carrier_array_holder_live(fn, value->id, state));
        int base_live = base && lv4_indexed_live(fn, lv4_u(op, "base"), LV4_HANDLE, state, lv4_u(op, "object_id"), 1);
        int dynamic_slot = lv4_birth_dynamic(in, op);
        int tag_ok = lv4_is(op, "value_tag", "array") && lv4_is(op, "residence", "empty_array_home") && yyjson_is_null(yyjson_obj_get(op, "residence_object_id"));
        int range_ok = lv4_is(range, "kind", "none");
        if ((!ordinary && !root) || birth || faulted || !value || value->kind != LV4_HANDLE ||
            value->origin < 0 || !array_home || !array_value || !array_live || !base || !base_live ||
            !dynamic_slot || !tag_ok || !range_ok) return 0;
        /* The slot takes the Home only on Normal. Fault keeps the candidate
           live so the caller's existing cleanup still owns it. */
        normal[array_home->origin] = 0;
        }
      } else if (store_kind == HAKO_DYN_STORE_I64_INIT || store_kind == HAKO_DYN_STORE_MAP_INIT ||
          store_kind == HAKO_DYN_STORE_TEXT_INIT) {
        int text = store_kind == HAKO_DYN_STORE_TEXT_INIT;
        int map = store_kind == HAKO_DYN_STORE_MAP_INIT;
        if (!birth || faulted || !value || !lv4_birth_dynamic(in, op) ||
            !lv4_is(range, "kind", "none") || !lv4_birth_commit(in, fn, op, normal, bi, 0)) return 0;
        if (text) {
          if (value->kind != LV4_OWNED_STRING ||
              !lv4_string_transfer_temporary(state, normal, count, value->origin)) return 0;
        } else if (map) {
          if (in->profile != LV4_INDEXED_SAFE_MUTEX || value->kind != LV4_MAP || value->origin < 0 ||
              !lv4_indexed_live(fn, value->id, LV4_MAP, state, 0, 0)) return 0;
          yyjson_val* producer = lv4_map_operation(fn, (size_t)value->origin);
          /* This source provider is bare new MapBox(), immediately stored.
           * No borrowed entries or unproved contents escape into a field. */
          if (!lv4_is(producer, "kind", "map_new") ||
              lv4_u(lv4_term(yyjson_arr_get(blocks, (size_t)value->origin)), "normal") != lv4_u(block, "id") ||
              lv4_pred_count(fn, lv4_u(block, "id")) != 1) return 0;
          if (!lv4_map_support_allowed(fn, state, value->id, NULL, NULL, 1)) return 0;
          lv4_map_support_change(fn, normal, value->id, NULL);
          normal[value->origin] = 0; /* Fault still owns the in-flight candidate. */
        } else if (value->kind != LV4_I64) return 0;
      } else if (store_kind == HAKO_DYN_STORE_I64_REPLACE) {
        /* This source family carries signed I64 only, never tagged payloads or Homes. */
        if (birth || faulted || !value || value->kind != LV4_I64 ||
            !lv4_is(range, "kind", "none") || !base ||
            !lv4_readable_object(in, fn, base->id, state, lv4_u(block, "id"), lv4_u(op, "object_id"), 1)) return 0;
      } else {
      /* The source-owned usize write borrows original formals. Its scalar
         may already have the same checked entry Integer projection; this
         does not admit an arbitrary computed I64 or grant a base lease. */
      int borrowed_write = ordinary &&
          lv4_is(range, "kind", "dynamic_integer_range") &&
          lv4_is(range, "declared_type", "usize") &&
          lv4_borrowed_object_formal(fn, base, lv4_u(op, "object_id")) &&
          (lv4_borrowed_tagged_formal(fn, value) ||
           (value && value->kind == LV4_I64 && lv4_borrowed_formal_parameter(fn, value)));
      /* A birth caller installs provider `new` results and scalar formals
         into its borrowed receiver's fields: the base is the stamped
         receiver handle (origin -2, object-corroborated), the value an
         in-flight live lease or a scalar lane exactly as below. */
      if ((fi && !ordinary && !birth) || faulted || lv4_slot(in, op) < 0 || !value) return 0;
      if (value->kind == LV4_HANDLE) {
        /* A live handle stored into an owned field moves the lease into
           the object slot; a `field_residence_release` on the base
           discharges it later — the store consumes the lease here. */
        if (value->origin < 0 ||
            !lv4_indexed_live(fn, lv4_u(op, "value"), LV4_HANDLE, state,
                0, 0)) return 0;
        /* A metadata-reserved slot accepts only its declared tuple: an
           `owned_residences` (array) slot takes an exact `array_new`
           lease — an ordinary handle store never reissues the sealed
           residence. Scalar values never land in a reserved slot at all:
           the sealed residence is owned state, not i64 storage. */
        if (lv4_birth_reserved(in, op) &&
            (!lv4_birth_owned(in, op, 0) || !lv4_birth_array_value(fn, value))) return 0;
        if (birth && (!lv4_birth_array_value(fn, value) ||
            !lv4_birth_commit(in, fn, op, normal, bi, 0))) return 0;
        normal[value->origin] = state[value->origin] = 0;
      } else if ((value->kind != LV4_I64 && !((birth || borrowed_write) && value->kind == LV4_TAGGED)) ||
          lv4_birth_reserved(in, op)) return 0;
      if (!borrowed_write && !lv4_indexed_live(fn, lv4_u(op, "base"), LV4_HANDLE, state,
              lv4_u(op, "object_id"), 1)) return 0;
      }
    } else if (lv4_is(op, "kind", "field_residence_release")) {
      /* An owned field residence release discharges only the child slot.
         The base Home stays live until its own release consumes it, so
         the operand corroborates the exact object without ending it. */
      hako_lv4_value* base = lv4_index_value(fn, lv4_u(op, "base"));
      /* Owned bases retain their existing teardown. A borrowed Birth base
         additionally requires an exact Normal-committed slot marker. */
      if ((fi && !ordinary && !birth) || lv4_slot(in, op) < 0 || !base ||
          !lv4_indexed_live(fn, lv4_u(op, "base"), LV4_HANDLE, state,
              lv4_u(op, "object_id"), 1)) return 0;
      if (lv4_is(op, "transaction", "take_dynamic") && base->origin < 0 && !birth) return 0;
      if (!birth && lv4_direct_layout(in, lv4_u(op, "object_id")) &&
          !lv4_direct_initialized(in, fn, base, lv4_u(block, "id"))) return 0;
      if (base->origin < 0 && (!birth ||
          !lv4_birth_discharge(in, fn, op, state, normal, faulted, 0))) return 0;
    } else if (lv4_is(op, "kind", "object_field_set")) {
      /* A checked user-object field store moves the live child handle
         into the parent's slot. Normal owns the lease in the slot; Fault
         keeps it live so the discharge block's own `home_release` on the
         child still has a lease to consume. */
      hako_lv4_value* value = lv4_index_value(fn, lv4_u(op, "value"));
      /* Inside a birth unit the checked store moves the provider child
         into the borrowed receiver's slot: the base is the stamped
         receiver (origin -2 admitted by lv4_indexed_live), the child is
         still an in-flight live lease (origin >= 0). A nullable formal
         (origin -3) carries a possibly-Void payload instead: the slot
         stores the pair's payload — zero means the slot stays Void and
         no lease changes hands. */
      int nullable_formal = value && value->origin == -3;
      int nonlease = nullable_formal || (birth && lv4_birth_null_store(in, fn, op, value));
      if ((fi && !ordinary && !birth) || faulted || lv4_slot(in, op) < 0 || !value ||
          value->kind != LV4_HANDLE || (value->origin < 0 && !nonlease) ||
          !lv4_layout(in, lv4_u(op, "child_object_id")) ||
          (!nonlease &&
              !lv4_indexed_live(fn, value->id, LV4_HANDLE, state,
                  lv4_u(op, "child_object_id"), 1)) ||
          !lv4_indexed_live(fn, lv4_u(op, "base"), LV4_HANDLE, state,
              lv4_u(op, "object_id"), 1)) return 0;
      /* A metadata-reserved object slot stores only the canonical child:
         the exact `owned_object_residences` tuple plus borrowed typed-live
         provenance — the receiver or the same object's `new_box` root.
         The nullable formal's provenance is its sealed representation,
         not a live lease, so it names no typed-live source. */
      if (lv4_birth_reserved(in, op) &&
          (!lv4_birth_owned(in, op, 1) ||
           (!nonlease && !lv4_borrowed_typed_live(in, fn, value, state)))) return 0;
      if (lv4_direct_layout(in, lv4_u(op, "object_id")) &&
          (!birth || !lv4_birth_base(fn, op))) return 0;
      if (!nonlease && lv4_direct_layout(in, lv4_u(op, "object_id")) &&
          !lv4_direct_initialized(in, fn, value, lv4_u(block, "id"))) return 0;
      if (birth && !lv4_birth_commit(in, fn, op, normal, bi, 1)) return 0;
      if (!nonlease) normal[value->origin] = 0;
    } else if (lv4_is(op, "kind", "object_field_release")) {
      /* Same child-slot discharge as a field residence release, keyed on
         the canonical child object — the emitted helper owns the child's
         own teardown under the exact-child corroboration here. A birth
         caller's call-fault discharge on borrowed `me` consumes the exact
         source-owned slot marker; other callers keep owned-base teardown. */
      hako_lv4_value* base = lv4_index_value(fn, lv4_u(op, "base"));
      if ((fi && !ordinary && !birth) || lv4_slot(in, op) < 0 || !base ||
          (!birth && base->origin < 0) ||
          !lv4_layout(in, lv4_u(op, "child_object_id")) ||
          !lv4_indexed_live(fn, lv4_u(op, "base"), LV4_HANDLE, state,
              lv4_u(op, "object_id"), 1)) return 0;
      if (!birth && lv4_direct_layout(in, lv4_u(op, "object_id")) &&
          !lv4_direct_initialized(in, fn, base, lv4_u(block, "id"))) return 0;
      if (base->origin < 0 && (!birth ||
          !lv4_birth_discharge(in, fn, op, state, normal, faulted, 1))) return 0;
    } else if (lv4_is(op, "kind", "object_end_if_owned")) {
      hako_lv4_value* value = lv4_index_value(fn, lv4_u(op, "value"));
      if ((fi && !ordinary) || birth || !value ||
          !lv4_mixed_result_readable(in, fn, value, state, lv4_u(block, "id")) ||
          !lv4_mixed_owned_class(in, fn, value, lv4_u(op, "object_id")) ||
          !lv4_complete_end_body(in, op)) return 0;
      normal[value->origin] = state[value->origin] = 0; /* both cleanup exits */
    } else if (lv4_is(op, "kind", "home_release") || lv4_is(op, "kind", "home_release_if_live") ||
        lv4_is(op, "kind", "reclaim_unpublished")) {
      /* `home_release_if_live` releases a value that may carry the Void
         sentinel: the lease slot is consumed either way, but call results
         carry no object_id, so the checked release verifies liveness
         without the exact-object corroboration. */
      int nullable_release = lv4_is(op, "kind", "home_release_if_live");
      hako_lv4_value* value = lv4_index_value(fn, lv4_u(op, "value"));
      if (lv4_is(op, "kind", "reclaim_unpublished") &&
          lv4_owned_parameter_object(in, fn, lv4_value_alias_root(fn, value))) return 0;
      /* Only a live caller-owned acquisition may end. Birth formals and
         their Copies remain caller-owned until this Birth returns Normal. */
      if ((fi && !ordinary && !birth) || !value || value->origin < 0 ||
          !lv4_indexed_live(fn, lv4_u(op, "value"), LV4_HANDLE, state,
              lv4_u(op, "object_id"), !nullable_release)) return 0;
      if (lv4_is(op, "kind", "reclaim_unpublished") && lv4_direct_layout(in, lv4_u(op, "object_id")) &&
          (!faulted || !lv4_direct_reclaim_from_birth_fault(in, fn, value, lv4_u(op, "object_id"), lv4_u(block, "id")))) return 0;
      if (!lv4_is(op, "kind", "reclaim_unpublished") &&
          (!lv4_object_field_dependencies_released(in, fn, value, state, lv4_u(block, "id")) ||
           !lv4_complete_fields_discharged(in, fn, value, lv4_u(op, "object_id"), lv4_u(block, "id")))) return 0;
      normal[value->origin] = state[value->origin] = 0;
    } else if (lv4_is(op, "kind", "map_install_text") ||
        lv4_is(op, "kind", "map_install_empty_array") ||
        lv4_is(op, "kind", "map_install_borrowed_array") || lv4_is(op, "kind", NYRT_MAP_COUNTED_INSTALL_OPERATION_V1) ||
        lv4_is(op, "kind", "map_install_indexed") || lv4_is(op, "kind", "map_install_value")) {
      if ((fi && !ordinary) || faulted || state[bi] ||
          in->profile != LV4_INDEXED_SAFE_MUTEX ||
          !lv4_map_install_apply(fn, bi, block, op, state, normal)) return 0;
    } else if (lv4_is(op, "kind", NYRT_MAP_COUNTED_READ_OPERATION_V1)) {
      if ((fi && !ordinary) || faulted || state[bi] || !in->counted_map ||
          in->profile != LV4_INDEXED_SAFE_MUTEX ||
          !lv4_indexed_map_readable(fn, lv4_u(op, "map"), state)) return 0;
      normal[bi] = LV4_LIVE;
    } else if (lv4_is(op, "kind", "map_checked_get") || lv4_is(op, "kind", "map_array_length")) {
      hako_lv4_value* receiver = lv4_index_value(fn, lv4_u(op, "map"));
      int immediate_borrow = receiver && receiver->kind == LV4_SLOT_BORROW &&
          receiver->counted_map && !receiver->counted_nullable && lv4_is(op, "kind", "map_checked_get") &&
          lv4_slot_borrow_readable(in, fn, receiver, state, lv4_u(block, "id"));
      if ((fi && !ordinary) || faulted || state[bi] ||
          in->profile != LV4_INDEXED_SAFE_MUTEX ||
          !(immediate_borrow || lv4_map_array_readable(fn, op, state))) return 0;
      normal[bi] = LV4_LIVE;
    } else if (lv4_is(op, "kind", "map_array_index_map")) {
      /* ArrayIndex creates one borrowed view; the parent Map remains live. */
      if ((fi && !ordinary) || faulted || state[bi] ||
          in->profile != LV4_INDEXED_SAFE_MUTEX ||
          !lv4_map_array_readable(fn, op, state)) return 0;
      normal[bi] = LV4_LIVE;
    } else if (lv4_is(op, "kind", "map_get_text")) {
      /* Text lookup consumes the immediately-produced view on both Normal
         and Fault; TextView itself has no cleanup state or escape lane. */
      hako_lv4_value* view = lv4_index_value(fn, lv4_u(op, "map"));
      if ((fi && !ordinary) || faulted || state[bi] || !view ||
          view->kind != LV4_MAP_VIEW || view->origin < 0 ||
          state[view->origin] != LV4_LIVE ||
          !lv4_map_array_readable(fn, lv4_map_operation(fn, (size_t)view->origin), state)) return 0;
      normal[view->origin] = state[view->origin] = 0;
    } else if (lv4_is(op, "kind", "map_end") || lv4_is(op, "kind", "map_end_outcome")) {
      int map_end = lv4_is(op, "kind", "map_end");
      uint32_t id = lv4_u(op, map_end ? "map" : "outcome");
      hako_lv4_value* value = lv4_index_value(fn, id);
      /* Borrowed storage (-2) is never ended: only an owned live lease or
         outcome may reach this lane and index the state arrays. */
      if ((fi && !ordinary && !birth) || !value || value->origin < 0 ||
          !lv4_indexed_live(fn, id, map_end ? LV4_MAP : LV4_OUTCOME, state, 0, 0)) return 0;
      normal[value->origin] = state[value->origin] = 0;
      if (map_end) {
        lv4_map_support_change(fn, state, id, NULL);
        lv4_map_support_change(fn, normal, id, NULL);
        for (size_t i = 0; i < count; i++)
          if (state[i] == lv4_map_transfer(value->origin)) normal[i] = state[i] = 0;
      }
    } else return 0;
  } else if (lv4_is(term, "op", "branch")) {
    hako_lv4_value* condition = lv4_index_value(fn, lv4_u(term, "condition"));
    if (!condition || condition->kind != LV4_BOOL) return 0;
  } else if (!lv4_is(term, "op", "jump")) return 0;
  yyjson_val* edges = yyjson_obj_get(block, "edges");
  for (size_t ei = 0; ei < yyjson_arr_size(edges); ei++) {
    yyjson_val* edge = yyjson_arr_get(edges, ei);
    hako_lv4_block* next = lv4_index_block(fn, lv4_u(edge, "target"));
    yyjson_val* edge_args = yyjson_obj_get(edge, "args");
    /* An empty carriers_only edge transports nothing and is the same
       physical shape as a null args row. */
    if (!yyjson_is_null(edge_args)) {
      yyjson_val* values = yyjson_obj_get(edge_args, "values");
      if (!lv4_is(edge_args, "layout", "carriers_only") || !values ||
          !yyjson_is_arr(values) || yyjson_arr_size(values)) return 0;
    }
    if (!next) return 0;
    int edge_faulted = ei ? failed : faulted;
    hako_lv4_state* outgoing = ei ? state : normal;
    if (fn->has_dynamic_carriers && lv4_is(term, "op", "branch")) {
      hako_lv4_value* guarded = lv4_guarded_carrier_end(fn, term, NULL);
      if (guarded && guarded->carrier_flag != SIZE_MAX) {
        hako_lv4_state possible = outgoing[guarded->origin];
        if (possible != LV4_DYNAMIC_CARRIER_LIVE && possible != LV4_DYNAMIC_CARRIER_BORROWED &&
            possible != LV4_DYNAMIC_CARRIER_JOINED) return 0;
        if (next->id == lv4_u(term, "then")) {
          if (possible == LV4_DYNAMIC_CARRIER_BORROWED) continue;
          outgoing[guarded->origin] = LV4_DYNAMIC_CARRIER_LIVE;
        } else {
          if (possible == LV4_DYNAMIC_CARRIER_LIVE) continue;
          outgoing[guarded->origin] = 0;
        }
      }
    }
    hako_lv4_state* projected = normal + stride;
    if (fn->has_text_carriers || fn->has_counted || fn->has_dynamic_carriers || (birth && edge_faulted)) {
      memcpy(projected, outgoing, stride * sizeof(*projected));
      if (fn->has_dynamic_carriers &&
          !lv4_dynamic_carrier_edge(fn, lv4_u(block, "id"), next->block, outgoing, projected)) return 0;
      if (fn->has_text_carriers && !lv4_text_edge(fn, lv4_u(block, "id"), next->block, outgoing, projected)) return 0;
      if (fn->has_counted) {
        work->counted_error = lv4_counted_edge(fn, lv4_u(block, "id"), next->block, outgoing, projected);
        if (work->counted_error) return 0;
      }
      outgoing = projected;
    }
    if (birth && edge_faulted) {
      if (!lv4_birth_drop_provided(in, fn, projected)) return 0;
      outgoing = projected;
    }
    if (!lv4_indexed_deliver(work, next->ordinal, outgoing, count, edge_faulted)) {
      if (fn->has_counted) work->counted_error = "counted-join-disagrees";
      return 0;
    }
  }
  return 1;
}
