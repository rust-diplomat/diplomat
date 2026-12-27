#ifndef TestStruct_D_H
#define TestStruct_D_H

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include "diplomat_runtime.h"





typedef struct TestStruct {
  int32_t x;
  int32_t y;
} TestStruct;

typedef struct TestStruct_option {union { TestStruct ok; }; bool is_ok; } TestStruct_option;



#endif // TestStruct_D_H
