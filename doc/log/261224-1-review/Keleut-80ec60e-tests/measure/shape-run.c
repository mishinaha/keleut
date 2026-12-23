#include "rtcore.h"
#include <stdlib.h>
#include <stdio.h>
static krt_shapes *make(uint32_t ns, uint32_t nl) {
  return krt_shapes_init(calloc(1,krt_shapes_bytes(ns,nl)),ns,nl);
}
int main(int argc,char **argv) {
  uint32_t ns=64,nl=256,pos=0,id=0;
  int split=argc>1;
  krt_shapes *table=make(ns,nl);
  for(uint32_t i=0;i<4001;i++){
    uint32_t next=krt_shape_extend(table,id,1,&pos);
    if (next==KRT_SHAPE_FULL){
      if (!split || krt_shapes_count(table)==ns) ns*=2;
      if (!split || krt_shapes_labels_used(table)+i+1>nl) nl*=2;
      krt_shapes *new=make(ns,nl);
      if(!new||krt_shapes_copy(new,table))return 2;
      free(table);table=new;
      next=krt_shape_extend(table,id,1,&pos);
    }
    if (next!=i+1 || pos!=0)return 3;
    id=next;
  }
  printf("used %u / %u cap %u / %u alloc %zu\n", krt_shapes_count(table),krt_shapes_labels_used(table),ns,nl,krt_shapes_bytes(ns,nl));
  free(table);
}
