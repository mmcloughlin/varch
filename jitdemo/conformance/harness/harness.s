// Harness for running JIT-compiled code and reporting its result.
//
// The harness defines a `.jitcode` code section for the JIT-compiled code under
// test. The section is initially filled with `ret` instructions, so that the
// next instruction after the compiled code will return to the harness. The
// `.jitmemory` and `.jitmemorysize` sections hold the program's memory and its
// length. All three are written per program.
//
// The harness calls into the compiled code in the state a conformance program
// expects. BPF register `rN` is in `xN`. So `x1` points at the memory and `x2`
// holds its length. `x10` points at the top of a stack below `sp`. When the
// code returns the harness writes the result in the `x0` register to standard
// output and exits.

// System call numbers.
//
// From the kernel's `include/uapi/asm-generic/unistd.h`.
    .equ __NR_write, 64
    .equ __NR_exit, 93

// Standard output's file descriptor (named as in `unistd.h`).
    .equ STDOUT_FILENO, 1

// Size of the JIT code region (in bytes).
    .equ JIT_CODE_SIZE, 1024

// Size of the memory region (in bytes).
    .equ JIT_MEMORY_SIZE, 1024

// Size of the stack (in bytes).
    .equ STACK_SIZE, 512

    .text
    .globl _start
_start:
    // Point `x1` at the memory and set `x2` to its length.
    adr x1, memory
    ldr x2, memory_size

    // Reserve a stack below `sp` with `x10` at its top.
    mov x10, sp
    sub sp, sp, #STACK_SIZE

    // Initialize `x0` with a non-deterministic value.
    mrs x0, cntvct_el0

    // Run the code.
    bl code

    // Write the final `x0` value to standard output.
    str x0, [sp, #-16]!
    mov x0, #STDOUT_FILENO
    mov x1, sp
    mov x2, #8
    mov x8, #__NR_write
    svc #0

    // Exit with status 0.
    mov x0, #0
    mov x8, #__NR_exit
    svc #0

// JIT code section (allocated, executable).
    .section .jitcode, "ax"
    .balign 4
code:
    .rept JIT_CODE_SIZE / 4
    ret
    .endr

// Memory length section (allocated).
    .section .jitmemorysize, "a"
    .balign 8
memory_size:
    .quad 0

// Memory section (allocated, writable).
//
// Filled with a non-zero byte so that a load reading past a program's memory
// changes its result.
    .section .jitmemory, "aw"
    .balign 16
memory:
    .fill JIT_MEMORY_SIZE, 1, 0xa5
