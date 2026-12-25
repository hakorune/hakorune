#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../include/hako_llvmc_ffi.h"

static const char* path = "/tmp/hako-lifecycle-physical-parser.json";

static void write_json(const char* json) {
  FILE* file = fopen(path, "wb");
  assert(file);
  assert(fputs(json, file) >= 0);
  assert(fclose(file) == 0);
}

static void accepts(const char* json) {
  char* error = NULL;
  write_json(json);
  assert(hako_llvmc_validate_published_lifecycle_physical_v2(path, &error) == 0);
  assert(error == NULL);
}

static void rejects(const char* json, const char* reason) {
  char* error = NULL;
  write_json(json);
  assert(hako_llvmc_validate_published_lifecycle_physical_v2(path, &error) != 0);
  assert(error && strstr(error, reason));
  free(error);
}

static void rejects_replace(const char* source, const char* needle,
    const char* replacement, const char* reason) {
  const char* at = strstr(source, needle);
  size_t before, total;
  char* changed;
  assert(at);
  before = (size_t)(at - source);
  total = before + strlen(replacement) + strlen(at + strlen(needle)) + 1;
  changed = malloc(total);
  assert(changed);
  memcpy(changed, source, before);
  strcpy(changed + before, replacement);
  strcat(changed, at + strlen(needle));
  rejects(changed, reason);
  free(changed);
}

int main(void) {
  /* No checked operation does not mean no process-result diagnostic site. */
  const char* empty_sites =
      "{\"schema\":\"hako.published-lifecycle-physical-program.v2\","
      "\"fault_abi_version\":1,\"storage_profile\":1,\"process_result_site\":0,"
      "\"layouts\":[],\"functions\":[{\"name\":\"main\",\"role\":\"root_i64\","
      "\"receiver\":null,\"receiver_object\":null,\"params\":[],\"entry\":0,\"blocks\":["
      "{\"id\":0,\"instructions\":[{\"index\":0,\"instruction\":{\"op\":\"fault_frame_enter\","
      "\"dst\":0,\"mode\":\"root_owned\"}},{\"index\":1,\"instruction\":{\"op\":\"const_i64\","
      "\"dst\":1,\"value\":3}}],\"terminator\":{\"index\":2,\"instruction\":{\"op\":\"return\","
      "\"value\":1}},\"edges\":[]}]}]}";
  accepts(empty_sites);
  rejects_replace(empty_sites, "\"process_result_site\":0,", "", "schema");
  rejects_replace(empty_sites, "\"process_result_site\":0", "\"process_result_site\":-1", "diagnostic-sites");
  /* This is a complete ABI-bearing physical input, deliberately covering
   * function membership, values, CFG, invoke, layouts and both frame modes. */
  const char* valid =
      "{\"schema\":\"hako.published-lifecycle-physical-program.v2\",\"fault_abi_version\":1,\"storage_profile\":1,\"process_result_site\":2,\"functions\":["
      "{\"name\":\"main\",\"role\":\"root_i64\",\"receiver\":null,\"receiver_object\":null,\"params\":[],\"entry\":0,\"blocks\":["
      "{\"id\":0,\"instructions\":[{\"index\":0,\"instruction\":{\"op\":\"const_i64\",\"dst\":1,\"value\":30}},{\"index\":1,\"instruction\":{\"op\":\"fault_frame_enter\",\"dst\":2,\"mode\":\"root_owned\"}}],\"terminator\":{\"index\":2,\"instruction\":{\"op\":\"invoke\",\"operation\":{\"kind\":\"new_box\",\"object_id\":7,\"site\":0},\"fault_frame\":2,\"normal\":1,\"fault\":2}},\"edges\":[{\"target\":1,\"args\":null},{\"target\":2,\"args\":null}]},"
      "{\"id\":1,\"instructions\":[{\"index\":0,\"instruction\":{\"op\":\"invoke_normal_result\",\"invoke_block\":0,\"dst\":3}},{\"index\":1,\"instruction\":{\"op\":\"const_i64\",\"dst\":4,\"value\":10}}],\"terminator\":{\"index\":2,\"instruction\":{\"op\":\"invoke\",\"operation\":{\"kind\":\"field_set\",\"object_id\":7,\"field_ordinal\":0,\"base\":3,\"value\":4,\"exact_numeric_runtime_check\":{\"kind\":\"none\"},\"site\":1},\"fault_frame\":2,\"normal\":3,\"fault\":2}},\"edges\":[{\"target\":3,\"args\":null},{\"target\":2,\"args\":null}]},"
      "{\"id\":2,\"instructions\":[],\"terminator\":{\"index\":0,\"instruction\":{\"op\":\"return_fault\",\"fault_frame\":2}},\"edges\":[]},"
      "{\"id\":3,\"instructions\":[{\"index\":0,\"instruction\":{\"op\":\"object_field_get\",\"dst\":5,\"base\":3,\"object_id\":7,\"field_ordinal\":0}},{\"index\":1,\"instruction\":{\"op\":\"const_i64\",\"dst\":6,\"value\":20}},{\"index\":2,\"instruction\":{\"op\":\"add\",\"dst\":7,\"lhs\":5,\"rhs\":6}},{\"index\":3,\"instruction\":{\"op\":\"copy\",\"dst\":8,\"src\":7}}],\"terminator\":{\"index\":4,\"instruction\":{\"op\":\"jump\",\"target\":4,\"args\":null}},\"edges\":[{\"target\":4,\"args\":null}]},"
      "{\"id\":4,\"instructions\":[{\"index\":0,\"instruction\":{\"op\":\"phi\",\"dst\":9,\"inputs\":[{\"block\":3,\"value\":8}]}}],\"terminator\":{\"index\":1,\"instruction\":{\"op\":\"invoke\",\"operation\":{\"kind\":\"birth_call\",\"call\":{\"target\":1,\"receiver\":3,\"args\":[{\"kind\":1,\"value\":4},{\"kind\":1,\"value\":6}],\"dst\":null}},\"fault_frame\":2,\"normal\":5,\"fault\":2}},\"edges\":[{\"target\":5,\"args\":null},{\"target\":2,\"args\":null}]},"
      "{\"id\":5,\"instructions\":[],\"terminator\":{\"index\":0,\"instruction\":{\"op\":\"return\",\"value\":9}},\"edges\":[]}]},"
      "{\"name\":\"Pair.birth\",\"role\":\"birth_unit\",\"receiver\":0,\"receiver_object\":null,\"params\":[{\"value\":1,\"representation\":\"kind_payload_v1\"},{\"value\":2,\"representation\":\"kind_payload_v1\"}],\"entry\":0,\"blocks\":[{\"id\":0,\"instructions\":[{\"index\":0,\"instruction\":{\"op\":\"fault_frame_enter\",\"dst\":3,\"mode\":\"borrowed\"}},{\"index\":1,\"instruction\":{\"op\":\"const_string\",\"dst\":4,\"value\":\"pair\"}},{\"index\":2,\"instruction\":{\"op\":\"const_unit\",\"dst\":5}},{\"index\":3,\"instruction\":{\"op\":\"birth_call\",\"call\":{\"target\":1,\"receiver\":0,\"args\":[{\"kind\":1,\"value\":1},{\"kind\":1,\"value\":2}],\"dst\":null}}}],\"terminator\":{\"index\":4,\"instruction\":{\"op\":\"return\",\"value\":5}},\"edges\":[]}] }],"
      "\"layouts\":[{\"object_id\":7,\"runtime_type_id\":9,\"field_count\":1,\"fields\":[{\"declaration_ordinal\":0,\"runtime_slot\":0,\"storage_kind\":1}],\"owned_residences\":[]}]}";
  accepts(valid);
  /* Mul uses the same exact binary row and operand-availability contract. */
  char* mul_valid = malloc(strlen(valid) + 1);
  assert(mul_valid);
  strcpy(mul_valid, valid);
  char* mul_op = strstr(mul_valid, "\"op\":\"add\",\"dst\":7");
  assert(mul_op);
  memcpy(mul_op + strlen("\"op\":\""), "mul", 3);
  accepts(mul_valid);
  rejects_replace(mul_valid, "\"rhs\":6", "\"rhs\":99", "function-body");
  rejects_replace(mul_valid, "\"op\":\"mul\",\"dst\":7",
      "\"op\":\"mul\",\"dst\":7,\"extra\":0", "function-body");
  /* Same physical binary schema, with a narrower literal Div contract. */
  for (size_t scalar = 0; scalar < 2; scalar++) {
    const char* operation = scalar ? "div" : "sub";
    memcpy(mul_op + strlen("\"op\":\""), operation, 3);
    accepts(mul_valid);
    rejects_replace(mul_valid, "\"rhs\":6", "\"rhs\":99", "function-body");
    rejects_replace(mul_valid, "\"lhs\":5", "\"lhs\":99", "function-body");
    rejects_replace(mul_valid, "\"rhs\":6", "\"rhs\":6,\"extra\":0", "function-body");
    rejects_replace(mul_valid, "\"rhs\":6", "\"rhs\":6,\"rhs\":6", "function-body");
    if (scalar) {
      rejects_replace(mul_valid, "\"dst\":6,\"value\":20", "\"dst\":6,\"value\":0", "function-body");
      rejects_replace(mul_valid, "\"dst\":6,\"value\":20", "\"dst\":6,\"value\":-1", "function-body");
      rejects_replace(mul_valid, "\"rhs\":6", "\"rhs\":5", "function-body");
      rejects_replace(mul_valid, "\"rhs\":6", "\"rhs\":7", "function-body");
    }
  }
  free(mul_valid);
  rejects_replace(valid, "\"process_result_site\":2,", "", "schema");
  rejects_replace(valid, "\"process_result_site\":2", "\"process_result_site\":0", "diagnostic-sites");
  rejects_replace(valid, "\"process_result_site\":2", "\"process_result_site\":-1", "diagnostic-sites");
  rejects("{}", "schema");
  /* Block identity: missing, mistyped, out-of-range, repeated or unknown ids. */
  rejects_replace(valid, "{\"id\":2,", "{", "function-body");
  rejects_replace(valid, "{\"id\":2,", "{\"ix\":2,", "function-body");
  rejects_replace(valid, "{\"id\":2,", "{\"id\":\"2\",", "function-body");
  rejects_replace(valid, "{\"id\":2,", "{\"id\":-2,", "function-body");
  rejects_replace(valid, "{\"id\":2,", "{\"id\":4294967298,", "function-body");
  rejects_replace(valid, "{\"id\":2,", "{\"id\":4294967295,", "function-body");
  rejects_replace(valid, "{\"id\":3,", "{\"id\":1,", "function-body");
  rejects_replace(valid, "\"entry\":0", "\"entry\":99", "function-body");
  rejects_replace(valid, "\"target\":4,\"args\":null}},\"edges\":[{\"target\":4",
      "\"target\":99,\"args\":null}},\"edges\":[{\"target\":99", "function-body");
  rejects_replace(valid, "\"invoke_block\":0", "\"invoke_block\":99", "function-body");
  rejects_replace(valid, "\"dst\":9", "\"dst\":8", "function-body");
  rejects_replace(valid, "\"op\":\"const_i64\",\"dst\":1,\"value\":30", "\"op\":\"const_i64\",\"dst\":1,\"dst\":1,\"value\":30", "function-body");
  rejects_replace(valid, "\"call\":{\"target\":1", "\"call\":{\"target\":0", "function-body");
  rejects_replace(valid, "\"args\":[{\"kind\":1,\"value\":4},{\"kind\":1,\"value\":6}]", "\"args\":[{\"kind\":1,\"value\":4}]", "function-body");
  rejects_replace(valid, "\"block\":3,\"value\":8", "\"block\":99,\"value\":8", "function-body");
  rejects_replace(valid, "\"block\":3,\"value\":8", "\"block\":3,\"value\":9", "function-body");
  rejects_replace(valid, "\"inputs\":[{\"block\":3,\"value\":8}]", "\"inputs\":[{\"block\":3,\"value\":8},{\"block\":3,\"value\":8}]", "function-body");
  rejects_replace(valid, "\"src\":7", "\"src\":99", "function-body");
  rejects_replace(valid, "\"lhs\":5", "\"lhs\":7", "function-body");
  rejects_replace(valid, "\"operation\":{\"kind\":\"new_box\",\"object_id\":7,\"site\":0}", "\"operation\":{\"kind\":\"new_box\",\"object_id\":99,\"site\":0}", "function-body");
  rejects_replace(valid, "\"site\":1", "\"site\":0", "diagnostic-sites");
  rejects_replace(valid, ",\"site\":1", "", "function-body");
  rejects_replace(valid, "\"site\":1", "\"site\":-1", "function-body");
  rejects_replace(valid, "\"mode\":\"root_owned\"", "\"mode\":\"borrowed\"", "function-body");
  rejects_replace(valid, "\"invoke_block\":0", "\"invoke_block\":1", "function-body");
  rejects_replace(valid, "\"op\":\"return\",\"value\":9", "\"op\":\"return\",\"value\":null", "function-body");
  rejects_replace(valid, "\"op\":\"return\",\"value\":5", "\"op\":\"return\",\"value\":0", "function-body");
  rejects_replace(valid, "\"op\":\"return\",\"value\":9", "\"op\":\"add\",\"value\":9", "function-body");
  rejects_replace(valid, "\"field_count\":1", "\"field_count\":2", "abi-layout");
  rejects_replace(valid, "\"storage_profile\":1,", "", "schema");
  rejects_replace(valid, "\"storage_profile\":1", "\"storage_profile\":99", "abi-layout");
  rejects_replace(valid, "hako.published-lifecycle-physical-program.v2", "hako.published-lifecycle-physical-program.v1", "schema");
  rejects_replace(valid, "\"receiver\":null", "\"receiver\":1", "function-body");
  rejects_replace(valid, "\"receiver_object\":null", "\"receiver_object\":7", "function-body");
  rejects_replace(valid, "\"receiver\":0", "\"receiver\":null", "function-body");
  rejects_replace(valid, "\"receiver\":0", "\"receiver\":1", "function-body");
  /* A Birth formal may spell "i64"; "map" is an ordinary-function lane. */
  rejects_replace(valid, "\"representation\":\"kind_payload_v1\"", "\"representation\":\"map\"", "function-body");
  rejects_replace(valid, "\"value\":1,\"representation\":\"kind_payload_v1\"", "\"value\":2,\"representation\":\"kind_payload_v1\"", "function-body");
  rejects_replace(valid, "\"kind\":1,\"value\":4", "\"value\":4", "function-body");
  rejects_replace(valid, "\"kind\":1,\"value\":4", "\"kind\":3,\"value\":4", "function-body");
  rejects_replace(valid, "\"kind\":1,\"value\":4", "\"kind\":1,\"kind\":1,\"value\":4", "function-body");
  rejects_replace(valid, "\"kind\":1,\"value\":4", "\"kind\":1,\"value\":999", "function-body");
  rejects_replace(valid, "\"op\":\"const_i64\",\"dst\":1,\"value\":30", "\"op\":\"const_bool\",\"dst\":1,\"value\":1", "function-body");
  rejects_replace(valid, "\"storage_kind\":1", "\"storage_kind\":0", "abi-layout");
  rejects_replace(valid, "\"storage_kind\":1", "\"storage_kind\":2", "abi-layout");
  /* `owned_residences` is a required exact-key layout row: its ordinals
   * must be u32 array elements, strictly ascending and inside the row's
   * own field_count — the release consumer walks them newest-first. */
  rejects_replace(valid, ",\"owned_residences\":[]", "", "abi-layout");
  rejects_replace(valid, "\"owned_residences\":[]", "\"owned_residences\":7", "abi-layout");
  rejects_replace(valid, "\"owned_residences\":[]", "\"owned_residences\":[1]", "abi-layout");
  rejects_replace(valid, "\"owned_residences\":[]", "\"owned_residences\":[0,0]", "abi-layout");
  rejects_replace(valid, "\"owned_residences\":[]", "\"owned_residences\":[\"0\"]", "abi-layout");
  remove(path);
  return 0;
}
