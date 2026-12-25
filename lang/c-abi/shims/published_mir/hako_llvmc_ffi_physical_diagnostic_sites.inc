/* Physical diagnostic-site admission; included by the sole v2 parser. */
/* This checks wire identities, not source semantics or runtime reachability. */

static int hako_physical_checked_sites_unique(yyjson_val* functions, uint64_t process_result_site) {
  uint64_t* sites = NULL;
  size_t count = 0, capacity = 0, fi, bi, ri;
  for (fi = 0; functions && fi < yyjson_arr_size(functions); fi++) {
    yyjson_val* blocks = hako_physical_blocks(yyjson_arr_get(functions, fi));
    yyjson_arr_iter block_iter = yyjson_arr_iter_with(blocks);
    for (bi = 0; blocks && yyjson_arr_iter_has_next(&block_iter); bi++) {
      yyjson_val* block = yyjson_arr_iter_next(&block_iter);
      yyjson_val* rows = yyjson_obj_get(block, "instructions");
      yyjson_val* term = yyjson_obj_get(block, "terminator");
      for (ri = 0; ri <= yyjson_arr_size(rows); ri++) {
        yyjson_val* row = ri == yyjson_arr_size(rows) ? term : yyjson_arr_get(rows, ri);
        yyjson_val* instruction = yyjson_obj_get(row, "instruction");
        yyjson_val* operation;
        const char* kind;
        uint64_t site;
        size_t i;
        if (hako_physical_string(yyjson_obj_get(instruction, "op"), "return")) {
          yyjson_val* checked = yyjson_obj_get(instruction, "contract_site");
          if (!checked) continue;
          if (!hako_physical_u64(checked, &site) || site <= process_result_site) { free(sites); return 0; }
        } else if (hako_physical_string(yyjson_obj_get(instruction, "op"), "field_set")) {
          /* A routed bare FieldSet row is a checked store and carries its
             site on the instruction itself, like the invoke form. */
          if (!hako_physical_u64(yyjson_obj_get(instruction, "site"), &site)) { free(sites); return 0; }
        } else {
        if (!hako_physical_string(yyjson_obj_get(instruction, "op"), "invoke")) continue;
        operation = yyjson_obj_get(instruction, "operation");
        kind = yyjson_get_str(yyjson_obj_get(operation, "kind"));
        if (!kind || (strcmp(kind, "plugin_invoke") && strcmp(kind, "new_box") && strcmp(kind, "field_set") &&
            strcmp(kind, "object_field_set") &&
            strcmp(kind, "field_residence_release") && strcmp(kind, "object_field_release") &&
            strcmp(kind, "home_release") && strcmp(kind, "home_release_if_live") &&
            strcmp(kind, "reclaim_unpublished") && strcmp(kind, "dynamic_borrowed_integer") &&
            strcmp(kind, "dynamic_materialize_borrowed") &&
            strcmp(kind, "array_new") && strcmp(kind, "array_claim") && strcmp(kind, "array_append") && strcmp(kind, "array_indexed_write") && !hako_physical_map_kind(kind) &&
            !hako_physical_string_kind(kind) && !hako_physical_counted_kind(kind))) continue;
        if (!hako_physical_u64(yyjson_obj_get(operation, "site"), &site)) { free(sites); return 0; }
        }
        if (site == process_result_site) { free(sites); return 0; }
        for (i = 0; i < count; i++) if (sites[i] == site) { free(sites); return 0; }
        if (count == capacity) {
          size_t next = capacity ? capacity * 2u : 8u;
          uint64_t* grown = realloc(sites, next * sizeof(*sites));
          if (!grown) { free(sites); return 0; }
          sites = grown; capacity = next;
        }
        sites[count++] = site;
      }
    }
  }
  free(sites);
  /* An empty checked set is valid; the required process site remains separate. */
  return 1;
}

static int hako_physical_validate_return_contracts(yyjson_val* functions, yyjson_val* contracts) {
  static const char* const contract_keys[] = {
    "function", "contract_id", "declared_type", "runtime_check", "proof_elision",
    "target_bits", "min", "max", "exits"
  };
  static const char* const exit_keys[] = {"block", "instruction", "value", "source", "site"};
  size_t pos = 0;
  if (contracts && (!yyjson_is_arr(contracts) || !yyjson_arr_size(contracts))) return 0;
  for (size_t fi = 0; fi < yyjson_arr_size(functions); fi++) {
    yyjson_val* function = yyjson_arr_get(functions, fi);
    yyjson_val* declared_result = yyjson_obj_get(function, "declared_result_type");
    yyjson_val* row = contracts ? yyjson_arr_get(contracts, pos) : NULL;
    yyjson_val* exits = NULL;
    size_t exit_pos = 0;
    uint32_t ordinal;
    if (row && hako_physical_u32(yyjson_obj_get(row, "function"), &ordinal) && ordinal == fi) {
      uint32_t bits, min;
      uint64_t max;
      /* Check the target/carrier intersection on this host; the Rust
         numeric owner supplies the bounds emitted into comparisons. */
      const uint64_t carrier_max = UINTPTR_MAX < INT64_MAX ? UINTPTR_MAX : INT64_MAX;
      yyjson_val* role = yyjson_obj_get(function, "role");
      if (!hako_physical_exact_keys(row, contract_keys, 9) ||
          (!hako_physical_string(role, "ordinary_i64") && !hako_physical_string(role, "root_i64")) ||
          !hako_physical_string(yyjson_obj_get(row, "contract_id"), "return-exit:usize") ||
          !hako_physical_string(declared_result, "usize") ||
          !hako_physical_string(yyjson_obj_get(row, "declared_type"), "usize") ||
          !yyjson_is_true(yyjson_obj_get(row, "runtime_check")) ||
          !yyjson_is_false(yyjson_obj_get(row, "proof_elision")) ||
          !hako_physical_u32(yyjson_obj_get(row, "target_bits"), &bits) ||
          bits != sizeof(uintptr_t) * 8u ||
          !hako_physical_u32(yyjson_obj_get(row, "min"), &min) || min != 0 ||
          !hako_physical_u64(yyjson_obj_get(row, "max"), &max) || max != carrier_max ||
          !(exits = yyjson_obj_get(row, "exits")) ||
          !yyjson_is_arr(exits) || !yyjson_arr_size(exits)) return 0;
      pos++;
    } else if (declared_result) {
      /* The declaration survives even if both the table and sites were removed. */
      return 0;
    }
    yyjson_val* blocks = hako_physical_blocks(function);
    yyjson_arr_iter block_iter = yyjson_arr_iter_with(blocks);
    for (size_t bi = 0; yyjson_arr_iter_has_next(&block_iter); bi++) {
      yyjson_val* block = yyjson_arr_iter_next(&block_iter);
      yyjson_val* terminal = yyjson_obj_get(block, "terminator");
      yyjson_val* instruction = yyjson_obj_get(terminal, "instruction");
      yyjson_val* checked = yyjson_obj_get(instruction, "contract_site");
      if (!hako_physical_string(yyjson_obj_get(instruction, "op"), "return")) continue;
      if (!exits) {
        if (checked) return 0;
        continue;
      }
      yyjson_val* exit = yyjson_arr_get(exits, exit_pos);
      yyjson_val* source = yyjson_obj_get(exit, "source");
      uint32_t bid, index, value;
      uint64_t site, recorded;
      if (!hako_physical_exact_keys(exit, exit_keys, 5) ||
          !hako_physical_u32(yyjson_obj_get(exit, "block"), &bid) ||
          !hako_physical_u32(yyjson_obj_get(exit, "instruction"), &index) ||
          !hako_physical_u32(yyjson_obj_get(exit, "value"), &value) ||
          bid != yyjson_get_uint(yyjson_obj_get(block, "id")) ||
          index != yyjson_get_uint(yyjson_obj_get(terminal, "index")) ||
          value != yyjson_get_uint(yyjson_obj_get(instruction, "value")) ||
          !hako_physical_u64(checked, &site) ||
          !hako_physical_u64(yyjson_obj_get(exit, "site"), &recorded) || site != recorded ||
          !yyjson_is_str(source) || yyjson_get_len(source) < 3) return 0;
      for (size_t prior = 0; prior < exit_pos; prior++) {
        yyjson_val* seen = yyjson_obj_get(yyjson_arr_get(exits, prior), "source");
        if (hako_physical_string(seen, yyjson_get_str(source))) return 0;
      }
      exit_pos++;
    }
    if (exits && exit_pos != yyjson_arr_size(exits)) return 0;
  }
  return !contracts || pos == yyjson_arr_size(contracts);
}
