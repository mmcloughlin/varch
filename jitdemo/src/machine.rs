//! Machine state acted on by instruction semantics.
use vstd::prelude::*;

use sem::bits::Bits;

verus! {

#[cfg(verus_keep_ghost)]
use vstd::arithmetic::power2::lemma2_to64;

/// The number of registers.
///
/// RFC 9669 states no count. Section 3.1 gives "the source register number
/// (0-10)" and "the destination register number (0-10)", and eleven is the
/// range those admit.
#[verifier::inline]
pub open spec fn num_regs() -> nat {
    11
}

/// Reports whether `w` is a width an arithmetic instruction operates at.
///
/// A register is read and written at these widths and at no other. RFC 9669
/// Section 4.1: "ALU uses 32-bit wide operands while ALU64 uses 64-bit wide
/// operands for otherwise identical operations."
#[verifier::inline]
pub open spec fn is_alu_width(w: u64) -> bool {
    w == 32 || w == 64
}

/// The state an instruction acts on.
///
/// The registers are all of it. RFC 9669 has no calling convention, no frame
/// pointer and no stack, and writes its program counter only in jumps, RFC
/// 9669 Section 4.3 giving the unconditional one as "PC += offset".
pub ghost struct Machine {
    /// The registers.
    ///
    /// One file of 64-bit registers, which a 32-bit operation reads and writes
    /// narrowly rather than a file of its own. RFC 9669 Section 4.1 speaks of
    /// "the upper 32 bits of the destination register", which a 32-bit
    /// register would not have.
    pub regs: Seq<Bits<64>>,
}

impl Machine {
    /// Reports whether every register fits its width and none is missing.
    pub open spec fn wf(self) -> bool {
        &&& self.regs.len() == num_regs()
        &&& forall|i: int| 0 <= i < num_regs() ==> (#[trigger] self.regs[i]).wf()
    }

    /// The low `W` bits of register `n` (`R(n)`).
    ///
    /// A 32-bit read is the low half of the register.
    pub open spec fn r<const W: u64>(self, n: nat) -> Bits<W>
        recommends
            n < num_regs(),
            is_alu_width(W),
    {
        if n < num_regs() && is_alu_width(W) {
            self.regs[n as int].slice::<0, W>()
        } else {
            arbitrary()
        }
    }

    /// A register read is well formed.
    pub proof fn lemma_r_wf<const W: u64>(self, n: nat)
        requires
            n < num_regs(),
            is_alu_width(W),
        ensures
            self.r::<W>(n).wf(),
    {
        self.regs[n as int].lemma_slice_wf::<0, W>();
    }

    /// Write `W` bits to register `n` (`R(n) = v`).
    ///
    /// A 32-bit write zeros the upper half. RFC 9669 Section 4.1 gives
    /// `{ADD, X, ALU}` as "dst = (u32) ((u32) dst + (u32) src)", "where
    /// '(u32)' indicates that the upper 32 bits are zeroed", so the write
    /// reaches the whole register.
    pub open spec fn set_r<const W: u64>(self, n: nat, v: Bits<W>) -> Machine
        recommends
            n < num_regs(),
            is_alu_width(W),
            v.wf(),
    {
        if n < num_regs() && is_alu_width(W) {
            Machine { regs: self.regs.update(n as int, v.zero_extend::<64>()) }
        } else {
            arbitrary()
        }
    }

    /// A register write is well formed.
    pub proof fn lemma_set_r_wf<const W: u64>(self, n: nat, v: Bits<W>)
        requires
            self.wf(),
            n < num_regs(),
            is_alu_width(W),
            v.wf(),
        ensures
            self.set_r::<W>(n, v).wf(),
    {
        v.lemma_zero_extend_wf::<64>();
    }
}

/// A register reads back what was written, and the others are left alone.
proof fn test_r(s: Machine, v: Bits<64>, d: nat, n: nat)
    requires
        s.wf(),
        v.wf(),
        d < num_regs(),
        n < num_regs(),
        d != n,
{
    lemma2_to64();
    assert(s.set_r::<64>(d, v).r::<64>(d) == v);
    assert(s.set_r::<64>(d, v).r::<64>(n) == s.r::<64>(n));
}

/// A narrow read takes the low bits of the register.
proof fn test_r_narrow(s: Machine)
    requires
        s.wf(),
{
    lemma2_to64();
    let t = s.set_r::<64>(3, Bits::<64>::new(0x1234_5678_9abc_def0));
    assert(t.r::<32>(3).uint() == 0x9abc_def0);
}

/// A narrow write zero extends into the register.
proof fn test_set_r_zero_extends(s: Machine)
    requires
        s.wf(),
{
    lemma2_to64();
    let t = s.set_r::<32>(3, Bits::<32>::new(0xffff_ffff));
    assert(t.r::<64>(3).uint() == 0xffff_ffff);
}

} // verus!
