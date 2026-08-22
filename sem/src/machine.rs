//! The state an instruction acts on, and the accessors that reach it.
//!
//! Each accessor is a transcription of the ASL accessor it is named for, so
//! where the architecture writes a case the definition writes the same case.
use vstd::prelude::*;

use crate::bits::Bits;

verus! {

#[cfg(verus_keep_ghost)]
use vstd::arithmetic::power2::{lemma2_to64, lemma_pow2_strictly_increases};

/// The number of general-purpose registers.
///
/// It is also the register number the architecture keeps back: the registers
/// are numbered up to one below it, and the number itself names the zero
/// register or the stack pointer, depending on the instruction.
#[verifier::inline]
pub open spec fn num_gprs() -> nat {
    31
}

/// The process state (ASL's `PSTATE`), holding the four condition flags.
///
/// ASL declares `PSTATE` as a collection of thirty-three storage elements.
/// These four are the ones an instruction reads and writes directly; the rest
/// are interrupt masks, debug state and execution state, which an instruction
/// reaches only through a subsystem described by hand.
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
pub ghost struct Machine {
    /// The general-purpose registers (ASL's `_R`).
    pub r: Seq<Bits<64>>,
    /// The current stack pointer.
    ///
    /// ASL holds one per exception level and selects between them by reading
    /// execution state, so holding a single one assumes the level and the
    /// stack-pointer select do not change within an instruction.
    pub sp: Bits<64>,
    /// The program counter (ASL's `_PC`).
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

    /// The low `W` bits of general-purpose register `n` (ASL's `X{W}(n)`).
    ///
    /// Register 31 reads as zero rather than as the stack pointer, which is
    /// the architecture's own definition of this accessor. The caller must
    /// ensure the register number is no greater than 31.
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

    /// Write `W` bits to general-purpose register `n` (ASL's `X{W}(n) = v`).
    ///
    /// The value is zero extended to the full register, and a write to
    /// register 31 is discarded. The caller must ensure the register number is
    /// no greater than 31.
    pub open spec fn set_x<const W: u64>(self, n: nat, v: Bits<W>) -> Machine
        recommends
            n <= num_gprs(),
            W == 32 || W == 64,
            v.wf(),
    {
        if n < num_gprs() {
            Machine { r: self.r.update(n as int, Bits::<64>::new(v.x)), ..self }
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
        if W < 64 {
            lemma_pow2_strictly_increases(W as nat, 64);
        }
    }

    /// The low `W` bits of the current stack pointer (ASL's `SP{W}()`).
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

    /// Write `W` bits to the current stack pointer (ASL's `SP{W}() = v`).
    ///
    /// The value is zero extended to the full 64 bits.
    pub open spec fn set_sp<const W: u64>(self, v: Bits<W>) -> Machine
        recommends
            W == 32 || W == 64,
            v.wf(),
    {
        Machine { sp: Bits::<64>::new(v.x), ..self }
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
        if W < 64 {
            lemma_pow2_strictly_increases(W as nat, 64);
        }
    }
}

/// A machine holding zero everywhere, which the tests below write into.
spec fn zeroed() -> Machine {
    Machine {
        r: Seq::new(num_gprs(), |i: int| Bits::<64>::zeros()),
        sp: Bits::<64>::zeros(),
        pc: Bits::<64>::zeros(),
        pstate: Pstate {
            n: Bits::<1>::zeros(),
            z: Bits::<1>::zeros(),
            c: Bits::<1>::zeros(),
            v: Bits::<1>::zeros(),
        },
    }
}

/// A register reads back what was written, leaving the others alone.
proof fn test_x() {
    lemma2_to64();
    let s = zeroed().set_x::<64>(3, Bits::<64>::new(0x1234_5678_9abc_def0));
    assert(s.x::<64>(3).uint() == 0x1234_5678_9abc_def0);
    assert(s.x::<64>(4).uint() == 0);
}

/// Register 31 reads as zero, and a write to it is discarded.
proof fn test_x_at_31() {
    let s = zeroed().set_x::<64>(31, Bits::<64>::new(1));
    assert(s.x::<64>(31).uint() == 0);
    assert(s == zeroed());
}

/// A narrow read takes the low bits of the register.
proof fn test_x_narrow() {
    lemma2_to64();
    let s = zeroed().set_x::<64>(3, Bits::<64>::new(0x1234_5678_9abc_def0));
    assert(s.x::<32>(3).uint() == 0x9abc_def0);
}

/// A narrow write zero extends into the register.
proof fn test_set_x_zero_extends() {
    lemma2_to64();
    let s = zeroed().set_x::<64>(3, Bits::<64>::new(0x1234_5678_9abc_def0));
    let t = s.set_x::<32>(3, Bits::<32>::new(0xffff_ffff));
    assert(t.x::<64>(3).uint() == 0xffff_ffff);
}

/// The stack pointer reads back what was written, at either width.
proof fn test_sp() {
    lemma2_to64();
    let s = zeroed().set_sp::<64>(Bits::<64>::new(0x1234_5678_9abc_def0));
    assert(s.sp::<64>().uint() == 0x1234_5678_9abc_def0);
    assert(s.sp::<32>().uint() == 0x9abc_def0);
}

} // verus!
