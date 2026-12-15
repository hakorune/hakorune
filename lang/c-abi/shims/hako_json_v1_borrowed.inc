/* One private implementation shared by the file ABI and borrowed compiler.
 * Root validation never owns or frees a document. */
static yyjson_doc* hako_json_v1_read_owned_file(const char* path, char** err_out) {
    if (!path || !*path) { set_err_owned(err_out, "invalid json path"); return NULL; }
    yyjson_read_err rerr;
    yyjson_doc* doc = yyjson_read_file(path, 0, NULL, &rerr);
    if (!doc) {
        char buf[128];
        snprintf(buf, sizeof(buf), "json read error: %s (%ld)", rerr.msg ? rerr.msg : "unknown", (long)rerr.code);
        set_err_owned(err_out, buf);
        return NULL;
    }
    return doc;
}

/* FL-1 (decision 2026-12-15): no lowering keeps an f64 value yet; reading
 * one as an integer gives 0. Refuse the document at its entry instead. */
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

static int hako_json_v1_validate_root(yyjson_val* root, char** err_out) {
    if (!yyjson_is_obj(root)) {
        return set_err_owned(err_out, "root is not object");
    }
    yyjson_val* schema = yyjson_obj_get(root, "schema_version");
    if (schema && !yyjson_is_str(schema)) {
        return set_err_owned(err_out, "invalid schema_version");
    }
    yyjson_val* fns = yyjson_obj_get(root, "functions");
    if (!fns || !yyjson_is_arr(fns) || yyjson_arr_size(fns) == 0) {
        return set_err_owned(err_out, "missing functions[]");
    }
    yyjson_val* fn0 = yyjson_arr_get_first(fns);
    if (!fn0 || !yyjson_is_obj(fn0)) {
        return set_err_owned(err_out, "functions[0] not object");
    }
    yyjson_val* blocks = yyjson_obj_get(fn0, "blocks");
    if (!blocks || !yyjson_is_arr(blocks) || yyjson_arr_size(blocks) == 0) {
        return set_err_owned(err_out, "missing blocks[]");
    }
    // Quick check first block has instructions
    yyjson_val* b0 = yyjson_arr_get_first(blocks);
    if (!b0 || !yyjson_is_obj(b0)) {
        return set_err_owned(err_out, "blocks[0] not object");
    }
    yyjson_val* insts = yyjson_obj_get(b0, "instructions");
    if (!insts || !yyjson_is_arr(insts)) {
        return set_err_owned(err_out, "missing instructions[]");
    }
    return hako_json_v1_refuse_f64_constants(fns, err_out);
}
