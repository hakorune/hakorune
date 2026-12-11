/* Real C ABI and runtime archive proof; no source/MIR Map acceptance claim. */
#include <assert.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>
#include "../../../include/nyrt_fault_v1.h"
extern const unsigned char nyash_runtime_abi_descriptor_v2[236];
static uint32_t word(size_t at) {
  const unsigned char *p = nyash_runtime_abi_descriptor_v2 + at;
  return (uint32_t)p[0] | (uint32_t)p[1]<<8 | (uint32_t)p[2]<<16 | (uint32_t)p[3]<<24;
}
static void *region(size_t at) {
  size_t size=word(at), align=word(at+4); assert(size && align && size%align==0);
  void *ptr=aligned_alloc(align,size); assert(ptr); return ptr;
}
/* Reuse this native archive boundary for the same opaque-placement protocol.
 * These callbacks are explicit published End choices, not runtime tag dispatch. */
static void *field_outcome;
static int64_t field_parent;
static uint32_t field_profile = 1;
static unsigned field_end_count;
static uint32_t field_object_end(void *frame, uint64_t site, const NyrtDynamicFieldValueV1 *value) {
  NyrtDynamicFieldValueV1 seen = {0};
  assert(nyrt_object_field_outcome_end_v1(frame,site,field_outcome)==2);
  assert(nyrt_object_checked_dynamic_get_v1(frame,field_profile,site,field_parent,940,0,
      NYRT_FIELD_I64_V1,&seen)==0 && seen.value==42);
  assert(nyrt_object_home_release_plain_i64_v1(frame,field_profile,site,value->value,941)==0);
  field_end_count++;
  return nyrt_fault_record_static_v1(frame,101,site,0,0);
}
static uint32_t field_text_end(void *frame, uint64_t site, const NyrtDynamicFieldValueV1 *value) {
  return nyrt_string_checked_end_v1(frame,site,(uint64_t)value->value,value->token);
}
extern void nyrt_handle_release_h(int64_t);
extern int64_t array_length(int64_t) __asm__("nyash.array.slot_len_h");
static uint32_t field_array_end(void *frame, uint64_t site, const NyrtDynamicFieldValueV1 *value) {
  (void)frame; (void)site;
  nyrt_handle_release_h(value->value);
  return 0;
}
static uint32_t field_empty_array_end(void *frame, uint64_t site, const NyrtDynamicFieldValueV1 *value) {
  return nyrt_array_checked_empty_end_v1(frame,site,value->value);
}
static unsigned nullable_object_null_ends, nullable_object_value_ends;
static uint32_t field_nullable_object_end(void *frame, uint64_t site, const NyrtDynamicFieldValueV1 *value) {
  if (value->kind==NYRT_FIELD_NULL_V1) {
    assert(value->value==0 && value->token==0);
    nullable_object_null_ends++;
    return 0;
  }
  assert(value->kind==NYRT_FIELD_OBJECT_V1 && value->token==0);
  assert(nyrt_object_home_release_plain_i64_v1(frame,field_profile,site,value->value,941)==0);
  nullable_object_value_ends++;
  return 0;
}
static const NyrtDynamicFieldEndDescriptorV1 field_empty_array[] = {{1,NYRT_FIELD_ARRAY_V1,0,field_empty_array_end},{2,NYRT_FIELD_ARRAY_V1,0,field_empty_array_end}};
static const NyrtDynamicFieldEndDescriptorV1 field_text[] = {{1,NYRT_FIELD_TEXT_V1,0,field_text_end},{2,NYRT_FIELD_TEXT_V1,0,field_text_end}};
static const NyrtDynamicFieldEndDescriptorV1 field_array[] = {{1,NYRT_FIELD_ARRAY_V1,0,field_array_end},{2,NYRT_FIELD_ARRAY_V1,0,field_array_end}};
static const NyrtDynamicFieldEndDescriptorV1 field_child[] = {{1,NYRT_FIELD_OBJECT_V1,941,field_object_end},{2,NYRT_FIELD_OBJECT_V1,941,field_object_end}};
static const NyrtDynamicFieldEndDescriptorV1 field_nullable_child[] = {
  {1,NYRT_FIELD_OBJECT_V1,941,field_nullable_object_end},
  {2,NYRT_FIELD_OBJECT_V1,941,field_nullable_object_end}
};
/* Same complete-End descriptor is retained by a Map entry. The callback
 * reenters Map state, proving that the Map lock is absent during End. */
static void *complete_map;
static unsigned complete_map_ends;
static uint32_t map_object_end(void *frame, uint64_t site, const NyrtDynamicFieldValueV1 *value) {
  assert(value->kind==NYRT_FIELD_OBJECT_V1 && value->reserved==0 && value->token==0);
  assert(nyrt_map_storage_dispose_v1(complete_map)==2);
  assert(nyrt_object_home_release_plain_i64_v1(frame,1,site,value->value,932)==0);
  complete_map_ends++;
  return nyrt_fault_record_static_v1(frame,101,site,0,0);
}
static const NyrtDynamicFieldEndDescriptorV1 map_child={1,NYRT_FIELD_OBJECT_V1,932,map_object_end};
static const NyrtDynamicFieldEndDescriptorV1 wrong_map_child={1,NYRT_FIELD_OBJECT_V1,933,map_object_end};
static uint32_t field_word(size_t at) {
  const unsigned char *p=nyash_object_field_abi_descriptor_v1+at;
  return (uint32_t)p[0] | (uint32_t)p[1]<<8 | (uint32_t)p[2]<<16 | (uint32_t)p[3]<<24;
}
static void field_finish(void *frame, uint64_t site) {
  assert(nyrt_object_field_outcome_end_v1(frame,site,field_outcome)==0);
  assert(nyrt_object_field_outcome_dispose_v1(field_outcome)==0);
}
static unsigned counted_ends;
static int64_t expected_counted_end;
static uint32_t counted_child_end(void *frame, int64_t value, uint64_t site) {
  assert(value==expected_counted_end);
  counted_ends++;
  if (counted_ends==1) return nyrt_fault_record_static_v1(frame,101,site,0,0);
  return 0;
}
static void counted_map_residence(void *frame, void *map, void *key, void *out) {
  const int64_t type_id=((int64_t)word(200)<<32)|word(204);
  const NyrtArrayOwnedDescriptorV1 descriptor={
    NYRT_ARRAY_OWNED_PROFILE_COUNTED_MAP_V1,0,type_id,counted_child_end
  };
  const uint8_t name[]="child";
  const size_t length=sizeof(name)-1;
  uint64_t candidate_a=1, candidate_b=1;
  const int64_t first=(intptr_t)&candidate_a, second=(intptr_t)&candidate_b;
  int64_t result=91;
  assert(nyrt_fault_frame_init_v1(frame)==0);
  assert(nyrt_map_storage_init_v1(map)==0);
  assert(nyrt_map_checked_new_v1(frame,1,100,map)==0);
  assert(nyrt_map_checked_borrow_indexed_v1(frame,1,101,map,name,length,932,&result)==0 && result==0);
  result=91;
  assert(nyrt_map_checked_borrow_indexed_v1(frame,3,102,map,name,length,type_id+1,&result)==2 && result==91);
  assert(nyrt_map_checked_borrow_indexed_v1(frame,3,103,map,name,length,type_id,&result)==1 && result==91);
  assert(((NyrtFaultFrameV1*)frame)->primary.reason==114 && ((NyrtFaultFrameV1*)frame)->primary.site==103);
  assert(nyrt_fault_frame_dispose_v1(frame)==0);

  /* A valid nonnullable counted request to a scalar slot faults without
   * publishing the scalar's bits as an owned or borrowed header. */
  const uint8_t scalar_key[]="scalar";
  assert(nyrt_fault_frame_init_v1(frame)==0);
  assert(nyrt_map_key_init_v1(key)==0);
  assert(nyrt_map_key_prepare_utf8_v1(frame,103,key,scalar_key,sizeof(scalar_key)-1)==0);
  assert(nyrt_map_outcome_init_v1(out)==0);
  assert(nyrt_map_checked_install_value_v1(frame,1,103,map,key,NYRT_MAP_VALUE_I64,42,out)==0);
  assert(nyrt_map_outcome_end_v1(frame,103,out)==0);
  assert(nyrt_map_outcome_dispose_v1(out)==0);
  assert(nyrt_map_key_dispose_v1(key)==0);
  assert(nyrt_map_checked_borrow_indexed_v1(frame,3,103,map,scalar_key,sizeof(scalar_key)-1,type_id,&result)==1 && result==91);
  assert(((NyrtFaultFrameV1*)frame)->primary.reason==101);
  assert(nyrt_fault_frame_dispose_v1(frame)==0);

  assert(nyrt_fault_frame_init_v1(frame)==0);
  assert(nyrt_map_key_init_v1(key)==0);
  assert(nyrt_map_key_prepare_utf8_v1(frame,104,key,name,length)==0);
  assert(nyrt_map_outcome_init_v1(out)==0);
  assert(nyrt_map_checked_install_residence_v2(frame,1,105,map,key,first,NULL,out)==2);
  assert(nyrt_map_checked_install_residence_v2(frame,1,105,map,key,first,&descriptor,out)==0);
  assert(nyrt_map_outcome_end_v1(frame,106,out)==0 && counted_ends==0);
  assert(nyrt_map_outcome_dispose_v1(out)==0);
  assert(nyrt_map_key_dispose_v1(key)==0);
  assert(nyrt_map_checked_borrow_indexed_v1(frame,3,107,map,name,length,type_id,&result)==0 && result==first);
  result=91;
  assert(nyrt_map_checked_borrow_indexed_v1(frame,1,108,map,name,length,932,&result)==1 && result==91);
  assert(((NyrtFaultFrameV1*)frame)->primary.reason==101 && ((NyrtFaultFrameV1*)frame)->primary.site==108);
  assert(nyrt_fault_frame_dispose_v1(frame)==0);

  assert(nyrt_fault_frame_init_v1(frame)==0);
  assert(nyrt_map_key_init_v1(key)==0);
  assert(nyrt_map_key_prepare_utf8_v1(frame,109,key,name,length)==0);
  assert(nyrt_map_outcome_init_v1(out)==0);
  assert(nyrt_map_checked_install_residence_v2(frame,1,110,map,key,second,&descriptor,out)==0);
  expected_counted_end=first;
  assert(nyrt_map_outcome_end_v1(frame,111,out)==1 && counted_ends==1);
  assert(nyrt_map_outcome_end_v1(frame,111,out)==2 && counted_ends==1);
  assert(nyrt_map_checked_borrow_indexed_v1(frame,3,112,map,name,length,type_id,&result)==0 && result==second);
  assert(nyrt_map_outcome_dispose_v1(out)==0);
  assert(nyrt_map_key_dispose_v1(key)==0);
  expected_counted_end=second;
  assert(nyrt_map_checked_end_v1(frame,113,map)==0 && counted_ends==2);
  assert(((NyrtFaultFrameV1*)frame)->primary.reason==101 && ((NyrtFaultFrameV1*)frame)->primary.site==111);
  assert(((NyrtFaultFrameV1*)frame)->suppressed_len==0);
  assert(nyrt_map_storage_dispose_v1(map)==0);
  assert(nyrt_fault_frame_dispose_v1(frame)==0);
}
int main(void) {
  if (getenv("HAKO_TYPED_OBJECT_STORE") && !strcmp(getenv("HAKO_TYPED_OBJECT_STORE"),"single_thread_exact")) field_profile=2;
  assert(!memcmp(nyash_runtime_abi_descriptor_v2,"NYRTABI2",8));
  void *frame=region(56), *map=region(200), *key=region(212), *out=region(224);
  int64_t child=0, value=0;
  if (field_profile==1) {
  counted_map_residence(frame,map,key,out);
  assert(nyrt_fault_frame_init_v1(frame)==0);
  assert(nyrt_map_storage_init_v1(map)==0);
  assert(nyrt_map_checked_new_v1(frame,1,1,map)==0);
  assert(nyrt_map_key_init_v1(key)==0);
  const uint8_t text[]={'a',0,'b'};
  assert(nyrt_map_key_prepare_utf8_v1(frame,2,key,text,sizeof(text))==0);
  const uint32_t layout[]={1};
  assert(nyrt_object_checked_new_v1(frame,1,3,931,layout,1,&child)==0);
  assert(nyrt_object_checked_field_set_v1(frame,1,4,child,931,0,42)==0);
  assert(nyrt_map_outcome_init_v1(out)==0);
  assert(nyrt_map_checked_install_indexed_v1(frame,1,5,map,key,child,931,out)==0);
  assert(nyrt_map_checked_has_v1(frame,5,map,text,sizeof(text),&value)==0 && value==1);
  assert(nyrt_map_checked_borrow_indexed_v1(frame,1,5,map,text,sizeof(text),931,&value)==0 && value==child);
  value=91;
  assert(nyrt_map_checked_borrow_indexed_v1(frame,2,5,map,text,sizeof(text),931,&value)==2 && value==91);
  assert(nyrt_map_outcome_dispose_v1(out)==2);
  assert(nyrt_map_storage_dispose_v1(map)==2);
  assert(nyrt_object_checked_field_get_i64_v1(1,child,931,0,&value)==0 && value==42);
  assert(nyrt_map_outcome_end_v1(frame,6,out)==0);
  assert(nyrt_map_outcome_dispose_v1(out)==0);
  assert(nyrt_map_key_dispose_v1(key)==0);
  /* Keep the first numeric/NoHook entry, then a newer complete-End entry.
   * A callback Fault must not skip the older entry or record a duplicate Fault. */
  int64_t complete_child=0;
  assert(nyrt_object_checked_new_v1(frame,1,6,932,layout,1,&complete_child)==0);
  assert(nyrt_map_key_init_v1(key)==0);
  assert(nyrt_map_key_prepare_utf8_v1(frame,6,key,(const uint8_t*)"complete",8)==0);
  assert(nyrt_map_outcome_init_v1(out)==0);
  assert(nyrt_map_checked_install_indexed_end_v1(frame,1,6,map,key,complete_child,932,NULL,out)==2);
  assert(nyrt_map_checked_install_indexed_end_v1(frame,1,6,map,key,complete_child,932,(const NyrtDynamicFieldEndDescriptorV1*)out,out)==2);
  assert(nyrt_map_checked_install_indexed_end_v1(frame,1,6,map,key,complete_child,932,&wrong_map_child,out)==2);
  assert(nyrt_object_checked_field_get_i64_v1(1,complete_child,932,0,&value)==0);
  assert(nyrt_map_checked_install_indexed_end_v1(frame,1,6,map,key,complete_child,932,&map_child,out)==0);
  assert(nyrt_map_outcome_end_v1(frame,6,out)==0);
  assert(nyrt_map_outcome_dispose_v1(out)==0);
  assert(nyrt_map_key_dispose_v1(key)==0);
  complete_map=map;
  int64_t snapshot=-1;
  assert(nyrt_map_checked_keys_v1(frame,7,map,NULL)==2);
  assert(nyrt_map_checked_keys_v1(frame,7,map,(int64_t*)map)==2);
  assert(nyrt_map_checked_keys_v1(frame,7,map,&snapshot)==0 && snapshot>0);
  assert(array_length(snapshot)==2);
  assert(nyrt_map_checked_end_v1(frame,7,map)==1);
  assert(complete_map_ends==1 && ((NyrtFaultFrameV1*)frame)->primary.reason==101);
  assert(((NyrtFaultFrameV1*)frame)->primary.site==7 && ((NyrtFaultFrameV1*)frame)->suppressed_len==0);
  value=91;
  assert(nyrt_object_checked_field_get_i64_v1(1,complete_child,932,0,&value)==2 && value==91);
  value=91;
  assert(nyrt_object_checked_field_get_i64_v1(1,child,931,0,&value)==2 && value==91);
  assert(nyrt_map_checked_has_v1(frame,7,map,text,sizeof(text),&value)==2 && value==91);
  assert(nyrt_map_checked_borrow_indexed_v1(frame,1,7,map,text,sizeof(text),931,&value)==2 && value==91);
  assert(nyrt_map_checked_keys_v1(frame,7,map,&value)==2 && value==91);
  assert(array_length(snapshot)==2); /* snapshot outlives Map, owns no payload */
  assert(nyrt_array_checked_text_end_v1(frame,8,snapshot)==0);
  assert(nyrt_array_checked_text_end_v1(frame,8,snapshot)==2);
  assert(((NyrtFaultFrameV1*)frame)->primary.site==7); /* cleanup keeps Fault */
  assert(nyrt_map_storage_dispose_v1(map)==0);
  assert(nyrt_fault_frame_dispose_v1(frame)==0);
  }
  /* Scalar tags, explicit Empty, atomic replacement and exact child End. */
  assert(field_word(0)==32 && field_word(4)==1);
  assert(field_word(8)==sizeof(NyrtDynamicFieldValueV1));
  assert(field_word(12)==_Alignof(NyrtDynamicFieldValueV1));
  assert(field_word(24)==sizeof(NyrtDynamicFieldEndDescriptorV1));
  assert(field_word(28)==_Alignof(NyrtDynamicFieldEndDescriptorV1));
  field_outcome=aligned_alloc(field_word(20),field_word(16)); assert(field_outcome);
  assert(nyrt_fault_frame_init_v1(frame)==0);
  const uint32_t dynamic_layout[]={NYRT_OBJECT_STORAGE_DYNAMIC_V1};
  assert(nyrt_object_checked_new_v1(frame,field_profile,100,940,dynamic_layout,1,&field_parent)==0);
  NyrtDynamicFieldValueV1 scalar={NYRT_FIELD_I64_V1,0,7,0}, seen={99,88,77,66};
  NyrtDynamicFieldValueV1 sentinel=seen;
  assert(nyrt_object_checked_dynamic_get_v1(frame,field_profile,110,field_parent,940,0,NYRT_FIELD_I64_V1,&seen)==1);
  assert(!memcmp(&seen,&sentinel,sizeof(seen)));
  assert(((NyrtFaultFrameV1*)frame)->primary.site==110);
  assert(nyrt_object_checked_dynamic_get_v1(frame,field_profile,111,field_parent,940,0,0,&seen)==1);
  assert(!memcmp(&seen,&sentinel,sizeof(seen)));
  const NyrtDynamicFieldValueV1 scalars[]={scalar,{NYRT_FIELD_BOOL_V1,0,1,0},{NYRT_FIELD_NULL_V1,0,0,0}};
  for (size_t i=0;i<3;i++) {
    assert(nyrt_object_field_outcome_init_v1(field_outcome)==0);
    if (i==0) {
      assert(nyrt_object_checked_dynamic_initialize_v1(frame,field_profile,120,field_parent,940,0,&scalars[i],NULL,field_outcome)==0);
    } else {
      assert(nyrt_object_checked_dynamic_replace_v1(frame,field_profile,120,field_parent,940,0,&scalars[i],NULL,field_outcome)==0);
    }
    assert(nyrt_object_field_outcome_dispose_v1(field_outcome)==2);
    assert(nyrt_object_checked_dynamic_get_v1(frame,field_profile,121,field_parent,940,0,scalars[i].kind,&seen)==0);
    assert(!memcmp(&seen,&scalars[i],sizeof(seen)));
    assert(nyrt_object_checked_dynamic_get_v1(frame,field_profile,121,field_parent,940,0,0,&seen)==0);
    assert(seen.kind==scalars[i].kind);
    value=777;
    assert(nyrt_object_checked_object_field_borrow_v1(frame,field_profile,121,field_parent,940,0,941,1,&value)==1 && value==777);
    if (scalars[i].kind!=NYRT_FIELD_I64_V1)
      assert(nyrt_object_checked_dynamic_get_v1(frame,field_profile,122,field_parent,940,0,NYRT_FIELD_I64_V1,&seen)==1);
    field_finish(frame,123);
  }
  assert(nyrt_object_field_outcome_init_v1(field_outcome)==0);
  NyrtDynamicFieldValueV1 invalid={NYRT_FIELD_BOOL_V1,0,2,0};
  const NyrtDynamicFieldValueV1 rejected[]={invalid,{NYRT_FIELD_EMPTY_V1,0,0,0},{7,0,1,0}};
  for (size_t i=0;i<3;i++)
    assert(nyrt_object_checked_dynamic_replace_v1(frame,field_profile,130,field_parent,940,0,&rejected[i],NULL,field_outcome)==2);
  assert(nyrt_object_checked_dynamic_initialize_v1(frame,field_profile,130,field_parent,940,0,&scalar,NULL,field_outcome)==1);
  assert(nyrt_object_checked_dynamic_replace_v1(frame,field_profile,131,field_parent,999,0,&scalar,NULL,field_outcome)==1);
  assert(nyrt_object_checked_dynamic_get_v1(frame,field_profile,132,field_parent,940,0,NYRT_FIELD_NULL_V1,&seen)==0);
  assert(nyrt_object_field_outcome_dispose_v1(field_outcome)==0);
  assert(nyrt_object_home_release_plain_i64_v1(frame,field_profile,133,field_parent,940)==1);
  assert(nyrt_object_home_release_completed_fields_v1(frame,field_profile,133,field_parent,940)==1);
  const uint32_t child_layout[]={1};
  assert(nyrt_object_checked_new_v1(frame,field_profile,140,941,child_layout,1,&child)==0);
  assert(nyrt_object_checked_field_set_v1(frame,field_profile,140,child,941,0,17)==0);
  assert(nyrt_object_checked_field_get_i64_v1(field_profile,child,941,0,&value)==0 && value==17);
  NyrtDynamicFieldValueV1 object={NYRT_FIELD_OBJECT_V1,0,child,0};
  assert(nyrt_object_field_outcome_init_v1(field_outcome)==0);
  assert(nyrt_object_checked_dynamic_replace_v1(frame,field_profile,141,field_parent,940,0,&object,NULL,field_outcome)==2);
  assert(nyrt_object_checked_dynamic_replace_v1(frame,field_profile,142,field_parent,940,0,&object,&field_child[field_profile-1],field_outcome)==0);
  field_finish(frame,143);
  assert(nyrt_object_checked_dynamic_get_v1(frame,field_profile,143,field_parent,940,0,0,&seen)==0 && seen.kind==NYRT_FIELD_OBJECT_V1);
  assert(nyrt_object_checked_object_field_borrow_v1(frame,field_profile,143,field_parent,940,0,941,1,&value)==0 && value==child);
  assert(nyrt_object_checked_object_field_borrow_v1(frame,field_profile,143,field_parent,940,0,941,0,&value)==0 && value==child);
  value=777;
  assert(nyrt_object_checked_object_field_borrow_v1(frame,field_profile,143,field_parent,940,0,941,2,&value)==2 && value==777);
  assert(nyrt_object_checked_object_field_borrow_v1(frame,field_profile,143,field_parent,940,0,942,1,&value)==1 && value==777);
  assert(nyrt_object_field_outcome_init_v1(field_outcome)==0);
  assert(nyrt_object_checked_dynamic_replace_v1(frame,field_profile,144,field_parent,940,0,&object,&field_child[field_profile-1],field_outcome)==1);
  scalar.value=42;
  assert(nyrt_object_checked_dynamic_replace_v1(frame,field_profile,150,field_parent,940,0,&scalar,NULL,field_outcome)==0);
  assert(nyrt_object_field_outcome_end_v1(frame,160,field_outcome)==1);
  assert(field_end_count==1 && ((NyrtFaultFrameV1*)frame)->primary.site==110);
  assert(nyrt_object_checked_dynamic_get_v1(frame,field_profile,160,field_parent,940,0,NYRT_FIELD_I64_V1,&seen)==0 && seen.value==42);
  assert(nyrt_object_field_outcome_end_v1(frame,161,field_outcome)==2);
  assert(nyrt_object_field_outcome_dispose_v1(field_outcome)==0);
  value=777; assert(nyrt_object_checked_field_get_i64_v1(field_profile,child,941,0,&value)==2 && value==777);
  /* Independent Text preparation transfers an existing generation/token pair. */
  NyrtStringOperandV1 literal={NYRT_STRING_STATIC_TEXT_V1,0,(const uint8_t*)"abc",3,0,0,0};
  NyrtOwnedStringV1 text_pair={0};
  assert(nyrt_string_checked_materialize_v1(frame,170,&literal,&text_pair)==0);
  NyrtDynamicFieldValueV1 text_value={NYRT_FIELD_TEXT_V1,0,(int64_t)text_pair.handle,text_pair.token};
  assert(nyrt_object_field_outcome_init_v1(field_outcome)==0);
  assert(nyrt_object_checked_dynamic_replace_v1(frame,field_profile,171,field_parent,999,0,&text_value,&field_text[field_profile-1],field_outcome)==1);
  NyrtStringOperandV1 borrowed={NYRT_STRING_OWNED_TEXT_V1,0,NULL,0,text_pair.handle,text_pair.token,0};
  assert(nyrt_string_code_point_count_v1(&borrowed,&value)==0 && value==3);
  assert(nyrt_object_checked_dynamic_replace_v1(frame,field_profile,173,field_parent,940,0,&text_value,&field_text[field_profile-1],field_outcome)==0);
  field_finish(frame,174);
  assert(nyrt_object_checked_dynamic_get_v1(frame,field_profile,175,field_parent,940,0,NYRT_FIELD_TEXT_V1,&seen)==0);
  assert(seen.value==text_value.value && seen.token==text_value.token);
  assert(nyrt_object_field_outcome_init_v1(field_outcome)==0);
  assert(nyrt_object_checked_dynamic_take_v1(frame,field_profile,176,field_parent,940,0,field_outcome)==0);
  field_finish(frame,177);
  assert(nyrt_string_code_point_count_v1(&borrowed,&value)==2);
  /* Direct Array Home uses the existing source-selected release owner. */
  int64_t array=0; assert(nyrt_array_checked_new_v1(frame,180,&array)==0);
  assert(nyrt_array_checked_claim_v1(frame,181,array,NYRT_ARRAY_ELEMENT_I64_V1)==0);
  assert(nyrt_array_checked_empty_end_v1(frame,181,array)==2); /* claimed is not bare */
  NyrtDynamicFieldValueV1 array_value={NYRT_FIELD_ARRAY_V1,0,array,0};
  assert(nyrt_object_field_outcome_init_v1(field_outcome)==0);
  assert(nyrt_object_checked_dynamic_replace_v1(frame,field_profile,182,field_parent,940,0,&array_value,&field_array[field_profile-1],field_outcome)==0);
  field_finish(frame,183);
  assert(nyrt_object_checked_dynamic_get_v1(frame,field_profile,184,field_parent,940,0,NYRT_FIELD_ARRAY_V1,&seen)==0 && seen.value==array);
  assert(nyrt_object_field_outcome_init_v1(field_outcome)==0);
  assert(nyrt_object_checked_dynamic_take_v1(frame,field_profile,185,field_parent,940,0,field_outcome)==0);
  field_finish(frame,186);
  assert(nyrt_array_checked_append_i64_v1(frame,187,array,1)==2);
  /* Unclaimed empty residence carries its own checked End choice. */
  assert(nyrt_array_checked_new_v1(frame,188,&array)==0);
  array_value.value=array;
  assert(nyrt_object_field_outcome_init_v1(field_outcome)==0);
  assert(nyrt_object_checked_dynamic_replace_v1(frame,field_profile,188,field_parent,940,0,&array_value,&field_empty_array[field_profile-1],field_outcome)==0);
  field_finish(frame,188);
  assert(nyrt_object_field_outcome_init_v1(field_outcome)==0);
  assert(nyrt_object_checked_dynamic_take_v1(frame,field_profile,189,field_parent,940,0,field_outcome)==0);
  field_finish(frame,189);
  assert(nyrt_array_checked_empty_end_v1(frame,189,array)==2); /* already consumed */
  /* Nullable object residence retains the exact class End while Null stays
   * non-owning; the same descriptor ends an Object on the other alternative. */
  NyrtDynamicFieldValueV1 nullable_null={NYRT_FIELD_NULL_V1,0,0,0};
  assert(nyrt_object_field_outcome_init_v1(field_outcome)==0);
  assert(nyrt_object_checked_dynamic_initialize_v1(frame,field_profile,190,field_parent,940,0,
      &nullable_null,&field_nullable_child[field_profile-1],field_outcome)==0);
  field_finish(frame,191);
  assert(nyrt_object_checked_object_field_borrow_v1(frame,field_profile,191,field_parent,940,0,941,1,&value)==0 && value==0);
  value=777;
  assert(nyrt_object_checked_object_field_borrow_v1(frame,field_profile,191,field_parent,940,0,941,0,&value)==1 && value==777);
  value=777;
  assert(nyrt_object_checked_object_field_borrow_v1(frame,field_profile,191,field_parent,940,0,942,1,&value)==1 && value==777);
  assert(nyrt_object_field_outcome_init_v1(field_outcome)==0);
  assert(nyrt_object_checked_dynamic_take_v1(frame,field_profile,192,field_parent,940,0,field_outcome)==0);
  field_finish(frame,192);
  assert(nullable_object_null_ends==1 && nullable_object_value_ends==0);
  assert(nyrt_object_checked_new_v1(frame,field_profile,193,941,child_layout,1,&child)==0);
  assert(nyrt_object_checked_field_set_v1(frame,field_profile,194,child,941,0,17)==0);
  NyrtDynamicFieldValueV1 nullable_object={NYRT_FIELD_OBJECT_V1,0,child,0};
  assert(nyrt_object_field_outcome_init_v1(field_outcome)==0);
  assert(nyrt_object_checked_dynamic_initialize_v1(frame,field_profile,195,field_parent,940,0,
      &nullable_object,&field_nullable_child[field_profile-1],field_outcome)==0);
  field_finish(frame,196);
  assert(nyrt_object_field_outcome_init_v1(field_outcome)==0);
  assert(nyrt_object_checked_dynamic_take_v1(frame,field_profile,197,field_parent,940,0,field_outcome)==0);
  field_finish(frame,197);
  assert(nullable_object_null_ends==1 && nullable_object_value_ends==1);
  if (field_profile==1) {
    /* Stable Map placement moves only after destination validation. Reuse the
     * complete child callback to exercise postcommit Fault without rollback. */
    assert(nyrt_map_storage_init_v1(map)==0);
    assert(nyrt_map_checked_new_v1(frame,1,190,map)==0);
    assert(nyrt_object_checked_new_v1(frame,1,190,932,child_layout,1,&child)==0);
    assert(nyrt_map_key_init_v1(key)==0);
    assert(nyrt_map_key_prepare_utf8_v1(frame,190,key,(const uint8_t*)"child",5)==0);
    assert(nyrt_map_outcome_init_v1(out)==0);
    assert(nyrt_map_checked_install_indexed_end_v1(frame,1,190,map,key,child,932,&map_child,out)==0);
    assert(nyrt_map_outcome_end_v1(frame,190,out)==0);
    assert(nyrt_map_outcome_dispose_v1(out)==0);
    assert(nyrt_map_key_dispose_v1(key)==0);
    assert(nyrt_object_field_outcome_init_v1(field_outcome)==0);
    assert(nyrt_object_checked_map_field_install_v1(frame,1,190,field_parent,999,0,map,field_outcome)==1);
    assert(nyrt_map_storage_dispose_v1(map)==2); /* rejected: caller still owns */
    assert(nyrt_object_checked_map_field_install_v1(frame,1,190,field_parent,940,0,map,field_outcome)==0);
    assert(nyrt_map_storage_dispose_v1(map)==0); /* moved: source is Unissued */
    field_finish(frame,190);
    void *stable=NULL, *unchanged=(void*)1;
    assert(nyrt_object_checked_map_field_borrow_v1(frame,1,190,field_parent,999,0,&unchanged)==1 && unchanged==(void*)1);
    assert(nyrt_object_checked_map_field_borrow_v1(frame,1,190,field_parent,940,0,&stable)==0 && stable && stable!=map);
    assert(nyrt_map_checked_has_v1(frame,190,stable,(const uint8_t*)"child",5,&value)==0 && value==1);
    assert(nyrt_map_checked_borrow_indexed_v1(frame,1,190,stable,(const uint8_t*)"child",5,932,&value)==0 && value==child);
    int64_t field_snapshot=777;
    assert(nyrt_object_checked_map_field_keys_v1(frame,2,190,field_parent,940,0,&field_snapshot)==2 && field_snapshot==777);
    assert(nyrt_object_checked_map_field_keys_v1(frame,1,190,field_parent,999,0,&field_snapshot)==1 && field_snapshot==777);
    assert(nyrt_object_checked_map_field_keys_v1(frame,1,190,field_parent,940,0,NULL)==2);
    assert(nyrt_object_checked_map_field_keys_v1(frame,1,190,field_parent,940,0,&field_snapshot)==0);
    assert(array_length(field_snapshot)==1);
    /* Fused field presence borrows both static and leased Text; it publishes
     * no Map view and does not acquire or consume the input Text pair. */
    NyrtStringOperandV1 map_key={NYRT_STRING_STATIC_TEXT_V1,0,(const uint8_t*)"child",5,0,0,0};
    assert(nyrt_object_checked_map_field_has_v1(frame,1,190,field_parent,940,0,&map_key,&value)==0 && value==1);
    assert(nyrt_object_checked_map_field_get_v1(frame,1,190,field_parent,940,0,&map_key,932,&value)==0 && value==child);
    NyrtOwnedStringV1 map_key_pair={0};
    assert(nyrt_string_checked_materialize_v1(frame,190,&map_key,&map_key_pair)==0);
    NyrtStringOperandV1 map_key_loan={NYRT_STRING_OWNED_TEXT_V1,0,NULL,0,map_key_pair.handle,map_key_pair.token,0};
    assert(nyrt_object_checked_map_field_has_v1(frame,1,190,field_parent,940,0,&map_key_loan,&value)==0 && value==1);
    assert(nyrt_object_checked_map_field_get_v1(frame,1,190,field_parent,940,0,&map_key_loan,932,&value)==0 && value==child);
    assert(nyrt_string_code_point_count_v1(&map_key_loan,&value)==0 && value==5);
    /* A field-entry install must retain caller Home on every precommit error,
     * then expose the new child BEFORE detached old End (which Faults here).
     * Reuse the leased Text: install must neither consume nor materialize it. */
    int64_t replacement=0, old_child=child;
    assert(nyrt_object_checked_new_v1(frame,1,190,932,child_layout,1,&replacement)==0);
    assert(nyrt_object_checked_field_set_v1(frame,1,190,replacement,932,0,73)==0);
    assert(nyrt_map_outcome_init_v1(out)==0);
    NyrtStringOperandV1 wrong_key={NYRT_STRING_NORMAL_INTEGER_V1,0,NULL,0,0,0,7};
    assert(nyrt_object_checked_map_field_install_indexed_v1(frame,2,190,field_parent,940,0,&map_key_loan,replacement,932,&map_child,out)==2);
    assert(nyrt_object_checked_map_field_install_indexed_v1(frame,1,190,field_parent,999,0,&wrong_key,replacement,932,&map_child,out)==1);
    assert(nyrt_object_checked_map_field_install_indexed_v1(frame,1,190,field_parent,940,0,&wrong_key,replacement,932,&map_child,out)==2);
    assert(nyrt_object_checked_map_field_install_indexed_v1(frame,1,190,field_parent,940,0,&map_key_loan,replacement,932,&wrong_map_child,out)==2);
    assert(nyrt_object_checked_map_field_install_indexed_v1(frame,1,190,field_parent,940,0,&map_key_loan,replacement,933,&wrong_map_child,out)==1);
    assert(nyrt_object_checked_map_field_install_indexed_v1(frame,1,190,field_parent,940,0,&map_key_loan,replacement,932,&map_child,(void*)&map_key_loan)==2);
    assert(nyrt_object_checked_field_get_i64_v1(1,replacement,932,0,&value)==0 && value==73);
    assert(nyrt_object_checked_map_field_get_v1(frame,1,190,field_parent,940,0,&map_key_loan,932,&value)==0 && value==old_child);
    assert(nyrt_object_checked_map_field_install_indexed_v1(frame,1,190,field_parent,940,0,&map_key_loan,replacement,932,&map_child,out)==0);
    assert(complete_map_ends==1); /* install alone never Ends the old child */
    assert(nyrt_object_checked_field_get_i64_v1(1,old_child,932,0,&value)==0);
    assert(nyrt_object_checked_map_field_get_v1(frame,1,190,field_parent,940,0,&map_key_loan,932,&value)==0 && value==replacement);
    complete_map=stable;
    assert(nyrt_map_outcome_dispose_v1(out)==2);
    assert(nyrt_map_outcome_end_v1(frame,190,out)==1);
    assert(complete_map_ends==2);
    assert(nyrt_map_outcome_end_v1(frame,190,out)==2);
    assert(nyrt_map_outcome_dispose_v1(out)==0);
    assert(nyrt_object_checked_field_get_i64_v1(1,old_child,932,0,&value)==2);
    assert(nyrt_object_checked_map_field_get_v1(frame,1,190,field_parent,940,0,&map_key_loan,932,&value)==0 && value==replacement);
    assert(nyrt_string_code_point_count_v1(&map_key_loan,&value)==0 && value==5);
    child=replacement;

    assert(nyrt_string_checked_end_v1(frame,190,map_key_pair.handle,map_key_pair.token)==0);
    value=777;
    assert(nyrt_object_checked_map_field_has_v1(frame,1,190,field_parent,940,0,&map_key_loan,&value)==2 && value==777);
    assert(nyrt_object_checked_map_field_get_v1(frame,1,190,field_parent,940,0,&map_key_loan,932,&value)==2 && value==777);
    NyrtStringOperandV1 malformed={NYRT_STRING_NORMAL_INTEGER_V1,0,NULL,0,0,0,7};
    assert(nyrt_object_checked_map_field_has_v1(frame,1,190,field_parent,940,0,&malformed,&value)==2 && value==777);
    assert(nyrt_object_checked_map_field_has_v1(frame,1,190,field_parent,999,0,&malformed,&value)==1 && value==777);
    assert(nyrt_object_checked_map_field_get_v1(frame,1,190,field_parent,999,0,&malformed,932,&value)==1 && value==777);
    assert(nyrt_object_checked_map_field_get_v1(frame,1,190,field_parent,940,0,&malformed,932,&value)==2 && value==777);
    assert(nyrt_object_checked_map_field_has_v1(frame,2,190,field_parent,940,0,&map_key,&value)==2 && value==777);
    assert(nyrt_object_checked_map_field_has_v1(frame,1,190,field_parent,940,0,&map_key,(int64_t*)&map_key)==2);
    assert(nyrt_object_checked_map_field_get_v1(frame,1,190,field_parent,940,0,&map_key,932,(int64_t*)&map_key)==2);
    assert(nyrt_object_checked_map_field_get_v1(frame,2,190,field_parent,940,0,&map_key,932,&value)==2 && value==777);
    assert(nyrt_object_checked_map_field_get_v1(frame,1,190,field_parent,940,0,&map_key,0,&value)==2 && value==777);
    assert(nyrt_object_checked_map_field_get_v1(frame,1,190,field_parent,940,0,&map_key,933,&value)==1 && value==777);
    map_key.bytes=(const uint8_t*)"absent"; map_key.len=6;
    assert(nyrt_object_checked_map_field_has_v1(frame,1,190,field_parent,940,0,&map_key,&value)==0 && value==0);
    assert(nyrt_object_checked_map_field_get_v1(frame,1,190,field_parent,940,0,&map_key,932,&value)==0 && value==0);

    assert(nyrt_map_checked_has_v1(frame,190,stable,(const uint8_t*)"absent",6,&value)==0 && value==0);
    assert(nyrt_map_checked_borrow_indexed_v1(frame,1,190,stable,(const uint8_t*)"absent",6,932,&value)==0 && value==0);
    value=777;
    assert(nyrt_map_checked_borrow_indexed_v1(frame,1,190,stable,(const uint8_t*)"child",5,933,&value)==1 && value==777);
    assert(nyrt_map_checked_borrow_indexed_v1(frame,1,190,stable,(const uint8_t*)"child",5,0,&value)==2 && value==777);
    const uint8_t invalid_utf8[]={0xff};
    assert(nyrt_map_checked_has_v1(frame,190,stable,invalid_utf8,1,&value)==2 && value==777);
    assert(nyrt_map_checked_borrow_indexed_v1(frame,1,190,stable,invalid_utf8,1,932,&value)==2 && value==777);
    assert(nyrt_map_checked_has_v1(frame,190,stable,(const uint8_t*)"child",5,(int64_t*)stable)==2);
    /* Raw handle bits never become an owned indexed residence. Both payload
     * kinds still count as present; reads preserve the real child's sole End. */
    for (uint32_t kind=NYRT_MAP_VALUE_I64; kind<=NYRT_MAP_VALUE_BORROWED_HANDLE; kind+=2) {
      assert(nyrt_map_key_init_v1(key)==0);
      assert(nyrt_map_key_prepare_utf8_v1(frame,190,key,(const uint8_t*)"snapshot",8)==0);
      assert(nyrt_map_outcome_init_v1(out)==0);
      assert(nyrt_map_checked_install_value_v1(frame,1,190,stable,key,kind,child,out)==0);
      assert(nyrt_map_outcome_end_v1(frame,190,out)==0);
      assert(nyrt_map_outcome_dispose_v1(out)==0);
      assert(nyrt_map_key_dispose_v1(key)==0);
      assert(nyrt_map_checked_has_v1(frame,190,stable,(const uint8_t*)"snapshot",8,&value)==0 && value==1);
      value=777;
      assert(nyrt_map_checked_borrow_indexed_v1(frame,1,190,stable,(const uint8_t*)"snapshot",8,932,&value)==1 && value==777);
      map_key.bytes=(const uint8_t*)"snapshot"; map_key.len=8;
      assert(nyrt_object_checked_map_field_get_v1(frame,1,190,field_parent,940,0,&map_key,932,&value)==1 && value==777);
    }
    seen=sentinel;
    assert(nyrt_object_checked_dynamic_get_v1(frame,1,190,field_parent,940,0,0,&seen)==1);
    assert(!memcmp(&seen,&sentinel,sizeof(seen))); /* no generic raw-pointer escape */
    assert(nyrt_object_field_outcome_init_v1(field_outcome)==0);
    assert(nyrt_object_checked_map_field_install_v1(frame,1,190,field_parent,940,0,stable,field_outcome)==1);
    assert(nyrt_map_storage_dispose_v1(stable)==2); /* borrowed same slot cannot rehome */
    assert(nyrt_map_storage_init_v1(map)==0);
    assert(nyrt_map_checked_new_v1(frame,1,190,map)==0);
    assert(nyrt_object_checked_map_field_install_v1(frame,1,190,field_parent,940,0,map,field_outcome)==1);
    assert(nyrt_map_checked_end_v1(frame,190,map)==0); /* occupied destination kept caller Home */
    assert(nyrt_map_storage_dispose_v1(map)==0);
    scalar.value=42;
    assert(nyrt_object_checked_dynamic_replace_v1(frame,1,190,field_parent,940,0,&scalar,NULL,field_outcome)==0);
    complete_map=stable;
    assert(nyrt_object_field_outcome_end_v1(frame,190,field_outcome)==1);
    assert(complete_map_ends==3);
    assert(nyrt_object_field_outcome_end_v1(frame,190,field_outcome)==2);
    assert(nyrt_object_field_outcome_dispose_v1(field_outcome)==0);
    assert(nyrt_object_checked_dynamic_get_v1(frame,1,190,field_parent,940,0,NYRT_FIELD_I64_V1,&seen)==0 && seen.value==42);
    assert(array_length(field_snapshot)==1); /* replacement ended the Map */
    assert(nyrt_array_checked_text_end_v1(frame,190,field_snapshot)==0);
    value=777;
    assert(nyrt_object_checked_field_get_i64_v1(1,child,932,0,&value)==2 && value==777);
    assert(nyrt_object_field_outcome_init_v1(field_outcome)==0);
    assert(nyrt_object_checked_dynamic_take_v1(frame,1,190,field_parent,940,0,field_outcome)==0);
    field_finish(frame,190);
  }
  assert(nyrt_object_home_release_completed_fields_v1(frame,field_profile,190,field_parent,940)==0);
  assert(nyrt_fault_frame_dispose_v1(frame)==0);
  free(field_outcome);
  free(frame); free(map); free(key); free(out);
  printf("checked field C ABI profile=%u: tagged replacement, detached End and disposal passed%s\n",
      field_profile,field_profile==1 ? " (Map also checked)" : "");
  return 0;
}
