#include <iostream>
#include "../include/BorrowedFieldsReturning.hpp"
#include "../include/Foo.hpp"
#include "../include/OptionOpaqueChar.hpp"
#include "../include/OptionOpaque.hpp"
#include "../include/OptionStruct.hpp"
#include "assert.hpp"

using namespace somelib;

int main(int argc, char *argv[])
{

    std::unique_ptr<OptionOpaque> o = OptionOpaque::new_(1415);
    o->assert_integer(1415);

    o = OptionOpaque::new_none();
    simple_assert("new_none() returns None", !o);

    OptionStruct s = OptionOpaque::new_struct();
    s.a->assert_integer(101);
    s.b->assert_char(U'餐');
    simple_assert_eq("correct struct returned", s.c, 904);
    s.d->assert_integer(926535);

    s = OptionOpaque::new_struct_nones();

    simple_assert("new_struct_nones() returns None", !s.a);
    simple_assert("new_struct_nones() returns None", !s.b);
    simple_assert_eq("correct struct returned", s.c, 908);

    o = OptionOpaque::new_(1415);
    simple_assert("option_opaque_argument detects an argument", OptionOpaque::option_opaque_argument(o.get()));
    simple_assert("option_opaque_argument accepts nullptr", !OptionOpaque::option_opaque_argument(nullptr));
    simple_assert("option_opaque_argument defaults to nullptr", !OptionOpaque::option_opaque_argument());

    auto defaulted_enum = OptionOpaque::option_enum_argument(OptionEnum::Foo);
    simple_assert("option_enum_argument accepts a value", defaulted_enum && defaulted_enum.value() == OptionEnum::Foo);
    simple_assert("option_enum_argument accepts nullopt", !OptionOpaque::option_enum_argument(std::nullopt));
    simple_assert("option_enum_argument defaults to nullopt", !OptionOpaque::option_enum_argument());

    auto opt_u8 = OptionOpaque::accepts_option_u8(std::nullopt, 123);
    simple_assert("accepts_option_u8 is idempotent", !opt_u8.has_value());
    opt_u8 = OptionOpaque::accepts_option_u8(5, 123);
    simple_assert("accepts_option_u8 is idempotent", opt_u8.value() == 5);
    auto opt_enum = OptionOpaque::accepts_option_enum(std::nullopt, 123);
    simple_assert("accepts_option_enum is idempotent", !opt_enum.has_value());
    opt_enum = OptionOpaque::accepts_option_enum(OptionEnum::Foo, 123);
    simple_assert("accepts_option_enum is idempotent", opt_enum.value() == OptionEnum::Foo);
    auto opt_struct = OptionOpaque::accepts_option_input_struct(std::nullopt, 123);
    simple_assert("accepts_option_input_struct is idempotent", !opt_struct.has_value());
    opt_struct = OptionOpaque::accepts_option_input_struct(std::optional<OptionInputStruct>({std::optional(1), std::nullopt, std::optional(OptionEnum::Foo)}), 123);
    simple_assert("accepts_option_input_struct is idempotent", opt_struct.value().a == 1);
    simple_assert("accepts_option_input_struct is idempotent", !opt_struct.value().b.has_value());
    simple_assert("accepts_option_input_struct is idempotent", opt_struct.value().c == OptionEnum::Foo);

    opt_struct = OptionOpaque::returns_option_input_struct();
    simple_assert("returns_option_input_struct returns the right values", opt_struct.value().a == 6);
    simple_assert("returns_option_input_struct returns the right values", !opt_struct.value().b.has_value());
    simple_assert("returns_option_input_struct returns the right values", opt_struct.value().c == OptionEnum::Bar);

    using namespace std::string_view_literals;

    std::array<diplomat::string_view_for_slice, 2> string_array{"string1"sv, "string2"sv};
    diplomat::string_view_span arg{string_array};
    auto str_slice_result = OptionOpaque::accepts_option_str_slice(std::make_optional(std::move(arg)), 123);
    simple_assert("option_str_slice functions", str_slice_result);

    simple_assert_eq("Optional string param (Some)", OptionOpaque::accepts_option_str(std::make_optional("accepts optional string!"), 123), 24);
    simple_assert_eq("Optional string param (None)", OptionOpaque::accepts_option_str(std::nullopt, 123), 0);

    constexpr uint32_t array[]{1, 2, 3, 4};
    simple_assert_eq("Optional primitive param (Some)", OptionOpaque::accepts_option_primitive(std::make_optional(diplomat::span{array, 4}), 123), 10);
    simple_assert_eq("Optional primitive param (None)", OptionOpaque::accepts_option_primitive(std::nullopt, 123), -1);

    simple_assert("Foo::new_opt(nullopt) returns None", !Foo::new_opt(std::nullopt));
    auto foo_opt = Foo::new_opt(std::make_optional("borrowed optional"sv));
    simple_assert("Foo::new_opt(Some) returns Some", static_cast<bool>(foo_opt));
    simple_assert_eq("Foo::new_opt borrows string", foo_opt->as_returning().bytes, "borrowed optional"sv);
}
