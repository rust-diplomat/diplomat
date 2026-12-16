#ifndef free_functions_H
#define free_functions_H

#include <stdio.h>
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
#include "diplomat_runtime.h"

#include "diplomat_feature_tests_import/TestEnum.d.h"
#include "diplomat_feature_tests_import/TestOpaque.d.h"
#include "diplomat_feature_tests_import/TestStruct.d.h"





typedef struct Callback_diplomat_external_free_callback_holder_f_result { bool is_ok;} Callback_diplomat_external_free_callback_holder_f_result;

typedef struct Callback_diplomat_external_free_callback_holder_f {
    const void* data;
    Callback_diplomat_external_free_callback_holder_f_result (*run_callback)(const void*);
    void (*destructor)(const void*);
} Callback_diplomat_external_free_callback_holder_f;

int32_t namespace_free_func_test(int32_t x);

bool namespace_nested_ns_fn(bool x);

void diplomat_external_free_callback_holder(Callback_diplomat_external_free_callback_holder_f f_cb_wrap);

void diplomat_external_test_enum_import(TestEnum t, int32_t i);

void diplomat_external_test_import(TestStruct t, int32_t x);

void diplomat_external_test_opaque_import(const TestOpaque* t, int32_t z);





#endif // free_functions_H
