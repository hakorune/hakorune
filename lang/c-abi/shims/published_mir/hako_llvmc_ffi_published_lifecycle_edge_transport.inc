/* Edge rows of one physical block: their arguments and agreement with the terminator. */
static int hako_physical_edge_args(yyjson_val* value) {
  static const char* const keys[] = {"layout", "values"};
  const char* layout;
  if (yyjson_is_null(value)) return 1;
  if (!hako_physical_exact_keys(value, keys, 2)) return 0;
  layout = yyjson_get_str(yyjson_obj_get(value, "layout"));
  return layout && (strcmp(layout, "carriers_only") == 0 ||
      strcmp(layout, "expr_result_plus_carriers") == 0) &&
      hako_physical_array_u32(yyjson_obj_get(value, "values"));
}

static int hako_physical_edge_args_equal(yyjson_val* left, yyjson_val* right) {
  yyjson_val *left_values, *right_values;
  size_t i;
  if (yyjson_is_null(left) || yyjson_is_null(right)) return yyjson_is_null(left) && yyjson_is_null(right);
  if (!hako_physical_edge_args(left) || !hako_physical_edge_args(right) ||
      !hako_physical_string(yyjson_obj_get(left, "layout"), yyjson_get_str(yyjson_obj_get(right, "layout")))) return 0;
  left_values = yyjson_obj_get(left, "values"); right_values = yyjson_obj_get(right, "values");
  if (yyjson_arr_size(left_values) != yyjson_arr_size(right_values)) return 0;
  for (i = 0; i < yyjson_arr_size(left_values); i++)
    if (yyjson_get_uint(yyjson_arr_get(left_values, i)) != yyjson_get_uint(yyjson_arr_get(right_values, i))) return 0;
  return 1;
}

static int hako_physical_validate_edges(yyjson_val* function, yyjson_val* edges) {
  static const char* const keys[] = {"target", "args"};
  size_t i;
  for (i = 0; edges && i < yyjson_arr_size(edges); i++) {
    yyjson_val* edge = yyjson_arr_get(edges, i); uint32_t target;
    if (!hako_physical_exact_keys(edge, keys, 2) ||
        !hako_physical_u32(yyjson_obj_get(edge, "target"), &target) ||
        !hako_physical_has_block(function, target) ||
        !hako_physical_edge_args(yyjson_obj_get(edge, "args"))) return 0;
  }
  return 1;
}

static int hako_physical_validate_terminal_edges(yyjson_val* terminal, yyjson_val* edges) {
  yyjson_val* instruction = terminal ? yyjson_obj_get(terminal, "instruction") : NULL;
  const char* op = instruction ? yyjson_get_str(yyjson_obj_get(instruction, "op")) : NULL;
  uint32_t target;
  if (!op) return 0;
  if (!strcmp(op, "return") || !strcmp(op, "return_fault")) return yyjson_arr_size(edges) == 0;
  if (!strcmp(op, "jump")) {
    yyjson_val* edge;
    return yyjson_arr_size(edges) == 1 && (edge = yyjson_arr_get(edges, 0)) &&
      hako_physical_u32(yyjson_obj_get(instruction, "target"), &target) &&
      hako_physical_u32(yyjson_obj_get(edge, "target"), NULL) &&
      yyjson_get_uint(yyjson_obj_get(edge, "target")) == target &&
      hako_physical_edge_args_equal(yyjson_obj_get(instruction, "args"), yyjson_obj_get(edge, "args"));
  }
  if (!strcmp(op, "branch")) {
    yyjson_val *then_edge, *else_edge;
    return yyjson_arr_size(edges) == 2 && (then_edge = yyjson_arr_get(edges, 0)) && (else_edge = yyjson_arr_get(edges, 1)) &&
      hako_physical_u32(yyjson_obj_get(instruction, "then"), &target) && yyjson_get_uint(yyjson_obj_get(then_edge, "target")) == target &&
      hako_physical_u32(yyjson_obj_get(instruction, "else"), &target) && yyjson_get_uint(yyjson_obj_get(else_edge, "target")) == target &&
      hako_physical_edge_args_equal(yyjson_obj_get(instruction, "then_args"), yyjson_obj_get(then_edge, "args")) &&
      hako_physical_edge_args_equal(yyjson_obj_get(instruction, "else_args"), yyjson_obj_get(else_edge, "args"));
  }
  if (!strcmp(op, "invoke")) {
    yyjson_val *normal_edge, *fault_edge;
    return yyjson_arr_size(edges) == 2 && (normal_edge = yyjson_arr_get(edges, 0)) && (fault_edge = yyjson_arr_get(edges, 1)) &&
      hako_physical_u32(yyjson_obj_get(instruction, "normal"), &target) && yyjson_get_uint(yyjson_obj_get(normal_edge, "target")) == target &&
      hako_physical_u32(yyjson_obj_get(instruction, "fault"), &target) && yyjson_get_uint(yyjson_obj_get(fault_edge, "target")) == target &&
      yyjson_is_null(yyjson_obj_get(normal_edge, "args")) && yyjson_is_null(yyjson_obj_get(fault_edge, "args"));
  }
  return 0;
}
