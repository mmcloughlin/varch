//! What each instruction does to the machine, one function per encoding.
//!
//! An encoding is named as RFC 9669 names it, a triple Section 4.1 introduces
//! at "{ADD, X, ALU}, where 'code' = ADD, 'source' = X, and 'class' = ALU".
//! Arguments follow the encoding's fields rather than the mnemonic's operands.
// Lint relaxations for ghost code only the Verus build sees.
#![cfg_attr(
    verus_keep_ghost,
    expect(
        non_snake_case,
        reason = "names from the standard do not match Rust conventions"
    )
)]
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use sem::bits::Bits;

#[cfg(verus_keep_ghost)]
use crate::{
    execution::{Execution, Outcome},
    machine::Machine,
};

verus! {

/// `{ADD, X, ALU64}`, 64-bit addition with a register source.
///
/// RFC 9669 Section 4.1 gives `{ADD, X, ALU64}` as "dst = dst + src", with
/// "Underflow and overflow are allowed during arithmetic operations, meaning
/// the 64-bit or 32-bit value will wrap".
pub open spec fn ADD_X_ALU64(state: Machine, src_reg: Bits<4>, dst_reg: Bits<4>) -> Execution {
    let dst = state.r::<64>(dst_reg.uint());
    let src = state.r::<64>(src_reg.uint());
    let result = dst.add(src);
    Execution { state: state.set_r::<64>(dst_reg.uint(), result), outcome: Outcome::Retired }
}

/// `{MUL, X, ALU64}`, 64-bit multiplication with a register source.
///
/// RFC 9669 Section 4.1 gives no worked example, so the operation is its
/// arithmetic table's "dst *= src" and the prose's "Underflow and overflow are
/// allowed during arithmetic operations, meaning the 64-bit or 32-bit value
/// will wrap".
pub open spec fn MUL_X_ALU64(state: Machine, src_reg: Bits<4>, dst_reg: Bits<4>) -> Execution {
    let dst = state.r::<64>(dst_reg.uint());
    let src = state.r::<64>(src_reg.uint());
    let result = Bits::<64>::trunc((dst.uint() * src.uint()) as int);
    Execution { state: state.set_r::<64>(dst_reg.uint(), result), outcome: Outcome::Retired }
}

} // verus!
#[cfg(verus_keep_ghost)]
mod spec_tests {
    use vstd::arithmetic::power2::lemma2_to64;
    use vstd::prelude::*;

    use sem::bits::Bits;

    use super::{ADD_X_ALU64, MUL_X_ALU64};
    use crate::machine::{Machine, num_regs};

    /// Prove that an instruction takes `dst` and `src` to `want`.
    ///
    /// A case reads as RFC 9669's description column does, `op(dst, src)`
    /// against the value the destination register ends up holding. The two
    /// operands sit in different registers and take different values, so a
    /// transposed pair fails rather than agreeing with itself.
    macro_rules! alu64_case {
        ( $name:ident : $op:ident ( $dst:expr, $src:expr ) == $want:expr ) => {
            verus! {
                proof fn $name(s: Machine, src_reg: nat, dst_reg: nat)
                    requires
                        s.wf(),
                        src_reg < num_regs(),
                        dst_reg < num_regs(),
                        src_reg != dst_reg,
                {
                    lemma2_to64();
                    let t = s.set_r::<64>(dst_reg, Bits::<64>::new($dst));
                    let t = t.set_r::<64>(src_reg, Bits::<64>::new($src));
                    // Name the operands before the result, so a product is
                    // folded from two literals rather than searched for.
                    assert(t.r::<64>(dst_reg).uint() == $dst);
                    assert(t.r::<64>(src_reg).uint() == $src);
                    let e = $op(t, Bits::<4>::new(src_reg), Bits::<4>::new(dst_reg));
                    assert(e.state.r::<64>(dst_reg).uint() == $want);
                }
            }
        };
    }

    alu64_case!(test_add: ADD_X_ALU64(3, 4) == 7);
    alu64_case!(test_add_wraps: ADD_X_ALU64(0xffff_ffff_ffff_ffff, 2) == 1);
    alu64_case!(test_mul: MUL_X_ALU64(3, 4) == 12);
    alu64_case!(test_mul_wraps: MUL_X_ALU64(0x1_0000_0000, 0x1_0000_0002) == 0x2_0000_0000);
}
