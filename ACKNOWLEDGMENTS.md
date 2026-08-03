# Acknowledgments

## ASL Reference Implementation

This project uses Arm's ASL reference implementation, developed in
[herdtools7](https://github.com/herd/herdtools7) and distributed under
BSD-3-Clause.

## Per-instruction ASL

The `aslgen` crate generates the per-instruction ASL in place of the
bundling script that ships with
[herdtools7](https://github.com/herd/herdtools7),
`herd/libdir/asl-pseudocode/bundler.py`, written by Hadrien Renaud. It
keeps that script's conventions rather than inventing its own: one
function per instruction class, named for the instruction page and,
where a page holds several, its class; the decode, post decode and
execute pseudocode in labelled sections, in that order. Following them
is what lets the two outputs be compared function by function, which is
how the generator was checked. The conventions are borrowed; the code is
not.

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
