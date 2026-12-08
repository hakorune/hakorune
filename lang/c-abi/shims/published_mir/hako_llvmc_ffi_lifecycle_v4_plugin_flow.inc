/* A plugin handle is a separate lease on the birth's exact Normal result. */
static int lv4_plugin_step(const hako_lv4_input* in, hako_lv4_function_index* fn,
    yyjson_val* operation, size_t block, int faulted,
    hako_lv4_state* state, hako_lv4_state* normal) {
  uint32_t role = lv4_u(operation, "role");
  if (faulted && role != HAKO_PLUGIN_RELEASE) return 0;
  if (role != HAKO_PLUGIN_BIRTH) {
    uint32_t id = lv4_u(operation, "receiver");
    if (!lv4_indexed_live(fn, id, LV4_PLUGIN_HANDLE, state, 0, 0)) return 0;
    hako_lv4_value* value = lv4_index_value(fn, id);
    yyjson_val* producer = yyjson_arr_get(hako_physical_blocks(fn->function), (size_t)value->origin);
    yyjson_val* acquisition = yyjson_obj_get(lv4_term(producer), "operation");
    if (!lv4_is(acquisition, "kind", "plugin_invoke") ||
        lv4_u(acquisition, "role") != HAKO_PLUGIN_BIRTH ||
        !hako_physical_same_plugin_box(hako_physical_plugin_row(in->root, operation),
            hako_physical_plugin_row(in->root, acquisition))) return 0;
    if (role == HAKO_PLUGIN_RELEASE) {
      state[value->origin] = normal[value->origin] = 0;
      return 1;
    }
  }
  if (state[block]) return 0;
  normal[block] = LV4_LIVE;
  return 1;
}
