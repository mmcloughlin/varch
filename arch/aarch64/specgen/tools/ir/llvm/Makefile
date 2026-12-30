BIN := specgen-ir-llvm

LLVM_CONFIG ?= llvm-config
CXX := clang++

CXXFLAGS := $(shell $(LLVM_CONFIG) --cxxflags) \
    -Wall -Wextra -Wno-unused-parameter -Werror -fno-rtti
LDFLAGS := $(shell $(LLVM_CONFIG) --ldflags)
LDLIBS := $(shell $(LLVM_CONFIG) --libs --system-libs \
    aarch64desc aarch64disassembler aarch64info aarch64utils \
    mc mcdisassembler support targetparser)

$(BIN): main.cpp
	$(CXX) $(CXXFLAGS) -o $@ $< $(LDFLAGS) $(LDLIBS)

clean:
	$(RM) $(BIN)

.PHONY: clean
