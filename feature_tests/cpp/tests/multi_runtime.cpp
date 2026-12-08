#include <cstring>
#include <string>

#include "../include/diplomat_runtime.hpp"
#include "../../../example/cpp/include/diplomat_runtime.hpp"
#include "assert.hpp"

int main(int argc, char* argv[]) {
    (void)argc;
    (void)argv;

    {
        std::string s = "ab";
        auto w = somelib::diplomat::WriteFromString(s);
        simple_assert("somelib WriteFromString grow", w.grow(&w, 5));
        std::memcpy(w.buf + w.len, "cde", 3);
        w.len += 3;
        w.flush(&w);
        simple_assert_eq("somelib WriteFromString value", s, "abcde");
    }

    {
        std::u16string s16 = u"ab";
        auto w16 = somelib::diplomat::WriteFromString16(s16);
        simple_assert("somelib WriteFromString16 grow", w16.grow(&w16, 4 * sizeof(char16_t)));
        const char16_t suffix[] = u"cd";
        std::memcpy(w16.buf + w16.len, suffix, 2 * sizeof(char16_t));
        w16.len += 2 * sizeof(char16_t);
        w16.flush(&w16);
        simple_assert_eq("somelib WriteFromString16 len", s16.size(), size_t{4});
        simple_assert("somelib WriteFromString16 value", s16 == u"abcd");
    }

    {
        std::string s = "xy";
        auto w = icu4x::diplomat::WriteFromString(s);
        simple_assert("icu4x WriteFromString grow", w.grow(&w, 5));
        std::memcpy(w.buf + w.len, "zzz", 3);
        w.len += 3;
        w.flush(&w);
        simple_assert_eq("icu4x WriteFromString value", s, "xyzzz");
    }

    {
        std::u16string s16 = u"xy";
        auto w16 = icu4x::diplomat::WriteFromString16(s16);
        simple_assert("icu4x WriteFromString16 grow", w16.grow(&w16, 4 * sizeof(char16_t)));
        const char16_t suffix[] = u"zw";
        std::memcpy(w16.buf + w16.len, suffix, 2 * sizeof(char16_t));
        w16.len += 2 * sizeof(char16_t);
        w16.flush(&w16);
        simple_assert_eq("icu4x WriteFromString16 len", s16.size(), size_t{4});
        simple_assert("icu4x WriteFromString16 value", s16 == u"xyzw");
    }
}
