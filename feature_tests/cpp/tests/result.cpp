#include <iostream>
#include <type_traits>
#include "../include/ResultOpaque.hpp"
#include "../include/ErrorEnum.hpp"
#include "../include/ErrorStruct.hpp"
#include "assert.hpp"

using namespace somelib;

struct NonTrivial{
    explicit NonTrivial(int i) {}
    NonTrivial(const NonTrivial&) {}; // non-default, but still callable
    NonTrivial(NonTrivial&&) = default;
};

// Ok and Err are only built explicitly, a result still converts from either of them
static_assert(!std::is_convertible_v<int, diplomat::Ok<int>>);
static_assert(!std::is_convertible_v<const int&, diplomat::Ok<int>>);
static_assert(!std::is_convertible_v<int, diplomat::Err<int>>);
static_assert(!std::is_convertible_v<const int&, diplomat::Err<int>>);
static_assert(std::is_convertible_v<diplomat::Ok<int>, diplomat::result<int, bool>>);
static_assert(std::is_convertible_v<diplomat::Err<bool>, diplomat::result<int, bool>>);

int main(int argc, char *argv[])
{
    std::unique_ptr<ResultOpaque> r;
    std::unique_ptr<ResultOpaque> r2 = ResultOpaque::new_(5).ok().value();
    r2->assert_integer(5);
    auto foo = ResultOpaque::new_failing_foo().err().value();
    simple_assert_eq("foo error", (int)foo.AsFFI(), (int)ErrorEnum(ErrorEnum::Foo).AsFFI());

    auto bar = ResultOpaque::new_failing_bar().err().value();
    simple_assert_eq("bar error", (int)bar.AsFFI(), (int)ErrorEnum(ErrorEnum::Bar).AsFFI());

    auto unit_err = ResultOpaque::new_failing_unit();
    simple_assert("unit error", unit_err.is_err())

    auto struc = ResultOpaque::new_failing_struct(109).err().value();
    simple_assert_eq("struct error", struc.i, 109);

    auto integer = ResultOpaque::new_int(109).ok().value();
    simple_assert_eq("int ok", integer, 109);

    auto in_err = ResultOpaque::new_in_err(198).err().value();
    in_err->assert_integer(198);

    auto in_enum_err = ResultOpaque::new_in_enum_err(989).err().value();
    in_enum_err->assert_integer(989);

    auto str_result = r2->takes_str("fish").ok();
    simple_assert_eq("Did not return a chaining value correctly", &str_result.value().get(), r2.get());

    // check r and l value construction
    auto trivial_lvalue = diplomat::Ok(std::monostate());
    auto trivial_v = std::monostate();
    auto trivial_rvalue = diplomat::Ok(trivial_v); //trivial type, implicit copy allowed

    auto complex_lvalue = diplomat::Ok(NonTrivial(1));
    auto complex_v = NonTrivial(2);
    // non-trivial type, copying not allowed
    //auto complex_rvalue = diplomat::Ok(complex_v); // This is expected to fail compilation

    auto result_option_some = somelib::ErrorStruct::returns_result_option(true);
    auto result_option_out = std::move(result_option_some).ok().value();
    simple_assert_eq("Result of Option of Struct", result_option_out.value().j, 125);

    auto result_option_none = somelib::ErrorStruct::returns_result_option(false);
    simple_assert("Result of Option of Struct", !std::move(result_option_none).ok().value().has_value());
}
