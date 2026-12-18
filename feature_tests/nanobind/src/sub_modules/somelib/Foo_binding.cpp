#include "diplomat_nanobind_common.hpp"


#include "BorrowedFields.hpp"
#include "BorrowedFieldsWithBounds.hpp"
#include "Foo.hpp"

namespace somelib {
void add_Foo_binding(nb::module_ mod) {
    PyType_Slot somelib_Foo_slots[] = {
        {Py_tp_free, (void *)somelib::Foo::operator delete },
        {Py_tp_dealloc, (void *)diplomat_tp_dealloc},
        {0, nullptr}};
    
    nb::class_<somelib::Foo> opaque(mod, "Foo", nb::type_slots(somelib_Foo_slots));
    opaque
        .def(nb::new_(std::move(maybe_op_unwrap(&somelib::Foo::new_))), "x"_a, nb::keep_alive<1, 2>())
        .def("as_returning", &somelib::Foo::as_returning, nb::keep_alive<0, 1>())
        .def_prop_ro("bar", std::move(maybe_op_unwrap(&somelib::Foo::get_bar)), nb::keep_alive<0, 1>())
        .def_static("extract_from_bounds", std::move(maybe_op_unwrap(&somelib::Foo::extract_from_bounds)), "bounds"_a, "another_string"_a, nb::keep_alive<0, 1>(), nb::keep_alive<0, 2>(), "Test that the extraction logic correctly pins the right fields")
        .def_static("extract_from_fields", std::move(maybe_op_unwrap(&somelib::Foo::extract_from_fields)), "fields"_a, nb::keep_alive<0, 1>())
        .def_static("new_opt", maybe_none_wrap(std::move(maybe_op_unwrap(&somelib::Foo::new_opt))), "x"_a= nb::none(), nb::keep_alive<0, 1>())
        .def_static("new_static", std::move(maybe_op_unwrap(&somelib::Foo::new_static)), "x"_a);
}

} 