#ifndef ImportedTrait_D_H
#define ImportedTrait_D_H

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include "diplomat_runtime.h"





typedef struct ImportedTrait_VTable {
    void (*destructor)(const void*);
    size_t SIZE; size_t ALIGNMENT;
    int32_t (*run_return_i32_callback)(void*);
} ImportedTrait_VTable;

typedef struct DiplomatTraitStruct_ImportedTrait {
    void* data;
    ImportedTrait_VTable vtable;
} DiplomatTraitStruct_ImportedTrait;

static void general_destructor(const void* data) {
    // TODO
}

const size_t ImportedTrait_DATA_SIZE = 0;
const size_t ImportedTrait_DATA_ALIGNMENT = 0;




#endif // ImportedTrait_D_H
