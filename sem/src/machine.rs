//! Machine state acted on by encoding semantics.
use vstd::prelude::*;

use crate::bits::Bits;

verus! {

#[cfg(verus_keep_ghost)]
use vstd::arithmetic::power2::lemma2_to64;

/// The number of general-purpose registers.
///
/// This is also the reserved general-purpose register index, read as zero or
/// the stack pointer depending on the instruction.
#[verifier::inline]
pub open spec fn num_gprs() -> nat {
    31
}

/// The process state register (`PSTATE`).
///
/// This is a minimal subset of the architecture's `PSTATE` register required to
/// support the instruction semantics.  The full register has 30+ fields,
/// however they relate to sub-systems outside our user-space machine model.
pub ghost struct Pstate {
    /// The negative condition flag.
    pub n: Bits<1>,
    /// The zero condition flag.
    pub z: Bits<1>,
    /// The carry condition flag.
    pub c: Bits<1>,
    /// The overflow condition flag.
    pub v: Bits<1>,
}

impl Pstate {
    /// Reports whether every flag fits its width.
    pub open spec fn wf(self) -> bool {
        &&& self.n.wf()
        &&& self.z.wf()
        &&& self.c.wf()
        &&& self.v.wf()
    }
}

/// The state an instruction acts on.
///
/// Minimal subset of the architecture's global state required to support
/// instruction semantics in our user-space model.
pub ghost struct Machine {
    /// The general-purpose registers (`_R`).
    pub r: Seq<Bits<64>>,
    /// The current stack pointer.
    ///
    /// The architecture holds one per exception level and selects between them
    /// by reading execution state. Holding one here assumes that the level
    /// and the stack-pointer select do not change within an instruction.
    pub sp: Bits<64>,
    /// The program counter (`_PC`).
    pub pc: Bits<64>,
    pub pstate: Pstate,
}

impl Machine {
    /// Reports whether every register and flag fits its width, and the
    /// register file is the size the architecture declares.
    pub open spec fn wf(self) -> bool {
        &&& self.r.len() == num_gprs()
        &&& forall|i: int| 0 <= i < num_gprs() ==> (#[trigger] self.r[i]).wf()
        &&& self.sp.wf()
        &&& self.pc.wf()
        &&& self.pstate.wf()
    }

    /// The low `W` bits of general-purpose register `n` (`X{W}(n)`).
    ///
    /// Register 31 reads as zero rather than as the stack pointer.
    pub open spec fn x<const W: u64>(self, n: nat) -> Bits<W>
        recommends
            n <= num_gprs(),
            W == 8 || W == 16 || W == 32 || W == 64,
    {
        if n < num_gprs() {
            self.r[n as int].slice::<0, W>()
        } else if n == num_gprs() {
            Bits::<W>::zeros()
        } else {
            arbitrary()
        }
    }

    /// A register read is well formed.
    pub proof fn lemma_x_wf<const W: u64>(self, n: nat)
        requires
            n <= num_gprs(),
        ensures
            self.x::<W>(n).wf(),
    {
        Bits::<W>::lemma_zeros_wf();
        self.r[n as int].lemma_slice_wf::<0, W>();
    }

    /// Write `W` bits to general-purpose register `n` (`X{W}(n) = v`).
    ///
    /// A write to register 31 is discarded.
    pub open spec fn set_x<const W: u64>(self, n: nat, v: Bits<W>) -> Machine
        recommends
            n <= num_gprs(),
            W == 32 || W == 64,
            v.wf(),
    {
        if n < num_gprs() {
            Machine { r: self.r.update(n as int, v.zero_extend::<64>()), ..self }
        } else if n == num_gprs() {
            self
        } else {
            arbitrary()
        }
    }

    /// A register write is well formed.
    pub proof fn lemma_set_x_wf<const W: u64>(self, n: nat, v: Bits<W>)
        requires
            self.wf(),
            n <= num_gprs(),
            W <= 64,
            v.wf(),
        ensures
            self.set_x::<W>(n, v).wf(),
    {
        v.lemma_zero_extend_wf::<64>();
    }

    /// The low `W` bits of the current stack pointer (`SP{W}()`).
    pub open spec fn sp<const W: u64>(self) -> Bits<W>
        recommends
            W == 32 || W == 64,
    {
        self.sp.slice::<0, W>()
    }

    /// A stack-pointer read is well formed.
    pub proof fn lemma_sp_wf<const W: u64>(self)
        ensures
            self.sp::<W>().wf(),
    {
        self.sp.lemma_slice_wf::<0, W>();
    }

    /// Write `W` bits to the current stack pointer (`SP{W}() = v`).
    pub open spec fn set_sp<const W: u64>(self, v: Bits<W>) -> Machine
        recommends
            W == 32 || W == 64,
            v.wf(),
    {
        Machine { sp: v.zero_extend::<64>(), ..self }
    }

    /// A stack-pointer write is well formed.
    pub proof fn lemma_set_sp_wf<const W: u64>(self, v: Bits<W>)
        requires
            self.wf(),
            W <= 64,
            v.wf(),
        ensures
            self.set_sp::<W>(v).wf(),
    {
        v.lemma_zero_extend_wf::<64>();
    }
}

/// A register reads back what was written, and the others are left alone.
proof fn test_x() {
    assert forall|s: Machine, v: Bits<64>, d: nat, n: nat|
        s.wf() && v.wf() && d < num_gprs() && n < num_gprs() && d != n implies {
        &&& s.set_x::<64>(d, v).x::<64>(d) == v
        &&& #[trigger] s.set_x::<64>(d, v).x::<64>(n) == s.x::<64>(n)
    } by {
        lemma2_to64();
    }
}

/// Register 31 reads as zero, and a write to it is discarded.
proof fn test_x_at_31() {
    assert forall|s: Machine, v: Bits<64>| #[trigger] s.set_x::<64>(31, v) == s by {}
    assert forall|s: Machine| (#[trigger] s.x::<64>(31)).uint() == 0 by {}
}

/// A narrow read takes the low bits of the register.
proof fn test_x_narrow() {
    assert forall|s: Machine| s.wf() implies (#[trigger] s.set_x::<64>(
        3,
        Bits::<64>::new(0x1234_5678_9abc_def0),
    )).x::<32>(3).uint() == 0x9abc_def0 by {
        lemma2_to64();
    }
}

/// A narrow write zero extends into the register.
proof fn test_set_x_zero_extends() {
    assert forall|s: Machine| s.wf() implies (#[trigger] s.set_x::<32>(
        3,
        Bits::<32>::new(0xffff_ffff),
    )).x::<64>(3).uint() == 0xffff_ffff by {
        lemma2_to64();
    }
}

/// The stack pointer reads back what was written, at either width.
proof fn test_sp() {
    assert forall|s: Machine| s.wf() implies {
        let t = #[trigger] s.set_sp::<64>(Bits::<64>::new(0x1234_5678_9abc_def0));
        &&& t.sp::<64>().uint() == 0x1234_5678_9abc_def0
        &&& t.sp::<32>().uint() == 0x9abc_def0
    } by {
        lemma2_to64();
    }
}

} // verus!
