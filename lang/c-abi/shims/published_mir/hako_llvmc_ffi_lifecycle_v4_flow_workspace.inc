/* One function owns all indexed flow storage. No semantic ledger or cache. */
typedef struct {
  hako_lv4_state *states, *scratch;
  const char* counted_error;
  signed char* faults;
  unsigned char* queued;
  size_t *queue, head, tail, count, stride, pending, entry;
} hako_lv4_worklist;

static void lv4_work_close(hako_lv4_worklist* work) {
  free(work->states); free(work->scratch); free(work->faults); free(work->queue); free(work->queued);
  memset(work, 0, sizeof(*work));
}

static int lv4_work_open(hako_lv4_worklist* work, size_t count, size_t stride, size_t entry) {
  if (!count || entry >= count || !stride || count > SIZE_MAX / stride || stride > SIZE_MAX / 3) return 0;
  work->states = lv4_checked_calloc(count * stride, sizeof(*work->states));
  work->scratch = lv4_checked_calloc(stride * 3, sizeof(*work->scratch));
  work->faults = lv4_checked_calloc(count, sizeof(*work->faults));
  work->queue = lv4_checked_calloc(count, sizeof(*work->queue));
  work->queued = lv4_checked_calloc(count, sizeof(*work->queued));
  if (!work->queued || !work->states || !work->scratch || !work->faults || !work->queue) {
    lv4_work_close(work); return 0;
  }
  work->count = count; work->stride = stride; work->entry = entry;
  memset(work->faults, -1, count * sizeof(*work->faults));
  work->faults[entry] = 0;
  work->queue[work->tail++] = entry; work->tail %= count;
  work->queued[entry] = 1; work->pending = 1;
  return 1;
}

static int lv4_work_enqueue(hako_lv4_worklist* work, size_t target) {
  if (work->queued[target]) return 1;
  if (work->pending >= work->count) return 0;
  work->queue[work->tail] = target; work->tail = (work->tail + 1) % work->count;
  work->queued[target] = 1; work->pending++;
  return 1;
}

/* Consume each source once against the edge snapshot, then install the
 * destinations in parallel. A back edge can move a slot to itself. */
static const char* lv4_counted_edge(hako_lv4_function_index* fn, uint32_t predecessor,
    yyjson_val* target, const hako_lv4_state* before, hako_lv4_state* after) {
  yyjson_val* rows = yyjson_obj_get(target, "instructions");
  size_t phi_count = 0;
  for (; phi_count < yyjson_arr_size(rows); phi_count++) {
    yyjson_val* ins = yyjson_obj_get(yyjson_arr_get(rows, phi_count), "instruction");
    if (!lv4_is(ins, "op", "phi")) break;
    hako_lv4_value* dest = lv4_index_value(fn, lv4_u(ins, "dst"));
    if (!dest || dest->kind != LV4_COUNTED) continue;
    hako_lv4_value* from = lv4_indexed_phi_input(fn, ins, predecessor);
    if (!lv4_counted_class(from, dest->object_id, dest->counted_nullable, dest->counted_target) ||
        before[from->origin] != LV4_LIVE) return "counted-slot-not-live";
    if (after[from->origin] != LV4_LIVE) return "counted-duplicate-phi-consume";
    after[from->origin] = 0;
  }
  for (size_t i = 0; i < phi_count; i++) {
    yyjson_val* ins = yyjson_obj_get(yyjson_arr_get(rows, i), "instruction");
    hako_lv4_value* dest = lv4_index_value(fn, lv4_u(ins, "dst"));
    if (!dest || dest->kind != LV4_COUNTED) continue;
    if (after[dest->origin]) return "counted-phi-overwrites-live-slot";
    after[dest->origin] = LV4_LIVE;
  }
  return NULL;
}

/* Snapshot validation, all clears, then all installs: parallel affine Phi
 * transfer, including swaps. Copies lend the SAME current obligation slot. */
static int lv4_text_edge(hako_lv4_function_index* fn, uint32_t predecessor,
    yyjson_val* target, const hako_lv4_state* before, hako_lv4_state* after) {
  yyjson_val* rows = yyjson_obj_get(target, "instructions");
  size_t count = lv4_state_count(fn);
  /* Static descriptors created on this edge share a position after the
   * current Homes. The order of Phi rows supplies no owning order. */
  hako_lv4_state static_position = lv4_string_domain_top(before, count, LV4_STRING_HOME_BASE, LV4_STRING_LIMIT) + 1;
  for (size_t i = 0; i < yyjson_arr_size(rows); i++) {
    yyjson_val* ins = yyjson_obj_get(yyjson_arr_get(rows, i), "instruction");
    if (!lv4_is(ins, "op", "phi")) break;
    hako_lv4_value* dest = lv4_index_value(fn, lv4_u(ins, "dst"));
    if (!dest || dest->kind != LV4_TEXT_OPERAND) continue;
    hako_lv4_value* input = lv4_indexed_phi_input(fn, ins, predecessor);
    if (!lv4_text_readable(fn, input, before)) return 0;
    int source = lv4_text_origin(fn, input), overwritten = !before[dest->origin];
    if (source >= 0 && ((size_t)source >= count || (before[source] & LV4_STRING_REPLACEMENT))) return 0;
    for (size_t j = 0; j < yyjson_arr_size(rows); j++) {
      yyjson_val* other = yyjson_obj_get(yyjson_arr_get(rows, j), "instruction");
      if (!lv4_is(other, "op", "phi")) break;
      hako_lv4_value* other_dest = lv4_index_value(fn, lv4_u(other, "dst"));
      if (!other_dest || other_dest->kind != LV4_TEXT_OPERAND) continue;
      int from = lv4_text_origin(fn, lv4_indexed_phi_input(fn, other, predecessor));
      if (j < i && source >= 0 && from == source) return 0;
      if (from == dest->origin) overwritten = 1;
    }
    if (!overwritten) return 0;
  }
  for (size_t i = 0; i < yyjson_arr_size(rows); i++) {
    yyjson_val* ins = yyjson_obj_get(yyjson_arr_get(rows, i), "instruction");
    if (!lv4_is(ins, "op", "phi")) break;
    hako_lv4_value* dest = lv4_index_value(fn, lv4_u(ins, "dst"));
    if (!dest || dest->kind != LV4_TEXT_OPERAND) continue;
    int source = lv4_text_origin(fn, lv4_indexed_phi_input(fn, ins, predecessor));
    if (source >= 0) after[source] = 0;
  }
  for (size_t i = 0; i < yyjson_arr_size(rows); i++) {
    yyjson_val* ins = yyjson_obj_get(yyjson_arr_get(rows, i), "instruction");
    if (!lv4_is(ins, "op", "phi")) break;
    hako_lv4_value* dest = lv4_index_value(fn, lv4_u(ins, "dst"));
    if (!dest || dest->kind != LV4_TEXT_OPERAND) continue;
    int source = lv4_text_origin(fn, lv4_indexed_phi_input(fn, ins, predecessor));
    hako_lv4_state state;
    if (source < 0) {
      if (static_position >= LV4_STRING_LIMIT) return 0;
      state = static_position | LV4_STRING_STATIC;
    } else {
      state = before[source];
      if (lv4_string_rank(state) <= LV4_STRING_HOME_BASE || lv4_string_rank(state) >= LV4_STRING_LIMIT) return 0;
      if (!(state & LV4_STRING_POSSIBLE)) state |= LV4_STRING_OWNED;
    }
    after[dest->origin] = state;
  }
  return 1;
}

/* Return one for a reachable lane, zero for a disproved lane, or minus one
 * when the incoming state cannot justify the guarded End. */
static int lv4_dynamic_carrier_guard_lane(hako_lv4_function_index* fn, yyjson_val* term,
    uint32_t target, hako_lv4_state* outgoing) {
  if (!fn->has_dynamic_carriers || !lv4_is(term, "op", "branch")) return 1;
  hako_lv4_value* guarded = lv4_guarded_carrier_end(fn, term, NULL);
  if (!guarded || guarded->carrier_flag == SIZE_MAX) return 1;
  hako_lv4_state possible = outgoing[guarded->origin];
  if (possible != LV4_DYNAMIC_CARRIER_LIVE && possible != LV4_DYNAMIC_CARRIER_BORROWED &&
      possible != LV4_DYNAMIC_CARRIER_JOINED) return -1;
  if (target == lv4_u(term, "then")) {
    if (possible == LV4_DYNAMIC_CARRIER_BORROWED) return 0;
    outgoing[guarded->origin] = LV4_DYNAMIC_CARRIER_LIVE;
  } else {
    if (possible == LV4_DYNAMIC_CARRIER_LIVE) return 0;
    outgoing[guarded->origin] = 0;
  }
  return 1;
}

static int lv4_nested_carrier_loans_live(const hako_lv4_function_index* fn,
    const hako_lv4_state* state) {
  if (!fn->has_nested_carrier_loans) return 1;
  for (size_t i = 0; i < fn->value_count; i++) {
    const hako_lv4_value* borrower = &fn->values[i];
    if (borrower->origin >= 0 && borrower->carrier_support != SIZE_MAX &&
        fn->values[borrower->carrier_support].carrier_flag != SIZE_MAX &&
        (state[borrower->origin] & LV4_DYNAMIC_CARRIER_BORROWED) &&
        !lv4_dynamic_carrier_live(fn, borrower, state)) return 0;
  }
  return 1;
}

/* Read a snapshot, consume each moved obligation once, then install the
 * Phi destinations. A borrowed input leaves its exact supporting Home live. */
static int lv4_dynamic_carrier_edge(hako_lv4_function_index* fn, uint32_t predecessor,
    yyjson_val* target, const hako_lv4_state* before, hako_lv4_state* after) {
  yyjson_val* rows = yyjson_obj_get(target, "instructions");
  for (int install = 0; install <= 1; install++) {
    for (size_t i = 0; i < yyjson_arr_size(rows); i++) {
      yyjson_val* phi = yyjson_obj_get(yyjson_arr_get(rows, i), "instruction");
      if (!lv4_is(phi, "op", "phi")) break;
      hako_lv4_value* dest = lv4_index_value(fn, lv4_u(phi, "dst"));
      if (!dest || dest->kind != LV4_DYNAMIC_CARRIER || dest->carrier_alias != SIZE_MAX) continue;
      hako_lv4_value* from = lv4_carrier_phi_input(fn, dest, predecessor);
      hako_lv4_value* flag = lv4_carrier_phi_input(fn, &fn->values[dest->carrier_flag], predecessor);
      if (!from || !flag || !lv4_dynamic_carrier_live(fn, from, before)) return 0;
      int loan = lv4_carrier_flag_loans(flag);
      hako_lv4_state mode = loan ? LV4_DYNAMIC_CARRIER_BORROWED : before[from->origin];
      if (install) {
        if (after[dest->origin] ||
            ((mode & LV4_DYNAMIC_CARRIER_BORROWED) &&
             (dest->carrier_support >= fn->value_count ||
              !lv4_dynamic_carrier_live(fn, &fn->values[dest->carrier_support], after)))) return 0;
        after[dest->origin] = mode;
      } else if (!loan) {
        if (!after[from->origin]) return 0;
        after[from->origin] = 0;
      }
    }
    // Check surviving loans before a reused Phi slot can acquire a new token.
    if (!lv4_nested_carrier_loans_live(fn, after)) return 0;
  }
  return 1;
}

/* A join of the same sole live Home at two acquisition ranks (a replacement
 * End that succeeded versus faulted) orders nothing: no other rank exists. */
static int lv4_sole_home_rank_join(const hako_lv4_state* saved, const hako_lv4_state* state,
    size_t count, size_t slot) {
  if (slot >= count) return 0;
  hako_lv4_state a = lv4_string_rank(saved[slot]), b = lv4_string_rank(state[slot]);
  if (a <= LV4_STRING_HOME_BASE || a >= LV4_STRING_LIMIT || b <= LV4_STRING_HOME_BASE || b >= LV4_STRING_LIMIT ||
      (saved[slot] ^ a) != (state[slot] ^ b)) return 0;
  for (size_t j = 0; j < count; j++) {
    hako_lv4_state other = lv4_string_rank(saved[j]);
    if (j == slot) continue;
    if (saved[j] != state[j] || (other > LV4_STRING_RANK_BASE && other < LV4_STRING_LIMIT)) return 0;
  }
  return 1;
}

/* Every concrete lane has at most one owner at each rank. The edge
 * transfer is affine and joins preserve the rank on every owning lane,
 * so alternative descriptors at the same rank never own simultaneously. */
static int lv4_join_text_home(hako_lv4_state left, hako_lv4_state right,
    hako_lv4_state* joined) {
  hako_lv4_state flags = LV4_STRING_REPLACEMENT | LV4_STRING_RETURN | LV4_STRING_CALL_HELD;
  if (!(left & LV4_STRING_POSSIBLE) || !(right & LV4_STRING_POSSIBLE) || ((left ^ right) & flags))
    return 0;
  hako_lv4_state a = lv4_string_owned_rank(left), b = lv4_string_owned_rank(right);
  hako_lv4_state x = lv4_string_static_position(left), y = lv4_string_static_position(right);
  if ((a && b && a != b) || (x && y && x != y)) return 0;
  hako_lv4_state owned = a ? a : b, position = x ? x : y;
  *joined = (left & flags) | ((left | right) & LV4_STRING_POSSIBLE) | (owned ? owned : position);
  if (owned && position && position != owned) {
    hako_lv4_state offset = position - LV4_STRING_HOME_BASE;
    if (offset >= LV4_STRING_STATIC_POSITION_LIMIT) return 0;
    *joined |= offset << LV4_STRING_STATIC_POSITION_SHIFT;
  }
  return 1;
}

static int lv4_indexed_deliver(hako_lv4_worklist* work, size_t target,
    const hako_lv4_state* state, size_t leases, int faulted) {
  if (target >= work->count || target == work->entry) return 0;
  hako_lv4_state* saved = work->states + target * work->stride;
  if (work->faults[target] >= 0) {
    if (work->faults[target] != faulted) return 0;
    int changed = 0;
    for (size_t i = 0; i < work->stride; i++) {
      if (saved[i] == state[i]) continue;
      if (i >= leases) {
        hako_lv4_state joined = saved[i] | state[i];
        changed |= joined != saved[i]; saved[i] = joined;
        continue;
      }
      if ((saved[i] == LV4_MAP_VIEW_EXPIRED && state[i] == LV4_LIVE) ||
          (state[i] == LV4_MAP_VIEW_EXPIRED && saved[i] == LV4_LIVE)) {
        changed |= saved[i] != LV4_MAP_VIEW_EXPIRED; saved[i] = LV4_MAP_VIEW_EXPIRED;
        continue;
      }
      if (i >= work->count &&
          ((saved[i] == LV4_DYNAMIC_CARRIER_LIVE || saved[i] == LV4_DYNAMIC_CARRIER_BORROWED ||
            saved[i] == LV4_DYNAMIC_CARRIER_JOINED) &&
           (state[i] == LV4_DYNAMIC_CARRIER_LIVE || state[i] == LV4_DYNAMIC_CARRIER_BORROWED ||
            state[i] == LV4_DYNAMIC_CARRIER_JOINED))) {
        hako_lv4_state joined = saved[i] | state[i];
        changed |= joined != saved[i]; saved[i] = joined;
        continue;
      }
      if (lv4_sole_home_rank_join(saved, state, work->count, i)) continue;
      hako_lv4_state joined;
      if (i < work->count || !lv4_join_text_home(saved[i], state[i], &joined)) return 0;
      changed |= joined != saved[i]; saved[i] = joined;
    }
    return !changed || lv4_work_enqueue(work, target);
  }
  memcpy(saved, state, work->stride * sizeof(*state));
  work->faults[target] = (signed char)faulted;
  return lv4_work_enqueue(work, target);
}
