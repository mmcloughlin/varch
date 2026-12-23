# Acknowledgments

## Arm Architecture Data

The AArch64 target is derived from Arm's [A-profile machine-readable
architecture (MRA)
data](https://developer.arm.com/Architectures/A-Profile%20Architecture#Downloads).
We derive encoding formats and syntax from the instruction set XML data, and
semantics from the ASL pseudocode in the instruction set and system registers.
Arm publishes this data under its Non-Confidential Proprietary Notice, included
in each package.

The [`aarchmrs`](arch/aarch64/aarchmrs) types are [derived from the
schema](arch/aarch64/mrsschema) of Arm's open-source AARCHMRS JSON, released under
BSD-3-Clause.

See [NOTICE](NOTICE.md) for more on our use of Arm's specifications.

## BPF's RFC 9669 and IANA registry

The BPF target is derived from [RFC 9669](https://www.rfc-editor.org/rfc/rfc9669),
edited by Dave Thaler, and its [IANA BPF Instructions
registry](https://www.iana.org/assignments/bpf-instructions/). See
[NOTICE](NOTICE.md) for more on our use of these sources and their license
terms.

## Bidirectional ARM Assembly Syntax Specifications

Alastair Reid's article [Bidirectional ARM Assembly Syntax
Specifications](https://alastairreid.github.io/bidirectional-assemblers/)
makes the case for specifying Arm's assembly syntax once and running that
specification in both directions.

## Bidirectional MRA assembler

Our `bidsl` mapping language draws on
[katrinafyi/mra-bi-assembler](https://github.com/katrinafyi/mra-bi-assembler)
(Apache-2.0), a prototype that assembles and disassembles A64 instructions by
running one program per encoding forwards or backwards.

## ASL Reference Implementation

This project uses Arm's ASL reference implementation, developed in
[herdtools7](https://github.com/herd/herdtools7) and distributed under
BSD-3-Clause. We use its [ASL bundling
tools](https://github.com/herd/herdtools7/tree/4101bc614642b3456f1ca9e3f5fd1c39f538c561/herd/libdir/asl-pseudocode)
alongside our own extraction of the per-instruction ASL, which follows
the conventions its bundling script established. Its
[patches](https://github.com/herd/herdtools7/blob/4101bc614642b3456f1ca9e3f5fd1c39f538c561/herd/libdir/asl-pseudocode/patches.asl)
to Arm's definitions also informed our machine profile, for example the
override of `BigEndian`.

## ASLp

Our derivation of instruction semantics from Arm's pseudocode draws on
[ASLp](https://github.com/UQ-PAC/aslp) (BSD-3-Clause), a partial evaluator that
specializes ASL into the semantics of individual instructions. Its
[overrides](https://github.com/UQ-PAC/aslp/blob/92e4fd949402056e16e3747e66922060be57ecc8/tests/override.asl)
of Arm's definitions also informed our machine profile.

## BPF conformance suite

The BPF target's conformance tests come from Alan Jowett's
[bpf_conformance](https://github.com/Alan-Jowett/bpf_conformance) (MIT), read
with its own parser and assembler. Many of the tests came from
[uBPF](https://github.com/iovisor/ubpf), Copyright Big Switch Networks, under
Apache-2.0.

## Jitterbug

`jitdemo`'s proof builds on the framework of
[Jitterbug](https://github.com/uw-unsat/jitterbug), by Luke Nelson, Jacob Van
Geffen, Emina Torlak and Xi Wang ([OSDI
2020](https://www.usenix.org/conference/osdi20/presentation/nelson)), for
breaking a JIT's correctness proof down into proofs about each instruction.

## Linux BPF JITs

The BPF JITs in the Linux kernel, where BPF originated and is most widely
deployed, were our reference for some of `jitdemo`'s lowering choices and the
layout of its compiled code, chiefly Zi Shen Lim's [arm64
JIT](https://github.com/torvalds/linux/blob/17637e1a581a22466ac3620a91e099683ff9cc6f/arch/arm64/net/bpf_jit_comp.c)
(GPL-2.0-only).

## MRA Tools

Alastair Reid's [`mra_tools`](https://github.com/alastairreid/mra_tools)
(BSD-3-Clause) extracts Arm's pseudocode from the machine-readable architecture
and provides supporting ASL code required to execute the specification. We
consult the supplemental ASL for details such as the fetch-decode loop
([`fetchdecode.asl`](https://github.com/alastairreid/mra_tools/blob/81789536d7d2b036e588ec4f3d65bd635ff3e4c4/support/fetchdecode.asl))
and the simplified definitions that make user-mode execution work
([`usermode.asl`](https://github.com/alastairreid/mra_tools/blob/81789536d7d2b036e588ec4f3d65bd635ff3e4c4/support/usermode.asl)).

## Sail

[Sail](https://github.com/rems-project/sail) (BSD-2-Clause), by the [REMS
project](https://www.cl.cam.ac.uk/~pes20/rems/), is an ISA specification
language similar to Arm's ASL. The Sail toolchain is a useful comparison point
for transforming ISA semantics into alternative forms. For example, our
case splits have an analogue in Sail's [monomorphisation
splits](https://github.com/rems-project/sail/blob/eb8af69724828181bf0e91f1728399fe8a81e6f0/src/bin/sail.ml#L262-L273).

## Sail Arm ISA Specification

[`sail-arm`](https://github.com/rems-project/sail-arm) (BSD-3-Clause-Clear), by
Arm and the REMS project, is a Sail translation of Arm's ASL. Like `mra_tools`
it also contains supplemental logic to enable generation of an executable
simulator, which we consult for details missing in the MRA, such as the
[fetch](https://github.com/rems-project/sail-arm/blob/1bf2e5574ba9d704639a28401b6a387dcb113cae/arm-v9.4-a/src/fetch.sail).
Its [implementation-defined
choices](https://github.com/rems-project/sail-arm/blob/1bf2e5574ba9d704639a28401b6a387dcb113cae/arm-v9.4-a/src/impdefs.sail)
also informed our machine profile, for example in not modelling the exclusive
monitor. Its [rewrite of
`DecodeBitMasks`](https://github.com/rems-project/sail-arm/blob/1bf2e5574ba9d704639a28401b6a387dcb113cae/arm-v9.4-a/src/lem-patches/DecodeBitMasks.sail)
at literal widths, for its theorem-prover builds, supported our choice to
override the same function in our profile.

## CakeML

[CakeML](https://github.com/CakeML/cakeml) (BSD-3-Clause) is a verified
compiler whose Armv8 targets are proved correct under
[assumptions](https://github.com/CakeML/cakeml/blob/f8da03aeecd4d58a35bb88286780ff7e7e4ca7d6/compiler/encoders/arm8_asl/arm8_asl_targetScript.sml#L49-L72)
about the machine's configuration, which we consult in settling our machine
profile.

## AArch64 logical immediate algorithm

The AArch64 logical (bitmask) immediate encoding algorithm
in [`arch/aarch64/asm/src/imm.rs`](arch/aarch64/asm/src/imm.rs) is Dougall Johnson's,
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

## QEMU

The pinned QEMU user-mode emulator comes from
[tonistiigi/binfmt](https://github.com/tonistiigi/binfmt), which builds static
QEMU user-mode emulators for Docker's multi-platform images. The build
infrastructure is MIT-licensed, whereas QEMU itself is GPL-2.0.
