# Acknowledgments

## ASL Reference Implementation

This project uses Arm's ASL reference implementation, developed in
[herdtools7](https://github.com/herd/herdtools7) and distributed under
BSD-3-Clause. We use its [ASL bundling
tools](https://github.com/herd/herdtools7/tree/7370df2860d7eb4e755361aecc6de1b700c93605/herd/libdir/asl-pseudocode)
alongside our own extraction of the per-instruction ASL, which follows
the conventions its bundling script established.

## AArch64 logical immediate algorithm

The AArch64 logical (bitmask) immediate encode and decode algorithm
in [`asm/src/imm.rs`](asm/src/imm.rs) is Dougall Johnson's,
[released into the public domain](https://gist.github.com/dougallj/97d8621d4542ba31e004acc8075fac14#file-aarch64-logical-immediates-c-L3-L4):

```c
// I hereby place this code in the public domain, as per the terms of the
// CC0 license: https://creativecommons.org/publicdomain/zero/1.0/
```

- [Bit-twiddling: optimising AArch64 logical immediate encoding (and decoding)](https://dougallj.wordpress.com/2021/10/30/bit-twiddling-optimising-aarch64-logical-immediate-encoding-and-decoding/)
- [`aarch64-logical-immediates.c`](https://gist.github.com/dougallj/97d8621d4542ba31e004acc8075fac14)

## LLVM toolchain

The pinned LLVM toolchain comes from
[terralang/llvm-build](https://github.com/terralang/llvm-build), which builds
the tagged LLVM releases for [Terra](https://github.com/terralang/terra). We
take it in place of the official release binaries because the installation is
much smaller. The build infrastructure is MIT-licensed, whereas LLVM itself is
Apache-2.0 with LLVM-exception.
