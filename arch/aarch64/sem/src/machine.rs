//! Machine state acted on by encoding semantics.
use vstd::prelude::*;

use aslstd::bits::Bits;

verus! {

#[cfg(verus_keep_ghost)]
use vstd::arithmetic::{div_mod::lemma_small_mod, power2::{lemma2_to64, pow2}};

/// The number of general-purpose registers.
///
/// This is also the reserved general-purpose register index, read as zero or
/// the stack pointer depending on the instruction.
#[verifier::inline]
pub open spec fn num_gprs() -> nat {
    31
}

/// The process state (`PSTATE`).
///
/// This is a minimal subset of the architecture's `PSTATE` required to support
/// the instruction semantics. The full state has 30+ fields; the rest relate
/// to subsystems outside our user-space machine model.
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
    /// The architecture has one per exception level. Our target runs at one
    /// level, so one is enough.
    pub sp: Bits<64>,
    /// The program counter (`_PC`).
    pub pc: Bits<64>,
    pub pstate: Pstate,
    /// The next value of `PSTATE.BTYPE` at the end of the cycle (`BTypeNext`).
    ///
    /// An indirect branch records its type here. Between instructions,
    /// `PSTATE.BTYPE` takes the value of `BTypeNext`. Branch target
    /// identification then checks the instruction branched to against it.
    pub b_type_next: Bits<2>,
}

impl Machine {
    /// Reports whether every value fits its width and no register is missing.
    pub open spec fn wf(self) -> bool {
        &&& self.r.len() == num_gprs()
        &&& forall|i: int| 0 <= i < num_gprs() ==> (#[trigger] self.r[i]).wf()
        &&& self.sp.wf()
        &&& self.pc.wf()
        &&& self.pstate.wf()
        &&& self.b_type_next.wf()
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
        if n == num_gprs() {
            Bits::<W>::lemma_zeros_wf();
        } else {
            self.r[n as int].lemma_slice_wf::<0, W>();
        }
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

    /// Reading a register just written gives the value written.
    pub broadcast proof fn lemma_set_x_same<const W: u64>(self, n: nat, v: Bits<W>)
        requires
            self.wf(),
            n < num_gprs(),
            v.wf(),
        ensures
            #[trigger] self.set_x::<W>(n, v).x::<W>(n) == v,
    {
        lemma2_to64();
        lemma_small_mod(v.x, pow2(W as nat));
    }

    /// Reading another register after a write gives what it held before.
    pub broadcast proof fn lemma_set_x_different<const W: u64, const R: u64>(
        self,
        d: nat,
        v: Bits<W>,
        n: nat,
    )
        requires
            self.wf(),
            d <= num_gprs(),
            n <= num_gprs(),
            d != n,
        ensures
            #[trigger] self.set_x::<W>(d, v).x::<R>(n) == self.x::<R>(n),
    {
    }

    /// Writing a register twice leaves the second value.
    pub broadcast proof fn lemma_set_x_overwrite<const W1: u64, const W2: u64>(
        self,
        n: nat,
        v1: Bits<W1>,
        v2: Bits<W2>,
    )
        requires
            self.wf(),
            n <= num_gprs(),
        ensures
            #[trigger] self.set_x::<W1>(n, v1).set_x::<W2>(n, v2) == self.set_x::<W2>(n, v2),
    {
        if n < num_gprs() {
            assert(self.set_x::<W1>(n, v1).set_x::<W2>(n, v2).r =~= self.set_x::<W2>(n, v2).r);
        }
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

#[cfg(verus_keep_ghost)]
mod spec_tests {
    use super::*;

    /// A register reads back what was written, and the others are left alone.
    proof fn test_x(s: Machine, v: Bits<64>, d: nat, n: nat)
        requires
            s.wf(),
            v.wf(),
            d < num_gprs(),
            n < num_gprs(),
            d != n,
    {
        lemma2_to64();
        assert(s.set_x::<64>(d, v).x::<64>(d) == v);
        assert(s.set_x::<64>(d, v).x::<64>(n) == s.x::<64>(n));
    }

    /// Register 31 reads as zero, and a write to it is discarded.
    proof fn test_x_at_31(s: Machine, v: Bits<64>) {
        assert(s.set_x::<64>(31, v) == s);
        assert(s.x::<64>(31).uint() == 0);
    }

    /// A narrow read takes the low bits of the register.
    proof fn test_x_narrow(s: Machine)
        requires
            s.wf(),
    {
        lemma2_to64();
        let t = s.set_x::<64>(3, Bits::<64>::new(0x1234_5678_9abc_def0));
        assert(t.x::<32>(3).uint() == 0x9abc_def0);
    }

    /// A narrow write zero extends into the register.
    proof fn test_set_x_zero_extends(s: Machine)
        requires
            s.wf(),
    {
        lemma2_to64();
        let t = s.set_x::<32>(3, Bits::<32>::new(0xffff_ffff));
        assert(t.x::<64>(3).uint() == 0xffff_ffff);
    }

    /// The stack pointer reads back what was written, at either width.
    proof fn test_sp(s: Machine)
        requires
            s.wf(),
    {
        lemma2_to64();
        let t = s.set_sp::<64>(Bits::<64>::new(0x1234_5678_9abc_def0));
        assert(t.sp::<64>().uint() == 0x1234_5678_9abc_def0);
        assert(t.sp::<32>().uint() == 0x9abc_def0);
    }

}

} // verus!
