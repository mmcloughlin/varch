LLVM_CONFIG ?= llvm-config-17

CXX ?= c++
CXXFLAGS := -std=c++17 -Wall $(shell $(LLVM_CONFIG) --cxxflags) -fno-rtti
LDFLAGS := $(shell $(LLVM_CONFIG) --ldflags)
LDLIBS := $(shell $(LLVM_CONFIG) --libs aarch64desc aarch64disassembler aarch64info aarch64utils mc mcdisassembler support targetparser) \
          $(shell $(LLVM_CONFIG) --system-libs)

specgen-ir-llvm: main.cpp
	$(CXX) $(CXXFLAGS) -o $@ $< $(LDFLAGS) $(LDLIBS)

clean:
	rm -f specgen-ir-llvm

.PHONY: clean
