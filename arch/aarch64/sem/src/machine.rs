//! Machine state and the operations derived semantics call on it.
use vstd::prelude::*;

use aslstd::bits::Bits;

use crate::memory::Memory;

verus! {

#[cfg(verus_keep_ghost)]
use crate::generated::declarations::MemOp;
#[cfg(verus_keep_ghost)]
use crate::memory::{is_access_width, AccessDescriptor};
#[cfg(verus_keep_ghost)]
use vstd::arithmetic::{
    div_mod::lemma_small_mod,
    power2::{lemma2_to64, lemma_pow2_strictly_increases, pow2},
};

/// The number of general-purpose registers.
///
/// This is also the reserved general-purpose register index, read as zero or
/// the stack pointer depending on the instruction.
#[verifier::inline]
pub open spec fn num_gprs() -> nat {
    31
}

/// The number of SIMD&FP registers.
#[verifier::inline]
pub open spec fn num_vregs() -> nat {
    32
}

/// Reports whether `w` is a width a SIMD&FP register is accessed at.
#[verifier::inline]
pub open spec fn is_vreg_width(w: u64) -> bool {
    w == 8 || w == 16 || w == 32 || w == 64 || w == 128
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
    /// The SIMD&FP registers (`_Z`), each its low 128 bits.
    ///
    /// The architecture sizes them for the longest SVE vector. Our target does
    /// not implement SVE or SME, so only the low 128 bits can be read.
    pub z: Seq<Bits<128>>,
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
    /// The memory addressed by the `Mem` accessor.
    pub memory: Memory,
    /// Whether the current instruction has branched (`BranchTaken`).
    ///
    /// This is not architectural state. It is added to the model to implement
    /// the full instruction step. Branch instructions set it when they update
    /// the program counter. If not set, the instruction did not branch and the
    /// program counter should advance to fall through to the next instruction.
    pub branch_taken: bool,
}

impl Machine {
    /// Reports whether every value fits its width and no register is missing.
    pub open spec fn wf(self) -> bool {
        &&& self.r.len() == num_gprs()
        &&& forall|i: int| 0 <= i < num_gprs() ==> (#[trigger] self.r[i]).wf()
        &&& self.z.len() == num_vregs()
        &&& forall|i: int| 0 <= i < num_vregs() ==> (#[trigger] self.z[i]).wf()
        &&& self.sp.wf()
        &&& self.pc.wf()
        &&& self.pstate.wf()
        &&& self.b_type_next.wf()
    }

    /// Read the low `W` bits of general-purpose register `n` (`X{W}(n)`).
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
    pub proof fn lemma_set_x_same<const W: u64>(self, n: nat, v: Bits<W>)
        requires
            self.wf(),
            n < num_gprs(),
            v.wf(),
        ensures
            self.set_x::<W>(n, v).x::<W>(n) == v,
    {
        lemma2_to64();
        lemma_small_mod(v.x, pow2(W as nat));
    }

    /// Reading another register after a write gives what it held before.
    pub proof fn lemma_set_x_different<const W: u64, const R: u64>(self, d: nat, v: Bits<W>, n: nat)
        requires
            self.wf(),
            d <= num_gprs(),
            n <= num_gprs(),
            d != n,
        ensures
            self.set_x::<W>(d, v).x::<R>(n) == self.x::<R>(n),
    {
    }

    /// Writing a register twice leaves the second value.
    pub proof fn lemma_set_x_overwrite<const W1: u64, const W2: u64>(
        self,
        n: nat,
        v1: Bits<W1>,
        v2: Bits<W2>,
    )
        requires
            self.wf(),
            n <= num_gprs(),
        ensures
            self.set_x::<W1>(n, v1).set_x::<W2>(n, v2) == self.set_x::<W2>(n, v2),
    {
        if n < num_gprs() {
            assert(self.set_x::<W1>(n, v1).set_x::<W2>(n, v2).r =~= self.set_x::<W2>(n, v2).r);
        }
    }

    /// Read the low `W` bits of SIMD&FP register `n` (`V{W}(n)`).
    pub open spec fn v<const W: u64>(self, n: nat) -> Bits<W>
        recommends
            n < num_vregs(),
            is_vreg_width(W),
    {
        if n < num_vregs() {
            self.z[n as int].slice::<0, W>()
        } else {
            arbitrary()
        }
    }

    /// A SIMD&FP register read is well formed.
    pub proof fn lemma_v_wf<const W: u64>(self, n: nat)
        requires
            n < num_vregs(),
        ensures
            self.v::<W>(n).wf(),
    {
        self.z[n as int].lemma_slice_wf::<0, W>();
    }

    /// Write `W` bits to SIMD&FP register `n` (`V{W}(n) = v`).
    ///
    /// The bits above `W` are zeroed.
    pub open spec fn set_v<const W: u64>(self, n: nat, v: Bits<W>) -> Machine
        recommends
            n < num_vregs(),
            is_vreg_width(W),
            v.wf(),
    {
        if n < num_vregs() {
            Machine { z: self.z.update(n as int, v.zero_extend::<128>()), ..self }
        } else {
            arbitrary()
        }
    }

    /// A SIMD&FP register write is well formed.
    pub proof fn lemma_set_v_wf<const W: u64>(self, n: nat, v: Bits<W>)
        requires
            self.wf(),
            n < num_vregs(),
            W <= 128,
            v.wf(),
        ensures
            self.set_v::<W>(n, v).wf(),
    {
        v.lemma_zero_extend_wf::<128>();
    }

    /// Reading a SIMD&FP register just written gives the value written.
    pub proof fn lemma_set_v_same<const W: u64>(self, n: nat, v: Bits<W>)
        requires
            self.wf(),
            n < num_vregs(),
            v.wf(),
        ensures
            self.set_v::<W>(n, v).v::<W>(n) == v,
    {
        lemma2_to64();
        lemma_small_mod(v.x, pow2(W as nat));
    }

    /// Reading another SIMD&FP register after a write gives what it held
    /// before.
    pub proof fn lemma_set_v_different<const W: u64, const R: u64>(self, d: nat, v: Bits<W>, n: nat)
        requires
            self.wf(),
            d < num_vregs(),
            n < num_vregs(),
            d != n,
        ensures
            self.set_v::<W>(d, v).v::<R>(n) == self.v::<R>(n),
    {
    }

    /// Writing a SIMD&FP register twice leaves the second value.
    pub proof fn lemma_set_v_overwrite<const W1: u64, const W2: u64>(
        self,
        n: nat,
        v1: Bits<W1>,
        v2: Bits<W2>,
    )
        requires
            self.wf(),
            n < num_vregs(),
        ensures
            self.set_v::<W1>(n, v1).set_v::<W2>(n, v2) == self.set_v::<W2>(n, v2),
    {
        assert(self.set_v::<W1>(n, v1).set_v::<W2>(n, v2).z =~= self.set_v::<W2>(n, v2).z);
    }

    /// Read the low `W` bits of the current stack pointer (`SP{W}()`).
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

    /// Read the low `W` bits of register `n` or the stack pointer (`<Xn|SP>`).
    ///
    /// Register 31 reads as the stack pointer rather than as zero.
    pub open spec fn x_sp<const W: u64>(self, n: nat) -> Bits<W>
        recommends
            n <= num_gprs(),
            W == 32 || W == 64,
    {
        if n == num_gprs() {
            self.sp::<W>()
        } else {
            self.x::<W>(n)
        }
    }

    /// A base-register read is well formed.
    pub proof fn lemma_x_sp_wf<const W: u64>(self, n: nat)
        requires
            n <= num_gprs(),
        ensures
            self.x_sp::<W>(n).wf(),
    {
        if n == num_gprs() {
            self.lemma_sp_wf::<W>();
        } else {
            self.lemma_x_wf::<W>(n);
        }
    }

    /// Read `W` bits from memory at `address` (`Mem{W}(address, accdesc)`).
    pub open spec fn mem<const W: u64>(self, address: Bits<64>, _accdesc: AccessDescriptor) -> Bits<
        W,
    >
        recommends
            is_access_width(W),
            address.wf(),
    {
        self.memory.read::<W>(address)
    }

    /// A memory read is well formed.
    pub proof fn lemma_mem_wf<const W: u64>(self, address: Bits<64>, accdesc: AccessDescriptor)
        requires
            is_access_width(W),
        ensures
            self.mem::<W>(address, accdesc).wf(),
    {
        self.memory.lemma_read_wf::<W>(address);
    }

    /// Write `W` bits to memory at `address` (`Mem{W}(address, accdesc) = v`).
    pub open spec fn set_mem<const W: u64>(
        self,
        address: Bits<64>,
        _accdesc: AccessDescriptor,
        v: Bits<W>,
    ) -> Machine
        recommends
            is_access_width(W),
            address.wf(),
            v.wf(),
    {
        Machine { memory: self.memory.write::<W>(address, v), ..self }
    }

    /// Access descriptor for a general-purpose register load or store without
    /// exclusive or ordering semantics (`CreateAccDescGPR`).
    pub open spec fn create_acc_desc_gpr(
        self,
        _memop: MemOp,
        _nontemporal: bool,
        _privileged: bool,
        _tagchecked: bool,
        _rt: nat,
    ) -> AccessDescriptor {
        AccessDescriptor
    }

    /// Access descriptor for a general-purpose register pair load or store
    /// without exclusive or ordering semantics (`CreateAccDescGPR`).
    pub open spec fn create_acc_desc_gpr_pair(
        self,
        _memop: MemOp,
        _nontemporal: bool,
        _privileged: bool,
        _tagchecked: bool,
        _ispair: bool,
        _rt: nat,
        _rt2: nat,
    ) -> AccessDescriptor {
        AccessDescriptor
    }

    /// Access descriptor for a general-purpose register load or store with
    /// exclusive semantics (`CreateAccDescExLDST`).
    pub open spec fn create_acc_desc_ex_ldst(
        self,
        _memop: MemOp,
        _acqrel: bool,
        _tagchecked: bool,
        _privileged: bool,
        _rt: nat,
    ) -> AccessDescriptor {
        AccessDescriptor
    }

    /// Access descriptor for a general-purpose register pair load or store with
    /// exclusive semantics (`CreateAccDescExLDST`).
    pub open spec fn create_acc_desc_ex_ldst_pair(
        self,
        _memop: MemOp,
        _acqrel: bool,
        _tagchecked: bool,
        _privileged: bool,
        _ispair: bool,
        _rt: nat,
        _rt2: nat,
    ) -> AccessDescriptor {
        AccessDescriptor
    }

    /// Access descriptor for a general-purpose register load or store with
    /// ordering semantics (`CreateAccDescAcqRel`).
    pub open spec fn create_acc_desc_acq_rel(
        self,
        _memop: MemOp,
        _tagchecked: bool,
        _acqsc: bool,
        _rt: nat,
    ) -> AccessDescriptor {
        AccessDescriptor
    }

    /// Access descriptor for a SIMD&FP register load or store
    /// (`CreateAccDescASIMD`).
    pub open spec fn create_acc_desc_asimd(
        self,
        _memop: MemOp,
        _nontemporal: bool,
        _tagchecked: bool,
        _privileged: bool,
    ) -> AccessDescriptor {
        AccessDescriptor
    }

    /// Access descriptor for a SIMD&FP register pair load or store
    /// (`CreateAccDescASIMD`).
    pub open spec fn create_acc_desc_asimd_pair(
        self,
        _memop: MemOp,
        _nontemporal: bool,
        _tagchecked: bool,
        _privileged: bool,
        _ispair: bool,
    ) -> AccessDescriptor {
        AccessDescriptor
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
        s.lemma_set_x_same::<64>(3, Bits::<64>::new(0x1234_5678_9abc_def0));
        assert(t.x::<32>(3).uint() == 0x9abc_def0);
    }

    /// A narrow write zero extends into the register.
    proof fn test_set_x_zero_extends(s: Machine)
        requires
            s.wf(),
    {
        lemma2_to64();
        let t = s.set_x::<32>(3, Bits::<32>::new(0xffff_ffff));
        s.lemma_set_x_same::<32>(3, Bits::<32>::new(0xffff_ffff));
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

    /// A SIMD&FP register reads back what was written, and the others are left
    /// alone.
    proof fn test_v(s: Machine, v: Bits<128>, d: nat, n: nat)
        requires
            s.wf(),
            v.wf(),
            d < num_vregs(),
            n < num_vregs(),
            d != n,
    {
        s.lemma_set_v_same::<128>(d, v);
        assert(s.set_v::<128>(d, v).v::<128>(d) == v);
        assert(s.set_v::<128>(d, v).v::<128>(n) == s.v::<128>(n));
    }

    /// A narrow write zeroes the bits above it, and a narrow read takes the low
    /// bits.
    proof fn test_v_narrow(s: Machine)
        requires
            s.wf(),
    {
        lemma2_to64();
        lemma_pow2_strictly_increases(64, 128);
        lemma_small_mod(0x1234_5678_9abc_def0, pow2(128));
        let t = s.set_v::<64>(7, Bits::<64>::new(0x1234_5678_9abc_def0));
        s.lemma_set_v_same::<64>(7, Bits::<64>::new(0x1234_5678_9abc_def0));
        assert(t.v::<128>(7).uint() == 0x1234_5678_9abc_def0);
        assert(t.v::<32>(7).uint() == 0x9abc_def0);
    }

}

} // verus!
