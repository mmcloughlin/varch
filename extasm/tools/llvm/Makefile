BIN := extasm-llvm

CXX := clang++
LLVM_CONFIG ?= llvm-config

CXXFLAGS := $(shell $(LLVM_CONFIG) --cxxflags) \
    -O2 -Wall -Wextra -Wno-unused-parameter -Werror
LDFLAGS := $(shell $(LLVM_CONFIG) --ldflags)
LDLIBS := $(shell $(LLVM_CONFIG) --libs --system-libs)

all: $(BIN)

install: $(BIN)
	$(if $(PREFIX),,$(error install PREFIX is not set))
	install -d "$(PREFIX)/bin"
	install $(BIN) "$(PREFIX)/bin"

clean:
	$(RM) $(BIN)

.PHONY: all clean install
