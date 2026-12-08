.DEFAULT_GOAL := test
.PHONY: build test

ALL_HEADERS := $(wildcard include/*.h) $(wildcard include/*.hpp) $(wildcard tests/*.hpp)
ALL_RUST := $(wildcard ../src/*.rs)

CXX?=clang++

$(ALL_RUST):

$(ALL_HEADERS):

../../target/debug/libdiplomat_feature_tests.a: $(ALL_RUST)
	cargo build

./tests/structs.out: ../../target/debug/libdiplomat_feature_tests.a $(ALL_HEADERS) ./tests/structs.cpp
	$(CXX) -std=c++20 ./tests/structs.cpp ../../target/debug/libdiplomat_feature_tests.a -lstdc++ -ldl -lpthread -lm -g -o ./tests/structs.out

./tests/result.out: ../../target/debug/libdiplomat_feature_tests.a $(ALL_HEADERS) ./tests/result.cpp
	$(CXX) -std=c++17 ./tests/result.cpp ../../target/debug/libdiplomat_feature_tests.a -ldl -lpthread -lm -g -o ./tests/result.out

./tests/option.out: ../../target/debug/libdiplomat_feature_tests.a $(ALL_HEADERS) ./tests/option.cpp
	$(CXX) -std=c++17 ./tests/option.cpp ../../target/debug/libdiplomat_feature_tests.a -ldl -lpthread -lm -g -o ./tests/option.out

./tests/attrs.out: ../../target/debug/libdiplomat_feature_tests.a $(ALL_HEADERS) ./tests/attrs.cpp
	$(CXX) -std=c++17 ./tests/attrs.cpp ../../target/debug/libdiplomat_feature_tests.a -ldl -lpthread -lm -g -o ./tests/attrs.out

./tests/callback.out: ../../target/debug/libdiplomat_feature_tests.a $(ALL_HEADERS) ./tests/callback.cpp
	$(CXX) -std=c++17 ./tests/callback.cpp ../../target/debug/libdiplomat_feature_tests.a -ldl -lpthread -lm -g -o ./tests/callback.out

./tests/strings.out: ../../target/debug/libdiplomat_feature_tests.a $(ALL_HEADERS) ./tests/strings.cpp
	$(CXX) -std=c++17 ./tests/strings.cpp ../../target/debug/libdiplomat_feature_tests.a -ldl -lpthread -lm -g -o ./tests/strings.out

./tests/functions.out: ../../target/debug/libdiplomat_feature_tests.a $(ALL_HEADERS) ./tests/functions.cpp
	$(CXX) -std=c++17 ./tests/functions.cpp ../../target/debug/libdiplomat_feature_tests.a -ldl -lpthread -lm -g -o ./tests/functions.out

./tests/slices.out: ../../target/debug/libdiplomat_feature_tests.a $(ALL_HEADERS) ./tests/slices.cpp
	$(CXX) -std=c++17 ./tests/slices.cpp ../../target/debug/libdiplomat_feature_tests.a -ldl -lpthread -lm -g -o ./tests/slices.out

./tests/traits.out: ../../target/debug/libdiplomat_feature_tests.a $(ALL_HEADERS) ./tests/traits.cpp
	$(CXX) -std=c++17 ./tests/traits.cpp ../../target/debug/libdiplomat_feature_tests.a -ldl -lpthread -lm -g -o ./tests/traits.out

./tests/multi_runtime.out: $(ALL_HEADERS) ../../example/cpp/include/diplomat_runtime.hpp ./tests/multi_runtime.cpp
	$(CXX) -std=c++17 ./tests/multi_runtime.cpp -g -o ./tests/multi_runtime.out

test: ./tests/structs.out ./tests/result.out ./tests/option.out ./tests/attrs.out ./tests/callback.out ./tests/strings.out ./tests/functions.out ./tests/slices.out ./tests/traits.out ./tests/multi_runtime.out
	./tests/structs.out
	./tests/result.out
	./tests/option.out
	./tests/attrs.out
	./tests/callback.out
	./tests/strings.out
	./tests/functions.out
	./tests/slices.out
	./tests/traits.out
	./tests/multi_runtime.out
