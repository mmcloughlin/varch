//! Model of BPF virtual machine state.
#![expect(
    missing_debug_implementations,
    reason = "a ghost type cannot implement Debug"
)]
use vstd::prelude::*;

use aarch64_sem::memory::Memory;
use aslstd::bits::Bits;

#[cfg(verus_keep_ghost)]
use aarch64_sem::memory::is_access_width;

verus! {

/// The number of registers.
///
/// RFC 9669 Section 3.1 gives "the source register number (0-10)" and "the
/// destination register number (0-10)".
#[verifier::inline]
pub open spec fn num_regs() -> nat {
    11
}

/// The state an instruction acts on.
pub ghost struct Machine {
    /// The registers.
    ///
    /// One file of 64-bit registers. An instruction reads and writes a
    /// register whole, and narrows or widens its value with the casts RFC 9669
    /// writes, such as `(u32)`.
    pub regs: Seq<Bits<64>>,
    /// The memory loads read and stores write.
    ///
    /// RFC 9669 gives BPF no memory of its own: a load or store dereferences a
    /// register as a C pointer, as in Section 5.1's "dst = *(unsigned size *)
    /// (src + offset)". The memory is the host's, so for code compiled to
    /// AArch64 it is AArch64's, in its byte order.
    pub memory: Memory,
    /// The program counter.
    ///
    /// It counts 64-bit slots, the unit RFC 9669 Section 4.3 gives a jump's
    /// offset in: "in units of 64-bit instructions".
    pub pc: int,
}

impl Machine {
    /// Reports whether every register fits its width and none is missing.
    pub open spec fn wf(self) -> bool {
        &&& self.regs.len() == num_regs()
        &&& forall|i: int| 0 <= i < num_regs() ==> (#[trigger] self.regs[i]).wf()
    }

    /// Register `n`.
    pub open spec fn r(self, n: nat) -> Bits<64>
        recommends
            n < num_regs(),
    {
        if n < num_regs() {
            self.regs[n as int]
        } else {
            arbitrary()
        }
    }

    /// Write `v` to register `n`.
    pub open spec fn set_r(self, n: nat, v: Bits<64>) -> Machine
        recommends
            n < num_regs(),
            v.wf(),
    {
        if n < num_regs() {
            Machine { regs: self.regs.update(n as int, v), ..self }
        } else {
            arbitrary()
        }
    }

    /// A register write is well formed.
    pub proof fn lemma_set_r_wf(self, n: nat, v: Bits<64>)
        requires
            self.wf(),
            n < num_regs(),
            v.wf(),
        ensures
            self.set_r(n, v).wf(),
    {
    }

    /// Read `W` bits from memory at `address`.
    pub open spec fn mem<const W: u64>(self, address: Bits<64>) -> Bits<W>
        recommends
            is_access_width(W),
            address.wf(),
    {
        self.memory.read::<W>(address)
    }

    /// Write `W` bits to memory at `address`.
    pub open spec fn set_mem<const W: u64>(self, address: Bits<64>, v: Bits<W>) -> Machine
        recommends
            is_access_width(W),
            address.wf(),
            v.wf(),
    {
        Machine { memory: self.memory.write::<W>(address, v), ..self }
    }
}

#[cfg(verus_keep_ghost)]
mod spec_tests {
    use super::*;

    /// A register reads back what was written, and the others are left alone.
    proof fn test_r(s: Machine, v: Bits<64>, d: nat, n: nat)
        requires
            s.wf(),
            v.wf(),
            d < num_regs(),
            n < num_regs(),
            d != n,
    {
        assert(s.set_r(d, v).r(d) == v);
        assert(s.set_r(d, v).r(n) == s.r(n));
    }

}

} // verus!
