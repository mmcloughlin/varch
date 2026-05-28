# Acknowledgments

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
