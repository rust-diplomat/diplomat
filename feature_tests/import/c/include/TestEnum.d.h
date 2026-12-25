#ifndef TestEnum_D_H
#define TestEnum_D_H

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include "diplomat_runtime.h"





typedef enum TestEnum {
  TestEnum_One = 1,
  TestEnum_Two = 2,
  TestEnum_Three = 3,
} TestEnum;

typedef struct TestEnum_option {union { TestEnum ok; }; bool is_ok; } TestEnum_option;



#endif // TestEnum_D_H
