      auto long long get_copy_alias_src(long long r){ for(size_t i=0;i<copy_alias_n;i++){ if(copy_alias[i].reg==r) return copy_alias[i].src; } return 0; }
      auto void set_copy_alias(long long r,long long src){ if(!r || !src) return; for(size_t i=0;i<copy_alias_n;i++){ if(copy_alias[i].reg==r){ copy_alias[i].src=src; return; } } if(copy_alias_n<ARR_LEN(copy_alias)){ copy_alias[copy_alias_n].reg=r; copy_alias[copy_alias_n].src=src; copy_alias_n++; } else { note_generic_capacity_overflow("generic_copy_alias_inventory_full"); } }
      auto long long resolve_copy_source_reg(long long r){
        long long cur = r;
        for(int depth=0; depth<64 && cur; depth++){
          long long next = get_copy_alias_src(cur);
          if(!next || next==cur) break;
          cur = next;
        }
        return cur ? cur : r;
      }
      auto int get_variant_binding(long long r, struct GenericPureVariantBinding* out) {
        long long base = resolve_copy_source_reg(r);
        for (size_t i = 0; i < variant_bindings_n; i++) {
          if (variant_bindings[i].reg == r || variant_bindings[i].reg == base) {
            if (out) *out = variant_bindings[i];
            return 1;
          }
        }
        return 0;
      }
      auto void set_variant_binding_with_enum(
          long long r,
          long long tag_const,
          long long tag_reg,
          long long payload_reg,
          int has_payload,
          const char* enum_name,
          int boxed_sum_plan_index) {
        if (!r) return;
        for (size_t i = 0; i < variant_bindings_n; i++) {
          if (variant_bindings[i].reg == r) {
            variant_bindings[i].tag_const = tag_const;
            variant_bindings[i].tag_reg = tag_reg;
            variant_bindings[i].payload_reg = payload_reg;
            variant_bindings[i].has_payload = has_payload;
            variant_bindings[i].enum_name = enum_name;
            variant_bindings[i].boxed_sum_plan_index = boxed_sum_plan_index;
            return;
          }
        }
        if (variant_bindings_n < ARR_LEN(variant_bindings)) {
          variant_bindings[variant_bindings_n].reg = r;
          variant_bindings[variant_bindings_n].tag_const = tag_const;
          variant_bindings[variant_bindings_n].tag_reg = tag_reg;
          variant_bindings[variant_bindings_n].payload_reg = payload_reg;
          variant_bindings[variant_bindings_n].has_payload = has_payload;
          variant_bindings[variant_bindings_n].enum_name = enum_name;
          variant_bindings[variant_bindings_n].boxed_sum_plan_index = boxed_sum_plan_index;
          variant_bindings_n++;
        } else {
          note_generic_capacity_overflow("generic_variant_binding_inventory_full");
        }
      }
      auto void set_variant_binding(
          long long r,
          long long tag_const,
          long long tag_reg,
          long long payload_reg,
          int has_payload) {
        set_variant_binding_with_enum(r, tag_const, tag_reg, payload_reg, has_payload, NULL, -1);
      }
      auto void set_type(long long r, int t) { for (size_t i=0;i<types_n;i++){ if (types[i].reg==r){ types[i].ty=t; return; } } if (types_n<ARR_LEN(types)){ types[types_n].reg=r; types[types_n].ty=t; types_n++; } else { note_generic_capacity_overflow("generic_type_inventory_full"); } }
      auto void remember_const(long long r, const long long* value) {
        enum GenericPureConstState state = value ? CONST_I64 : CONST_UNREADABLE;
        if (r > 0 && r < (long long)ARR_LEN(const_by_reg)) {
          if (value) const_by_reg[r] = *value;
          const_by_reg_state[r] = state;
        }
        for (size_t i = 0; i < consts_n; i++) {
          if (consts[i].reg == r) {
            if (value) consts[i].val = *value;
            consts[i].state = state;
            return;
          }
        }
        if (consts_n < ARR_LEN(consts)) {
          consts[consts_n].reg = r;
          if (value) consts[consts_n].val = *value;
          consts[consts_n++].state = state;
        } else {
          note_generic_capacity_overflow("generic_i64_const_inventory_full");
        }
      }
      auto void put_const(long long r, long long v) { remember_const(r, &v); }
      auto int read_legacy_integer_literal(yyjson_val* literal, long long* out) {
        if (yyjson_is_bool(literal)) *out = yyjson_get_bool(literal);
        else if (yyjson_is_int(literal)) *out = (long long)yyjson_get_sint(literal);
        else return 0;
        return 1;
      }
      auto int remember_legacy_integer_literal(long long r, yyjson_val* literal) {
        long long value;
        int readable = read_legacy_integer_literal(literal, &value);
        remember_const(r, readable ? &value : NULL);
        return readable;
      }
      auto yyjson_val* legacy_module_integer_literal(yyjson_val* ins) {
        yyjson_val* value = yyjson_obj_get(ins, "value");
        const char* type = value ? read_str(value, "type") : NULL;
        yyjson_val* literal = value ? yyjson_obj_get(value, "value") : NULL;
        if (!type) return NULL;
        if (!strcmp(type, "i64") && yyjson_is_num(literal)) return literal;
        return !invocation->static_v2.frame && yyjson_is_bool(literal) &&
            (!strcmp(type, "i1") || !strcmp(type, "i64")) ? literal : NULL;
      }
      auto int publish_variant_binding_from_instruction(yyjson_val* ins) {
        yyjson_val* row = ins ? yyjson_obj_get(ins, "variant_binding") : NULL;
        yyjson_val* has_payload_value = NULL;
        yyjson_val* copy_alias_value = NULL;
        yyjson_val* const_zero_value = NULL;
        yyjson_val* boxed_sum_plan_value = NULL;
        long long dst = 0;
        long long tag_const = 0;
        long long tag_reg = 0;
        long long payload_reg = 0;
        long long boxed_sum_plan_id = -1;
        int boxed_sum_plan_index = -1;
        int has_payload = 0;
        int copy_alias_payload = 0;
        int const_zero_result = 0;
        const char* enum_name = NULL;
        if (!(row && yyjson_is_obj(row))) return 0;
        dst = read_int(row, "dst");
        tag_const = read_int(row, "tag_const");
        tag_reg = read_int(row, "tag_reg");
        payload_reg = read_int(row, "payload_reg");
        enum_name = read_str(row, "enum_name");
        has_payload_value = yyjson_obj_get(row, "has_payload");
        copy_alias_value = yyjson_obj_get(row, "copy_alias_payload");
        const_zero_value = yyjson_obj_get(row, "const_zero_result");
        boxed_sum_plan_value = yyjson_obj_get(row, "boxed_sum_abi_plan_id");
        has_payload = has_payload_value && yyjson_is_bool(has_payload_value) &&
            yyjson_get_bool(has_payload_value);
        copy_alias_payload = copy_alias_value && yyjson_is_bool(copy_alias_value) &&
            yyjson_get_bool(copy_alias_value);
        const_zero_result = const_zero_value && yyjson_is_bool(const_zero_value) &&
            yyjson_get_bool(const_zero_value);
        if (!(dst && enum_name)) return 0;
        if (boxed_sum_plan_value && yyjson_is_num(boxed_sum_plan_value)) {
          boxed_sum_plan_id = (long long)yyjson_get_sint(boxed_sum_plan_value);
          if (!boxed_sum_abi_plan_index_from_plan_id(boxed_sum_plan_id, &boxed_sum_plan_index)) {
            note_generic_capacity_overflow("variant_binding_invalid_boxed_sum_plan");
            return 0;
          }
        }
        if (copy_alias_payload && payload_reg) {
          set_copy_alias(dst, resolve_copy_source_reg(payload_reg));
        }
        if (const_zero_result) {
          put_const(dst, 0);
        }
        set_variant_binding_with_enum(
            dst,
            tag_const,
            tag_reg,
            payload_reg ? resolve_copy_source_reg(payload_reg) : 0,
            has_payload,
            enum_name,
            boxed_sum_plan_index);
        set_type(dst, T_I64);
        return 1;
      }
      auto int all_phi_inputs_are_local_variants(struct PhiRec* pr) {
        if (!(pr && pr->in_n > 0)) return 0;
        for (int i = 0; i < pr->in_n; i++) {
          struct GenericPureVariantBinding binding;
          if (!get_variant_binding(pr->in[i].val_reg, &binding)) return 0;
        }
        return 1;
      }
      auto int get_scan_origin(long long r){
        for(size_t i=0;i<scan_origin_n;i++){ if(scan_origin[i].reg==r) return scan_origin[i].kind; }
        long long base = resolve_copy_source_reg(r);
        if(base!=r){ for(size_t i=0;i<scan_origin_n;i++){ if(scan_origin[i].reg==base) return scan_origin[i].kind; } }
        return ORG_NONE;
      }
      auto void set_scan_origin(long long r,int k){ for(size_t i=0;i<scan_origin_n;i++){ if(scan_origin[i].reg==r){ scan_origin[i].kind=k; return;} } if(scan_origin_n<ARR_LEN(scan_origin)){ scan_origin[scan_origin_n].reg=r; scan_origin[scan_origin_n].kind=k; scan_origin_n++; } else { note_generic_capacity_overflow("generic_scan_origin_inventory_full"); } }
      auto void promote_scan_origin_kind(int from, int to){ for(size_t i=0;i<scan_origin_n;i++){ if(scan_origin[i].kind==from) scan_origin[i].kind=to; } }
      auto int get_origin(long long r){
        for(size_t i=0;i<origin_n;i++){ if(origin[i].reg==r) return origin[i].kind; }
        long long base = resolve_copy_source_reg(r);
        if(base!=r){ for(size_t i=0;i<origin_n;i++){ if(origin[i].reg==base) return origin[i].kind; } }
        return ORG_NONE;
      }
      auto void set_origin(long long r,int k){ for(size_t i=0;i<origin_n;i++){ if(origin[i].reg==r){ origin[i].kind=k; return;} } if(origin_n<ARR_LEN(origin)){ origin[origin_n].reg=r; origin[origin_n].kind=k; origin_n++; } else { note_generic_capacity_overflow("generic_origin_inventory_full"); } }
      auto void promote_origin_kind(int from, int to){ for(size_t i=0;i<origin_n;i++){ if(origin[i].kind==from) origin[i].kind=to; } }
      auto void publish_plain_i64_value(long long r){
        if (!r) return;
        set_type(r, T_I64);
        set_origin(r, ORG_NONE);
        set_scan_origin(r, ORG_NONE);
      }
      auto int get_type(long long r) {
        for (size_t i=0;i<types_n;i++){ if (types[i].reg==r) return types[i].ty; }
        long long base = resolve_copy_source_reg(r);
        if (base != r) {
          for (size_t i=0;i<types_n;i++){ if (types[i].reg==base) return types[i].ty; }
        }
        return T_NONE;
      }
      auto enum GenericPureConstState const_state_at(long long r, long long* out) {
        if (r > 0 && r < (long long)ARR_LEN(const_by_reg)) {
          enum GenericPureConstState state = const_by_reg_state[r];
          if (state == CONST_I64 && out) *out = const_by_reg[r];
          return state;
        }
        for (size_t i = 0; i < consts_n; i++) {
          if (consts[i].reg == r) {
            if (consts[i].state == CONST_I64 && out) *out = consts[i].val;
            return consts[i].state;
          }
        }
        return CONST_ABSENT;
      }
      auto void set_integer_consumer(long long block, size_t index, const char* op) {
        lowering_state.integer_consumer_block = block;
        lowering_state.integer_consumer_index = index;
        /* Copy only binds an alias. Prescan and copy propagation do not read
           the integer for execution. */
        lowering_state.integer_consumer_op = op && strcmp(op, "copy") ? op : NULL;
      }
      auto int has_const(long long r, long long* out) {
        enum GenericPureConstState state = const_state_at(r, out);
        if (state == CONST_ABSENT) {
          long long base = resolve_copy_source_reg(r);
          if (base != r) state = const_state_at(base, out);
        }
        if (state == CONST_UNREADABLE && lowering_state.integer_consumer_op &&
            !lowering_state.unreadable_integer_consumed) {
          lowering_state.unreadable_integer_consumed = 1;
          note_pure_unsupported_shape(
              lowering_state.integer_consumer_block,
              lowering_state.integer_consumer_index,
              lowering_state.integer_consumer_op,
              "unsupported_constant_payload",
              NULL);
        }
        return state == CONST_I64;
      }
      auto int has_bool_const(long long r, int* out){
        long long cv = 0;
        if (!has_const(r, &cv)) return 0;
        if (!(cv == 0 || cv == 1)) return 0;
        if (out) *out = cv ? 1 : 0;
        return 1;
      }
      auto int is_bool_like_phi_input(long long r){
        int bool_const = 0;
        if (!r) return 0;
        return get_type(r) == T_I1 || has_bool_const(r, &bool_const);
      }
      auto const struct GenericPureStringConst* get_str_const_record(long long r) {
        for (size_t i = 0; i < str_consts_n; i++) if (str_consts[i].reg == r) return &str_consts[i];
        long long base = resolve_copy_source_reg(r);
        if (base != r) {
          for (size_t i = 0; i < str_consts_n; i++) if (str_consts[i].reg == base) return &str_consts[i];
        }
        return NULL;
      }
      auto const char* get_str_const(long long r) {
        const struct GenericPureStringConst* record = get_str_const_record(r);
        return record ? record->val : NULL;
      }
      auto size_t get_str_const_len(long long r) {
        const struct GenericPureStringConst* record = get_str_const_record(r);
        return record ? record->byte_len : 0;
      }
      auto int put_str_const(long long r, const char* v, size_t byte_len){
        if (str_consts_n<ARR_LEN(str_consts)){
          str_consts[str_consts_n].reg=r;
          str_consts[str_consts_n].val=v;
          str_consts[str_consts_n].byte_len=byte_len;
          str_consts_n++;
          return 1;
        }
        note_generic_capacity_overflow("generic_string_const_inventory_full");
        return 0;
      }
      auto int should_skip_hoisted_string_const_box(long long r){
        for (size_t i=0;i<str_const_box_skip_n;i++){ if (str_const_box_skip[i].reg==r) return 1; }
        return 0;
      }
      auto void mark_hoisted_string_const_box_skip(long long r){
        if (!r || should_skip_hoisted_string_const_box(r)) return;
        if (str_const_box_skip_n < ARR_LEN(str_const_box_skip)) {
          str_const_box_skip[str_const_box_skip_n].reg = r;
          str_const_box_skip_n++;
        } else {
          note_generic_capacity_overflow("generic_string_const_skip_inventory_full");
        }
      }
      auto int string_const_box_was_emitted(long long r){
        long long base = resolve_copy_source_reg(r);
        for (size_t i=0;i<str_const_box_emitted_n;i++){
          if (str_const_box_emitted[i].reg==r || str_const_box_emitted[i].reg==base) return 1;
        }
        return 0;
      }
      auto void mark_string_const_box_emitted(long long r){
        long long base = resolve_copy_source_reg(r);
        if (!base || string_const_box_was_emitted(base)) return;
        if (str_const_box_emitted_n < ARR_LEN(str_const_box_emitted)) {
          str_const_box_emitted[str_const_box_emitted_n].reg = base;
          str_const_box_emitted_n++;
        } else {
          note_generic_capacity_overflow("generic_string_const_emitted_inventory_full");
        }
      }
      auto int is_plain_i64_value(long long r){
        if (!r) return 0;
        if (get_type(r) != T_I64) return 0;
        if (get_origin(r) != ORG_NONE) return 0;
        if (get_scan_origin(r) != ORG_NONE) return 0;
        return get_str_const(r) == NULL;
      }
      auto int inst_uses_reg(yyjson_val* ins, long long reg) {
        if (!ins || !reg) return 0;
        const char* op = read_str(ins, "op");
        if (!op) return 0;
        if (strcmp(op, "map_literal_entry_write") == 0)
          return read_int(ins, "receiver") == reg || read_int(ins, "key") == reg ||
                 read_int(ins, "value") == reg;
        if (strcmp(op, "copy") == 0) return read_int(ins, "src") == reg;
        if (strcmp(op, "binop") == 0) {
          return read_int(ins, "lhs") == reg || read_int(ins, "rhs") == reg;
        }
        if (strcmp(op, "compare") == 0) {
          return read_int(ins, "lhs") == reg || read_int(ins, "left") == reg ||
                 read_int(ins, "rhs") == reg || read_int(ins, "right") == reg;
        }
        if (strcmp(op, "select") == 0) {
          return read_int(ins, "cond") == reg ||
                 read_int(ins, "then_val") == reg ||
                 read_int(ins, "else_val") == reg;
        }
        if (strcmp(op, "variant_make") == 0) return read_int(ins, "payload") == reg;
        if (strcmp(op, "variant_tag") == 0 ||
            strcmp(op, "variant_project") == 0) {
          return read_int(ins, "value") == reg;
        }
        if (strcmp(op, "phi") == 0) {
          yyjson_val* vals = yyjson_obj_get(ins, "values");
          if (!vals) vals = yyjson_obj_get(ins, "incoming");
          if (vals && yyjson_is_arr(vals)) {
            size_t n = yyjson_arr_size(vals);
            for (size_t i = 0; i < n; i++) {
              yyjson_val* ent = yyjson_arr_get(vals, i);
              if (ent && yyjson_is_arr(ent) && yyjson_arr_size(ent) >= 1) {
                yyjson_val* ent0 = yyjson_arr_get(ent, 0);
                if (ent0 && (long long)yyjson_get_sint(ent0) == reg) return 1;
              } else if (read_int(ent, "value") == reg) {
                return 1;
              }
            }
          }
          return 0;
        }
        if (strcmp(op, "branch") == 0) return read_int(ins, "cond") == reg;
        if (strcmp(op, "ret") == 0) return read_int(ins, "value") == reg;
        if (strcmp(op, "mir_call") == 0) {
          yyjson_val* mc = yyjson_obj_get(ins, "mir_call");
          yyjson_val* cal = mc ? yyjson_obj_get(mc, "callee") : NULL;
          if (cal && read_int(cal, "receiver") == reg) return 1;
          yyjson_val* args = mc ? yyjson_obj_get(mc, "args") : NULL;
          if (args && yyjson_is_arr(args)) {
            size_t n = yyjson_arr_size(args);
            for (size_t i = 0; i < n; i++) {
              yyjson_val* a = yyjson_arr_get(args, i);
              if (a && (long long)yyjson_get_sint(a) == reg) return 1;
            }
          }
        }
        return 0;
      }
      auto int find_single_effective_use_across_blocks(
          long long reg,
          size_t* use_ii_out,
          yyjson_val** use_insts_out,
          size_t* use_ilen_out,
          long long* effective_reg_out,
          int* dead_out) {
        long long cur = resolve_copy_source_reg(reg);
        int depth = 0;
        if (dead_out) *dead_out = 0;
        if (use_insts_out) *use_insts_out = NULL;
        if (use_ilen_out) *use_ilen_out = 0;
        if (!cur) return 0;
        while (depth < 16) {
          size_t use_count = 0;
          size_t use_ii = 0;
          yyjson_val* use_insts = NULL;
          size_t use_ilen = 0;
          yyjson_val* use_ins = NULL;
          const char* op = NULL;
          for (size_t bi = 0; bi < generic_pure_block_count; bi++) {
            struct GenericPureBlockView block;
            if (!read_generic_pure_block_view(bi, &block)) continue;
            yyjson_val* insts = block.instructions;
            size_t ilen = block.instruction_count;
            for (size_t ii = 0; ii < ilen; ii++) {
              yyjson_val* ins = yyjson_arr_get(insts, ii);
              if (!inst_uses_reg(ins, cur)) continue;
              use_count++;
              use_ii = ii;
              use_insts = insts;
              use_ilen = ilen;
              use_ins = ins;
              if (use_count > 1) return 0;
            }
          }
          if (use_count == 0) {
            if (dead_out) *dead_out = 1;
            return 0;
          }
          op = use_ins ? read_str(use_ins, "op") : NULL;
          if (!(op && strcmp(op, "copy") == 0)) {
            if (use_ii_out) *use_ii_out = use_ii;
            if (use_insts_out) *use_insts_out = use_insts;
            if (use_ilen_out) *use_ilen_out = use_ilen;
            if (effective_reg_out) *effective_reg_out = cur;
            return 1;
          }
          cur = read_int(use_ins, "dst");
          if (!cur) {
            if (dead_out) *dead_out = 1;
            return 0;
          }
          depth++;
        }
        return 0;
      }
