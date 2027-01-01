#pragma once

#include <nanobind/nanobind.h>
#include <nanobind/operators.h>
#include <nanobind/stl/unique_ptr.h>
#include <nanobind/stl/string_view.h>
#include <nanobind/stl/string.h>
#include <nanobind/stl/optional.h>
#include <nanobind/stl/vector.h>
#include <nanobind/stl/bind_vector.h>
#include <nanobind/stl/tuple.h>
#include <nanobind/stl/detail/nb_list.h>
#include <nanobind/stl/function.h>
#include <nanobind/ndarray.h>
#include <../src/nb_internals.h>  // Required for shimming
#include "diplomat_runtime.hpp"
#include "diplomat_ffi_errors.hpp"

extern PyObject* last_ffi_error;

namespace nb = nanobind;
using namespace nb::literals;

void swap_ffi_error(PyObject* ffi_error);
void set_ffi_error(PyObject* exception, const char* msg);

namespace nanobind::detail
{
    // Nanobind does not ship with support for casting char32_t, which seems to be an oversight.
    // Remove this block when upstream support is added
    template <>
    struct type_caster<char32_t>
    {
        using Value = char32_t;
        Value value;
        Py_ssize_t size;
        static constexpr auto Name = const_name("str");
        template <typename T>
        using Cast = char32_t;

        bool from_python(handle src, uint8_t, cleanup_list *) noexcept
        {
            // None maps to the default-initialized char '\0', mirroring C struct
            // zero-initialization, instead of leaving a dangling Python error.
            if (src.is_none())
            {
                value = U'\0';
                size = 1;
                return true;
            }
            value = PyUnicode_ReadChar(src.ptr(), 0);
            if (!value)
            {
                PyErr_Clear();
                return false;
            }
            size = PyUnicode_GetLength(src.ptr());
            return true;
        }

        static handle from_cpp(const char32_t *value, rv_policy,
                               cleanup_list *) noexcept
        {
            if (value == nullptr)
            {
                PyObject *result = Py_None;
                Py_INCREF(result);
                return result;
            }
            size_t len = 0;
            const char32_t *str = value;
            while (*str != U'\0')
            {
                len++;
                str++;
            }
            return PyUnicode_DecodeUTF32(reinterpret_cast<const char *>(value), len * 4, nullptr, nullptr);
        }

        static handle from_cpp(char32_t value, rv_policy, cleanup_list *) noexcept
        {
            return PyUnicode_DecodeUTF32(reinterpret_cast<const char *>(&value), 4, nullptr, nullptr);
        }

        template <typename T_>
        NB_INLINE bool can_cast() const noexcept
        {
            // size == 1 means exactly one code point was read (incl. '\0' from None);
            // the read-failure sentinel leaves size == 0, so it is rejected here.
            return (size == 1);
        }

        explicit operator char32_t()
        {
            if (can_cast<char32_t>())
                return value;
            else
                throw next_overload();
        }
    };

    template <typename T>
    struct type_caster<std::reference_wrapper<T>>
    {
        using Value = std::reference_wrapper<T>;
        Value value;
        Py_ssize_t size;
        using Caster = make_caster<T>;
        static constexpr auto Name = Caster::Name;

        static handle from_cpp(std::reference_wrapper<T> value, rv_policy p, cleanup_list *cl) noexcept
        {
            return Caster::from_cpp(value.get(), p, cl);
        }

        NB_INLINE bool can_cast() const noexcept { return Caster::template can_cast<T>(); }
    };

    template<typename E>
    void set_py_error(E err, rv_policy p, cleanup_list* cl) noexcept {
        using V = std::conditional_t<std::is_reference_v<E>, std::reference_wrapper<std::remove_reference_t<E>>, E>;
        using ErrCaster = make_caster<V>;
        
        // Convert the error into a Python object:
        auto errorPyV = ErrCaster::from_cpp(forward_like_<V>(std::move(err)), p, cl);
        if (errorPyV.is_valid())
        {
            PyErr_SetObject(PyExc_Exception, errorPyV.ptr());
            // PyErr_SetObject takes ownership (https://github.com/python/cpython/blob/fa73fd473f00dd231f59e44798a3d00a46322658/Python/errors.c#L151)
            // but Nanobind expects Python to take ownership directly. So we decref after PyErr_SetObject takes ownership, to remove Nanobind's reference:
            Py_DECREF(errorPyV.ptr());
        }
        else
        {
            char error_msg[512];
            snprintf(error_msg, sizeof(error_msg), "Cannot convert unknown type %s to python exception.", typeid(E).name());
            PyErr_SetString(PyExc_Exception, error_msg);
        }
    }

    template <typename T, typename E>
    struct type_caster<somelib::diplomat::result<T, E>>
    {
        using U = std::conditional_t<std::is_reference_v<T>, std::reference_wrapper<std::remove_reference_t<T>>, T>;
        using V = std::conditional_t<std::is_reference_v<E>, std::reference_wrapper<std::remove_reference_t<E>>, E>;
        using Value = somelib::diplomat::result<T, E>;
        // Can't store result<T, E> directly since T& will create compiler errors.
        std::optional<U> ok_val;
        std::optional<V> err_val;
        bool is_ok;
        Py_ssize_t size;
        using Caster = make_caster<U>;
        static constexpr auto Name = []() constexpr {
            if constexpr (std::is_same_v<U, std::monostate>) {
                return const_name("None");
            } else {
                return Caster::Name;
            }
        }();

        static handle from_cpp(somelib::diplomat::result<T, E> value, rv_policy p, cleanup_list *cl) noexcept
        {
            if (value.is_ok()) {
                if constexpr (std::is_same_v<U, std::monostate>) {
                    return none().release();
                } else {
                    return Caster::from_cpp(forward_like_<U>(std::move(value).ok().value()), p, cl);
                }
            }

            set_py_error(std::move(value).err().value(), p, cl);

            return nullptr;
        }
        
        template <typename T_>
        using Cast = Value;
        operator Value() { 
            if (is_ok) {
                return somelib::diplomat::Ok<T>(forward_like_<U>(ok_val.value()));
            } else {
                return somelib::diplomat::Err<E>(forward_like_<V>(err_val.value()));
            }
        }

        bool from_python(handle src, uint8_t flags, cleanup_list* cleanup) noexcept  {
            uint8_t local_flags = flags_for_local_caster<U>(flags);

            // We raise an exception above, but I think it's okay just to check if our conversion succeeds:
            auto caster = make_caster<T>();
            if (caster.from_python(src, local_flags, cleanup)) {
                is_ok = true;
                if constexpr(std::is_reference_v<T>) {
                    ok_val = std::optional(std::reference_wrapper(caster.operator cast_t<T>()));
                } else if constexpr(std::is_same_v<T, std::monostate>) {
                    ok_val = std::optional(std::monostate());
                } else {
                    ok_val = std::optional(caster.operator cast_t<T>());
                }
                return true;
            } else {
                auto err_caster = make_caster<E>();
                uint8_t err_local_flags = flags_for_local_caster<E>(flags);
                if (err_caster.from_python(src, err_local_flags, cleanup)) {
                    is_ok = false;
                    if constexpr(std::is_reference_v<E>) {
                        err_val = std::optional(std::reference_wrapper(err_caster.operator cast_t<E>()));
                    } else if constexpr(std::is_same_v<E, std::monostate>) {
                        err_val = std::optional(std::monostate());
                    } else {
                        err_val = std::optional(err_caster.operator cast_t<E>());
                    }
                    return true;
                }
            }

            return false;
        }

        NB_INLINE bool can_cast() const noexcept { return Caster::template can_cast<U>(); }
    };

    template <typename T, std::size_t E>
    class type_caster<somelib::diplomat::span<T, E>> {
        // The type referenced by the span, with const removed.
        using value_type = std::remove_cv_t<T>;
        // Avoid pitfalls with std::vector<bool>
        using vector_value_type = std::conditional_t<std::is_same_v<bool, value_type>, uint8_t, value_type>;
        using ListCaster = list_caster<std::vector<vector_value_type>, value_type>;
        static_assert(sizeof(bool) == sizeof(uint8_t), "bool representation size is unexpected!");


    public:
        using Value = somelib::diplomat::span<T, E>;
        Value value = somelib::diplomat::span<T, E>();

        static constexpr auto Name = ListCaster::Name;

        template <typename T_>
        using Cast = Value;
        operator Value() { return value; }

        template <typename T_> static constexpr bool can_cast() { return true; }

        // Cast Python -> C++ (nb::cast call)
        bool from_python(handle src, uint8_t flags, cleanup_list* cleanup) noexcept {
            uint8_t local_flags = flags_for_local_caster<T>(flags);

            // First try to convert from ndarray for efficiency
            // Try to get a 1D contiguous array directly using type tags
            if constexpr (is_ndarray_scalar_v<T>) {
                auto caster = make_caster<nb::ndarray<T, ndim<1>>>();
                if (caster.from_python(src, local_flags, cleanup)) {
                    // Create a span from the array data
                    value = somelib::diplomat::span<T, E>(caster.value.data(), caster.value.shape(0));
                    return true;
                }
            }

            // C++ std::vector<bool> is not allowed, so we convert it to std::vector<uint8_t> for the compiler's sake.
            using U = std::conditional_t<!std::is_same_v<std::remove_cv_t<T>, bool>, std::vector<std::remove_cv_t<T>>, std::vector<uint8_t>>;


            // Are we a bound vector type? If so, we can pass over data directly.
            if (nb::inst_check(src)) {
                PyTypeObject *tp = Py_TYPE(src.ptr());
                const std::type_info& inf = *(nb_type_data(tp)->type);
                if (inf == typeid(U)) {
                    U* bound_vec = nb::inst_ptr<U>(src);
                    value = somelib::diplomat::span<T, E>(reinterpret_cast<T*>(bound_vec->data()), bound_vec->size());
                    return true;
                }
            }

            // Attempt to convert a native sequence. We must convert all elements & store
            // them in a temporary object which will be cleaned up 
            ListCaster caster;
            if (caster.from_python(src, local_flags, cleanup)) {
                value = somelib::diplomat::span<T, E>(reinterpret_cast<T*>(caster.value.data()), caster.value.size());
                // Move the owning std::vector into a capsule that will live for the duration of the function call.
                // The address of the vector will change, the address of the region it references won't.
                nb::capsule deleter(new std::vector<vector_value_type>(std::move(caster.value)), [](void* data) noexcept {
                    delete (std::vector<vector_value_type>*)data;
                    });
                cleanup->append(deleter.release().ptr());

                return true;
            }

            return false; // Python type cannot be loaded into a span.
        }

        // Cast C++ -> Python (when returning a span from a C++ function)
        static handle from_cpp(somelib::diplomat::span<T, E> src, rv_policy policy, cleanup_list* cleanup) {
            using Array = nb::ndarray<std::remove_cv_t<T>, nb::numpy, nb::ndim<1>, nb::f_contig>;
            if constexpr(is_ndarray_scalar_v<T>) {
                nb::object owner;
                if (cleanup->self()) {
                    owner = nb::borrow(cleanup->self());
                    policy = rv_policy::reference;
                }

                 object o = steal(type_caster<Array>::from_cpp(
                    Array((void* )src.data(), {src.size()}, owner),
                    policy, cleanup));

                return o.release();
            } else {
                return ListCaster::from_cpp(src, policy, cleanup);
            }
        }
    };

    template <>
    struct type_caster<somelib::diplomat::string_view_for_slice> {
        NB_TYPE_CASTER(somelib::diplomat::string_view_for_slice, const_name("str"))

        bool from_python(handle src, uint8_t, cleanup_list *) noexcept {
            Py_ssize_t size;
            const char *str = PyUnicode_AsUTF8AndSize(src.ptr(), &size);
            if (!str) {
                PyErr_Clear();
                return false;
            }
            value = somelib::diplomat::string_view_for_slice(str, (size_t) size);
            return true;
        }

        static handle from_cpp(somelib::diplomat::string_view_for_slice value, rv_policy, cleanup_list *) noexcept {
            return PyUnicode_FromStringAndSize(value.data(), value.size());
        }
    };

    // Callbacks all take the form of std::function<result<T, E>(Args...)>:
    template<typename T, typename E, typename... Args>
    struct type_caster<std::function<somelib::diplomat::result<T, E>(Args...)>> {
        using ResultTy = somelib::diplomat::result<T, E>;

        NB_TYPE_CASTER(std::function<ResultTy(Args...)>,
        const_name("collections.abc.Callable[[") +
        concat(make_caster<Args>::Name...) +
        const_name("], ") + make_caster<ResultTy>::Name + const_name("]"))

        // Nanobind does some weird C++ magic to ensure that pyfunc_wrapper
        // is copied over appropriately across args:
        struct method_owner : nb::detail::pyfunc_wrapper {
            using nb::detail::pyfunc_wrapper::pyfunc_wrapper;

            ResultTy operator()(Args... args) {
                // Acquire the GIL:
                gil_scoped_acquire acq;
                handle out;
                // nb::handle will `throw` if it encounters an issue:
                try {
                    // nb::handle automatically converts args for us:
                    out = (handle(f))((nb::detail::forward_t<Args>)args...);
                } catch (python_error err) {
                    swap_ffi_error(err.value().ptr());
                    // Diplomat Nanobind makes the assumption that we always are returning a result:
                    return somelib::diplomat::Err(somelib::get_ffi_error<E>::get());
                }
                make_caster<ResultTy> caster;
                if (caster.from_python(out, 0, nullptr)) {
                    if (caster.ok_val.has_value()) {
                        return somelib::diplomat::Ok<T>(std::move(caster.ok_val.value()));
                    } else if (caster.err_val.has_value()) {
                        return somelib::diplomat::Err<E>(std::move(caster.err_val.value()));
                    } else {
                        set_ffi_error(PyExc_RuntimeError, "Cannot get result OK or ERR value.");
                        return somelib::diplomat::Err<E>(std::move(somelib::get_ffi_error<E>::get()));
                    }
                } else {
                    set_ffi_error(PyExc_TypeError, "Unable to convert callback return type");
                    return somelib::diplomat::Err<E>(std::move(somelib::get_ffi_error<E>::get()));
                }
            }
        };

        bool from_python(handle src, uint8_t, cleanup_list*) {
            if (src.is_none()) {
                return false;
            }

            if (!PyCallable_Check(src.ptr())) {
                return false;
            }
            
            // Own the method:
            PyObject* inner = src.ptr();
            value = method_owner(inner);
            return true;
        }
    };
}

// Return the inner type from next()
// Next returns either a std::unique_ptr or std::optional.
// When T is optional, return inner<T>&&. When T is unique_ptr, just return it.
template<typename T>
struct next_inner_extractor {
    static T&& get(T&& v) { return std::move(v); }
};

template<typename T>
struct next_inner_extractor<std::optional<T>> {
    static T&& get(std::optional<T>&& v) { return std::move(v).value(); }
};

// These are defined in the root module.cpp file.
extern void (*nb_tp_dealloc)(void *);
void diplomat_tp_dealloc(PyObject *self);

// Templating for handling Opaque ZSTs.
// Nanobind cannot handle pointers of Rust ZSTs if they're wrapped behind a std::unique_ptr.
// By Rust's own standard, pointers to ZSTs are always the same address.
// Nanobind always assumes that any unique_ptr it sees contains an address that is *never* repeated.
// So Nanobind handles the first conversion from std::unique_ptr->Python just fine,
// but if a function returns a std::unique_ptr of the same address as one it has seen before, then Nanobind panics.
//
// The solution then (without modifying the rest of Diplomat to provide information on what is/isn't an opaque ZST)
// is to hijack functions which return std::unique_ptr and check if they have ZSTs. This chain starts with maybe_op_unwrap 
// and ends with maybe_alloc_zst.
template<typename Return>
inline std::unique_ptr<Return> maybe_alloc_zst(std::unique_ptr<Return> pointer) {
    // Are we at address 1? Then we're a ZST.
    // Per the Rust allocator (https://github.com/rust-lang/rust/blob/18d13b5332916ffca8eadb9106d54b5b434e9978/library/alloc/src/alloc.rs#L187)
    if ((void*)pointer.get() == (void*)0x1) {
        // We don't need to free or drop the pointer, the pointer we allocate below serves the same purpose.
        pointer.release();
        // We are a ZST, so C++ expects a 0-sized malloc (guaranteed to be a unique pointer):
        return std::unique_ptr<Return>((Return*)malloc(0));
    } else {
        return pointer;
    }
}


// Helper for determining if we have a unique_ptr type.
template <class T>
struct get_unique_ptr : std::false_type {};

template <class T>
struct get_unique_ptr<std::unique_ptr<T>> : std::true_type{};

// Given a Return type, map that inner type with maybe_alloc_zst (by unwrapping and re-wrapping the Return type).
// Default implementation for plain unique_ptr types.
template<typename Return>
inline typename std::enable_if_t<get_unique_ptr<Return>::value, Return>
map_inner(Return to_wrap) {
    return maybe_alloc_zst(std::move(to_wrap));
}

template <class Ty>
struct get_diplomat_result : std::false_type {};

template <class T, class E>
struct get_diplomat_result<somelib::diplomat::result<T, E>> : std::true_type {
    typedef somelib::diplomat::Ok<T> ok;
    typedef somelib::diplomat::Err<E> err;

    typedef T success; 
    typedef E error;
};

template<typename Return, typename... Args>
inline typename std::enable_if_t<get_diplomat_result<Return>::value, Return>
map_inner(Return to_wrap) {
    using Result = get_diplomat_result<Return>;
    // Either the success type, the error type, or both are unique_ptrs.
    if (to_wrap.is_ok()) {
        if constexpr(get_unique_ptr<typename Result::success>::value) {
            return typename Result::ok(maybe_alloc_zst(std::move(to_wrap).ok().value()));
        } else {
            return to_wrap;
        }
    } else {
        if constexpr(get_unique_ptr<typename Result::error>::value) {
            return typename Result::err(maybe_alloc_zst(std::move(to_wrap).err().value()));
        } else {
            return to_wrap;
        }
    }
}

// Helper for taking a function of a signature and returning a new function which 
// potentially modifies the returned type (if it's a ZST opaque).
template<typename Func>
struct maybe_op_unwrapper {};

// Static function:
template<typename Return, typename... Args>
struct maybe_op_unwrapper<Return(*)(Args...)> {
    typedef std::function<Return(Args...)> result;

    // Get the output of the old function. Call map_inner to unwrap and then re-wrap the inner unique_ptrs.
    static Return bound_map(Return (*f)(Args...), Args... args) {
        auto out = f(args...);
        return map_inner<Return>(std::move(out));
    }

    // Return a std::function for nanobind to parse. This new function will be bound with the old function to call.
    static std::function<Return(Args...)> get_bound_mapper(Return (*f)(Args...)) {
        std::function<Return(Args...)> out = std::bind_front(bound_map, f);
        return out;
    }
};

// Class member function:
template<typename Return, class Class, typename... Args>
struct maybe_op_unwrapper<Return(Class::*)(Args...)> {
    typedef std::function<Return(Class*, Args...)> result;

    static Return bound_map(Return (Class::*f)(Args...), Class* c, Args... args) {
        auto out = (c->*f)(args...);
        return map_inner<Return>(std::move(out));
    }
    
    static std::function<Return(Class*, Args...)> get_bound_mapper(Return (Class::*f)(Args...)) {
        std::function<Return(Class*, Args...)> out = std::bind_front(maybe_op_unwrapper<Return(Class::*)(Args...)>::bound_map, f);
        return out;
    }
};

// Const member function:
template<typename Return, class Class, typename... Args>
struct maybe_op_unwrapper<Return(Class::*)(Args...) const> {
    typedef std::function<Return(Class*, Args...)> result;

    static Return bound_map(Return (Class::*f)(Args...) const, const Class* c, Args... args) {
        auto out = (c->*f)(args...);
        return map_inner<Return>(std::move(out));
    }
    
    static std::function<Return(Class*, Args...)> get_bound_mapper(Return (Class::*f)(Args...) const) {
        std::function<Return(Class*, Args...)> out = std::bind_front(maybe_op_unwrapper<Return(Class::*)(Args...) const>::bound_map, f);
        return out;
    }
};

// Given a function that is guaranteed to at some point return a std::unique_ptr (either bare, through optional, or through result).
// Returns a new function that unwraps and then re-wraps that opaque, applying a filter to reallocate any non-unique opaque ZST pointers.
// See maybe_alloc_zst for explanation as to why we call this function.
// Check to see if we're unwrapping a lambda first:
template<typename Func>
typename std::enable_if_t<nanobind::detail::is_lambda_v<std::remove_reference_t<Func>>, typename maybe_op_unwrapper<decltype(&Func::operator())>::result> maybe_op_unwrap(Func&& f) {
    return maybe_op_unwrapper<decltype(&Func::operator())>::get_bound_mapper((nanobind::detail::forward_t<decltype(&Func::operator())>)f);
}

// Then the general case:
template<typename Func>
maybe_op_unwrapper<Func>::result maybe_op_unwrap(Func&& f) {
    return maybe_op_unwrapper<Func>::get_bound_mapper((nanobind::detail::forward_t<Func>)f);
}

template<typename T>
struct lvalue_to_ptr {
    typedef T Type;
    static Type get_value(Type v) {
        return v;
    }
};

template<typename T>
struct lvalue_to_ptr<T&> {
    typedef T* Type;
    static Type get_value(T& v) {
        return &v;
    }
};

// Wrap std::forward, so we forward the type without copying it.
template<typename T>
struct get_cb_with_lvalue_arg {
    typedef T Type;
    
    static Type&& get_arg(std::remove_reference_t<Type>&& a) {
        return std::forward<Type>(a);
    }
    
    static Type&& get_arg(std::remove_reference_t<Type>& a) {
        return std::forward<Type>(a);
    }
};

template<typename Return, typename... Args>
struct get_cb_with_lvalue_arg<std::function<Return(Args...)>> {
    typedef std::function<Return(typename lvalue_to_ptr<Args>::Type ...)> Type;
    
    // Nanobind provides us with a callback that accepts Opaque pointers.
    // C++ will call the returned function with Opaque l-values.
    static std::function<Return(Args...)> get_arg(Type f) {
        return [f](Args... args) -> Return {
            // Given the Opaque l-values, convert them to pointers that Nanobind will accept.
            return f(lvalue_to_ptr<Args>::get_value(args)...);
        };
    }
};

template<typename Func>
struct swap_lvalue_wrapper {};

template<typename Return, typename... Args>
struct swap_lvalue_wrapper<Return(*)(Args...)> {
    // Our original C++ function:
    typedef Return(*original)(Args...);
    // Our Nanobind function with the converted types:
    typedef std::function<Return(typename get_cb_with_lvalue_arg<Args>::Type ...)> result;

    // Return the new function that accepts the types Nanobind wants.
    static result get_converted_func(original f) {
        return [f](get_cb_with_lvalue_arg<Args>::Type... args) -> Return {
            // Call the original C++ function,
            // with the types converted from what Nanobind expects to what C++ expects:
            return (f)(get_cb_with_lvalue_arg<Args>::get_arg(args)...);
        };
    }
};

template<typename Class, typename Return, typename... Args>
struct swap_lvalue_wrapper<Return(Class::*)(Args...)> {
    // Our original C++ function:
    typedef Return(Class::*original)(Args...);
    // Our Nanobind function with the converted types:
    typedef std::function<Return(Class*, typename get_cb_with_lvalue_arg<Args>::Type ...)> result;

    // Return the new function that accepts the types Nanobind wants.
    static result get_converted_func(original f) {
        return [f](Class* c, get_cb_with_lvalue_arg<Args>::Type... args) -> Return {
            // Call the original C++ function,
            // with the types converted from what Nanobind expects to what C++ expects:
            return (c->*f)(get_cb_with_lvalue_arg<Args>::get_arg(args)...);
        };
    }
};

template<typename Class, typename Return, typename... Args>
struct swap_lvalue_wrapper<Return(Class::*)(Args...) const> {
    // Our original C++ function:
    typedef Return(Class::*original)(Args...) const;
    // Our Nanobind function with the converted types:
    typedef std::function<Return(const Class*, typename get_cb_with_lvalue_arg<Args>::Type ...)> result;

    // Return the new function that accepts the types Nanobind wants.
    static result get_converted_func(original f) {
        return [f](const Class* c, get_cb_with_lvalue_arg<Args>::Type... args) -> Return {
            // Call the original C++ function,
            // with the types converted from what Nanobind expects to what C++ expects:
            return (c->*f)(get_cb_with_lvalue_arg<Args>::get_arg(args)...);
        };
    }
};

// Account for maybe_op_unwrap wrapped methods:
template<typename Return, typename... Args>
struct swap_lvalue_wrapper<std::function<Return(Args...)>> {
    // Our original C++ function:
    typedef std::function<Return(Args...)> original;
    // Our Nanobind function with the converted types:
    typedef std::function<Return(typename get_cb_with_lvalue_arg<Args>::Type ...)> result;

    // Return the new function that accepts the types Nanobind wants.
    static result get_converted_func(original f) {
        return [f](get_cb_with_lvalue_arg<Args>::Type... args) -> Return {
            // Call the original C++ function,
            // with the types converted from what Nanobind expects to what C++ expects:
            return (f)(get_cb_with_lvalue_arg<Args>::get_arg(args)...);
        };
    }
};


// Given a function reference, this creates a bound call to take callbacks which take l-value references as args,
// and convert them to pointer args instead (so Nanobind can convert them).
// See https://github.com/rust-diplomat/diplomat/issues/1197 for more
template<typename Func>
swap_lvalue_wrapper<Func>::result swap_lvalue_wrap(Func&& f) {
    return swap_lvalue_wrapper<Func>::get_converted_func((nanobind::detail::forward_t<Func>)f);
}

// The C++ backend uses the same types for optional and non-optional opaques (std::unique_ptr and pointers,
// see maybe_null), so Nanobind names both `Opaque` in the generated stubs and hides that None can be returned.
// Wrapping an optional opaque in maybe_none only changes that name to `Opaque | None`, the conversion
// itself is left to the caster of the wrapped type.
template<typename T>
struct maybe_none {
    T value;
};

template<typename T>
maybe_none<T> make_maybe_none(T value) {
    return maybe_none<T>{std::move(value)};
}

namespace nanobind::detail {
    template<typename T>
    struct type_caster<maybe_none<T>> {
        using Caster = make_caster<T>;
        NB_TYPE_CASTER(maybe_none<T>, Caster::Name + const_name(" | None"))

        // Only used for return values and read-only properties:
        bool from_python(handle, uint8_t, cleanup_list*) noexcept {
            return false;
        }

        static handle from_cpp(maybe_none<T>&& wrapped, rv_policy p, cleanup_list* cl) noexcept {
            return Caster::from_cpp(std::move(wrapped.value), p, cl);
        }
    };
}

// Helper for taking a function returning an optional opaque, and returning a new function that returns it
// wrapped in maybe_none.
template<typename Func>
struct maybe_none_wrapper {};

// Static function:
template<typename Return, typename... Args>
struct maybe_none_wrapper<Return(*)(Args...)> {
    static auto wrap(Return (*f)(Args...)) {
        return [f](Args... args) {
            return maybe_none<Return>{f(std::forward<Args>(args)...)};
        };
    }
};

// Class member function:
template<typename Return, class Class, typename... Args>
struct maybe_none_wrapper<Return(Class::*)(Args...)> {
    static auto wrap(Return (Class::*f)(Args...)) {
        return [f](Class* c, Args... args) {
            return maybe_none<Return>{(c->*f)(std::forward<Args>(args)...)};
        };
    }
};

// Const member function:
template<typename Return, class Class, typename... Args>
struct maybe_none_wrapper<Return(Class::*)(Args...) const> {
    static auto wrap(Return (Class::*f)(Args...) const) {
        return [f](const Class* c, Args... args) {
            return maybe_none<Return>{(c->*f)(std::forward<Args>(args)...)};
        };
    }
};

// Functions already wrapped by maybe_op_unwrap or swap_lvalue_wrap:
template<typename Return, typename... Args>
struct maybe_none_wrapper<std::function<Return(Args...)>> {
    static auto wrap(std::function<Return(Args...)> f) {
        return [f = std::move(f)](Args... args) {
            return maybe_none<Return>{f(std::forward<Args>(args)...)};
        };
    }
};

template<typename Func>
auto maybe_none_wrap(Func&& f) {
    return maybe_none_wrapper<std::remove_cvref_t<Func>>::wrap(std::forward<Func>(f));
}