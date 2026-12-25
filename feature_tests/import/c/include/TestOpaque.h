#ifndef TestOpaque_H
#define TestOpaque_H

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include "diplomat_runtime.h"


#include "TestOpaque.d.h"






TestOpaque* TestOpaque_new(int32_t z);

void TestOpaque_destroy(TestOpaque* self);





#endif // TestOpaque_H
