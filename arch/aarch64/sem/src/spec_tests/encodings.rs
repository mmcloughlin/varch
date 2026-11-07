//! Tests of the specifications derived for each encoding.
use vstd::arithmetic::power::pow;
use vstd::arithmetic::power2::{lemma2_to64, pow2};
use vstd::prelude::*;

use crate::{
    encodings::{
        add_64_addsub_ext::ADD_64_addsub_ext, add_64_addsub_shift::ADD_64_addsub_shift,
        and_64_log_imm::AND_64_log_imm, b_only_branch_imm::B_only_branch_imm,
        b_only_condbranch::B_only_condbranch, clz_64_dp_1src::CLZ_64_dp_1src,
        cnt_asimdmisc_r::CNT_asimdmisc_R, fmov_s32_float2int::FMOV_S32_float2int,
        ldaxr_lr64_ldstexclr::LDAXR_LR64_ldstexclr, ldp_64_ldstpair_off::LDP_64_ldstpair_off,
        ldp_d_ldstpair_post::LDP_D_ldstpair_post, ldr_64_ldst_immpre::LDR_64_ldst_immpre,
        ldr_64_ldst_regoff::LDR_64_ldst_regoff, prfm_p_ldst_pos::PRFM_P_ldst_pos,
        rev_64_dp_1src::REV_64_dp_1src, stlxp_sp64_ldstexclp::STLXP_SP64_ldstexclp,
        stp_64_ldstpair_off::STP_64_ldstpair_off, stp_d_ldstpair_pre::STP_D_ldstpair_pre,
        str_64_ldst_immpre::STR_64_ldst_immpre, stxr_sr64_ldstexclr::STXR_SR64_ldstexclr,
        tbz_only_testbranch::TBZ_only_testbranch, udf_only_perm_undef::UDF_only_perm_undef,
        umov_asimdins_w_w::UMOV_asimdins_W_w, umov_asimdins_x_x::UMOV_asimdins_X_x,
    },
    execution::{Execution, Outcome},
    machine::Machine,
    memory::AccessDescriptor,
};
use aslstd::bits::Bits;

verus! {

/// Expected behavior of the `B_only_branch_imm` instruction.
///
/// Branches to its own address plus the immediate read as signed and scaled
/// by the width of an instruction, and sets `branch_taken`.
spec fn expected_b_only_branch_imm(state: Machine, imm26: Bits<26>) -> Execution {
    let target = state.pc.add_int(imm26.sint() * 4);
    Execution {
        state: Machine { pc: target, branch_taken: true, ..state },
        outcome: Outcome::Retired,
    }
}

/// The derived branch computes a relative target from a scaled offset.
proof fn test_b_only_branch_imm(state: Machine, imm26: Bits<26>) {
    lemma2_to64();
    let offset = Bits::<28>::concat::<26, 2>(imm26, Bits::<2>::new(0));
    assert(offset.sint() == imm26.sint() * 4);
    state.pc.lemma_add_sign_extend(offset);
    assert(imm26.wf() ==> B_only_branch_imm(state, imm26) == expected_b_only_branch_imm(
        state,
        imm26,
    ));
}

/// A conditional branch on `EQ` sets `branch_taken` exactly when the zero flag
/// is set.
proof fn test_b_only_condbranch_branch_taken(state: Machine, imm19: Bits<19>)
    requires
        !state.branch_taken,
{
    lemma2_to64();
    let cond_eq = Bits::<4>::new(0);
    let exec = B_only_condbranch(state, imm19, cond_eq);
    assert(exec.state.branch_taken == (state.pstate.z == Bits::<1>::new(1)));
}

/// Testing bit 40 of an X register branches when the bit is zero.
proof fn test_tbz_only_testbranch_x(state: Machine, imm14: Bits<14>, rt: Bits<5>)
    requires
        state.wf(),
        rt.wf(),
        !state.branch_taken,
{
    lemma2_to64();
    let exec = TBZ_only_testbranch(state, Bits::<1>::new(1), Bits::<5>::new(8), imm14, rt);
    let bit = state.x::<64>(rt.uint()).bit(40);
    assert(exec.state.branch_taken == (bit == Bits::<1>::new(0)));
}

/// Testing bit 5 of a W register branches when the bit is zero.
proof fn test_tbz_only_testbranch_w(state: Machine, imm14: Bits<14>, rt: Bits<5>)
    requires
        state.wf(),
        rt.wf(),
        !state.branch_taken,
{
    lemma2_to64();
    let exec = TBZ_only_testbranch(state, Bits::<1>::new(0), Bits::<5>::new(5), imm14, rt);
    let bit = state.x::<32>(rt.uint()).bit(5);
    assert(exec.state.branch_taken == (bit == Bits::<1>::new(0)));
}

/// A non-branching instruction such as addition does not set `branch_taken`.
proof fn test_add_64_addsub_shift_branch_taken(
    state: Machine,
    shift: Bits<2>,
    rm: Bits<5>,
    imm6: Bits<6>,
    rn: Bits<5>,
    rd: Bits<5>,
)
    requires
        rd.wf(),
        !state.branch_taken,
{
    lemma2_to64();
    let exec = ADD_64_addsub_shift(state, shift, rm, imm6, rn, rd);
    assert(!exec.state.branch_taken);
}

/// A register-offset load written `LSL #0` reads memory at the base register
/// plus the offset register.
proof fn test_ldr_64_ldst_regoff_lsl_0(state: Machine, rm: Bits<5>, rn: Bits<5>, rt: Bits<5>)
    requires
        state.wf(),
        rm.wf(),
        rn.wf(),
        rt.wf(),
{
    lemma2_to64();
    let exec = LDR_64_ldst_regoff(state, rm, Bits::<3>::new(3), Bits::<1>::new(0), rn, rt);
    let offset = state.x::<64>(rm.uint());
    state.lemma_x_wf::<64>(rm.uint());
    offset.lemma_lsl_zero();
    let address = state.x_sp::<64>(rn.uint()).add(offset);
    assert(exec.state == state.set_x::<64>(rt.uint(), state.mem::<64>(address, AccessDescriptor)));
    assert(exec.outcome == Outcome::Retired);
}

/// An extended-register addition written `UXTW #2` adds the low word of the
/// offset register, scaled by four.
#[verifier::spinoff_prover]
proof fn test_add_64_addsub_ext_uxtw_2(state: Machine, rm: Bits<5>, rn: Bits<5>, rd: Bits<5>)
    requires
        state.wf(),
        rm.wf(),
        rn.wf(),
        rd.wf(),
{
    lemma2_to64();
    let exec = ADD_64_addsub_ext(state, rm, Bits::<3>::new(2), Bits::<3>::new(2), rn, rd);
    let low = state.x::<64>(rm.uint()).x % pow2(32);
    let sum = (state.x_sp::<64>(rn.uint()).x + low * 4) % pow2(64);
    assert(exec.state.x_sp::<64>(rd.uint()).x == sum);
}

/// A prefetch is a no-op.
proof fn test_prfm_p_ldst_pos(state: Machine, imm12: Bits<12>, rn: Bits<5>, rt: Bits<5>) {
    assert(PRFM_P_ldst_pos(state, imm12, rn, rt) == Execution { state, outcome: Outcome::Retired });
}

/// A permanently undefined instruction takes an exception and preserves state.
proof fn test_udf_only_perm_undef(state: Machine, imm16: Bits<16>) {
    assert(UDF_only_perm_undef(state, imm16) == Execution { state, outcome: Outcome::Undefined });
}

/// A pre-indexed load with overlapping base and destination is undefined.
proof fn test_ldr_64_ldst_immpre_overlap(state: Machine, imm9: Bits<9>, rt: Bits<5>)
    requires
        rt.uint() != 31,
{
    assert(LDR_64_ldst_immpre(state, imm9, rt, rt) == Execution {
        state,
        outcome: Outcome::Undefined,
    });
}

/// A pre-indexed store with overlapping base and source is undefined.
proof fn test_str_64_ldst_immpre_overlap(state: Machine, imm9: Bits<9>, rt: Bits<5>)
    requires
        rt.uint() != 31,
{
    assert(STR_64_ldst_immpre(state, imm9, rt, rt) == Execution {
        state,
        outcome: Outcome::Undefined,
    });
}

/// A pre-indexed load reads at the base plus the offset, then writes the
/// address back to the base.
proof fn test_ldr_64_ldst_immpre(state: Machine, imm9: Bits<9>, rn: Bits<5>, rt: Bits<5>)
    requires
        state.wf(),
        rn.wf(),
        rt.wf(),
        rn != rt,
        rn.uint() != 31,
{
    let exec = LDR_64_ldst_immpre(state, imm9, rn, rt);
    let address = state.x::<64>(rn.uint()).add(imm9.sign_extend::<64>());
    let loaded = state.set_x::<64>(rt.uint(), state.mem::<64>(address, AccessDescriptor));
    assert(exec == Execution::retired(loaded.set_x::<64>(rn.uint(), address)));
}

/// A pair load puts the low half of its read in `Rt` and the high half in `Rt2`.
proof fn test_ldp_64_ldstpair_off(
    state: Machine,
    imm7: Bits<7>,
    rt2: Bits<5>,
    rn: Bits<5>,
    rt: Bits<5>,
)
    requires
        rt != rt2,
        rn.uint() != 31,
{
    let offset = Bits::<64>::concat::<61, 3>(
        imm7.sign_extend::<64>().slice::<0, 61>(),
        Bits::<3>::new(0),
    );
    let address = state.x::<64>(rn.uint()).add(offset);
    let data = state.mem::<128>(address, AccessDescriptor);
    let lower = data.slice::<0, 64>();
    let upper = data.slice::<64, 64>();
    let loaded = state.set_x::<64>(rt.uint(), lower).set_x::<64>(rt2.uint(), upper);
    assert(LDP_64_ldstpair_off(state, imm7, rt2, rn, rt) == Execution::retired(loaded));
}

/// A pair load into one register twice is undefined.
proof fn test_ldp_64_ldstpair_off_overlap(state: Machine, imm7: Bits<7>, rn: Bits<5>, rt: Bits<5>) {
    assert(LDP_64_ldstpair_off(state, imm7, rt, rn, rt) == Execution {
        state,
        outcome: Outcome::Undefined,
    });
}

/// A pair store writes `Rt` as the low half and `Rt2` as the high half.
proof fn test_stp_64_ldstpair_off(
    state: Machine,
    imm7: Bits<7>,
    rt2: Bits<5>,
    rn: Bits<5>,
    rt: Bits<5>,
)
    requires
        rn.uint() != 31,
{
    let offset = Bits::<64>::concat::<61, 3>(
        imm7.sign_extend::<64>().slice::<0, 61>(),
        Bits::<3>::new(0),
    );
    let address = state.x::<64>(rn.uint()).add(offset);
    let data = Bits::<128>::concat::<64, 64>(state.x::<64>(rt2.uint()), state.x::<64>(rt.uint()));
    assert(STP_64_ldstpair_off(state, imm7, rt2, rn, rt) == Execution::retired(
        state.set_mem::<128>(address, AccessDescriptor, data),
    ));
}

/// A store-exclusive that reports success has stored `Rt`.
proof fn test_stxr_sr64_ldstexclr(
    state: Machine,
    rs: Bits<5>,
    rt2: Bits<5>,
    rn: Bits<5>,
    rt: Bits<5>,
)
    requires
        rs != rt,
        rs != rn,
        rn.uint() != 31,
{
    let exec = STXR_SR64_ldstexclr(state, rs, rt2, rn, rt);
    let succeeded = exec.state.x::<32>(rs.uint()) == Bits::<32>::new(0);
    let address = state.x::<64>(rn.uint());
    let stored = state.set_mem::<64>(address, AccessDescriptor, state.x::<64>(rt.uint()));
    assert(succeeded ==> exec == Execution::retired(
        stored.set_x::<32>(rs.uint(), Bits::<32>::new(0)),
    ));
}

/// A load-acquire exclusive reads what a plain load reads.
proof fn test_ldaxr_lr64_ldstexclr(
    state: Machine,
    rs: Bits<5>,
    rt2: Bits<5>,
    rn: Bits<5>,
    rt: Bits<5>,
)
    requires
        rn.uint() != 31,
{
    let address = state.x::<64>(rn.uint());
    let data = state.mem::<64>(address, AccessDescriptor);
    assert(LDAXR_LR64_ldstexclr(state, rs, rt2, rn, rt) == Execution::retired(
        state.set_x::<64>(rt.uint(), data),
    ));
}

/// A store-release exclusive pair that reports success has written `Rt` as the
/// low half and `Rt2` as the high half.
proof fn test_stlxp_sp64_ldstexclp(
    state: Machine,
    rs: Bits<5>,
    rt2: Bits<5>,
    rn: Bits<5>,
    rt: Bits<5>,
)
    requires
        rs != rt,
        rs != rt2,
        rs != rn,
        rn.uint() != 31,
{
    let exec = STLXP_SP64_ldstexclp(state, rs, rt2, rn, rt);
    let succeeded = exec.state.x::<32>(rs.uint()) == Bits::<32>::new(0);
    let address = state.x::<64>(rn.uint());
    let data = Bits::<128>::concat::<64, 64>(state.x::<64>(rt2.uint()), state.x::<64>(rt.uint()));
    let stored = state.set_mem::<128>(address, AccessDescriptor, data);
    assert(succeeded ==> exec == Execution::retired(
        stored.set_x::<32>(rs.uint(), Bits::<32>::new(0)),
    ));
}

/// `AND` with the immediate `0xff` keeps the low byte.
proof fn test_and_64_log_imm_low_byte(state: Machine, rn: Bits<5>, rd: Bits<5>)
    requires
        rd.uint() < 31,
{
    reveal(pow);
    assert(AND_64_log_imm(state, Bits::<1>::new(1), Bits::<6>::new(0), Bits::<6>::new(7), rn, rd)
        == Execution::retired(
        state.set_x::<64>(rd.uint(), state.x::<64>(rn.uint()).and(Bits::<64>::new(0xff))),
    )) by (compute);
}

/// A logical immediate whose element is all ones is undefined.
proof fn test_and_64_log_imm_all_ones(state: Machine, immr: Bits<6>, rn: Bits<5>, rd: Bits<5>) {
    reveal(pow);
    assert(AND_64_log_imm(state, Bits::<1>::new(1), immr, Bits::<6>::new(63), rn, rd) == Execution {
        state,
        outcome: Outcome::Undefined,
    }) by (compute_only);
}

/// `REV` reverses the bytes of a doubleword.
proof fn test_rev_64_dp_1src(state: Machine, rn: Bits<5>, rd: Bits<5>)
    requires
        state.wf(),
        rn.uint() < 31,
        rd.uint() < 31,
{
    lemma2_to64();
    assert(REV_64_dp_1src(
        state.set_x(rn.uint(), Bits::<64>::new(0x0102_0304_0506_0708)),
        rn,
        rd,
    ).state.x::<64>(rd.uint()) == Bits::<64>::new(0x0807_0605_0403_0201)) by (compute);
}

/// `CLZ` counts the zeros above a doubleword's highest set bit.
proof fn test_clz_64_dp_1src(state: Machine, rn: Bits<5>, rd: Bits<5>)
    requires
        state.wf(),
        rn.uint() < 31,
        rd.uint() < 31,
{
    lemma2_to64();
    assert(CLZ_64_dp_1src(
        state.set_x(rn.uint(), Bits::<64>::new(0x0000_0400_0000_0001)),
        rn,
        rd,
    ).state.x::<64>(rd.uint()) == Bits::<64>::new(21)) by (compute);
}

/// `CNT` at any element size but a byte is undefined.
proof fn test_cnt_asimdmisc_r_size(
    state: Machine,
    q: Bits<1>,
    size: Bits<2>,
    rn: Bits<5>,
    rd: Bits<5>,
)
    requires
        size != Bits::<2>::new(0),
{
    assert(CNT_asimdmisc_R(state, q, size, rn, rd) == Execution {
        state,
        outcome: Outcome::Undefined,
    });
}

/// `UMOV` with `imm5 = '00011'` moves byte 1 of `Rn` to a `W` register and
/// zeroes the rest of the register.
proof fn test_umov_asimdins_w_w(state: Machine, rn: Bits<5>, rd: Bits<5>)
    requires
        state.wf(),
        rn.wf(),
        rd.uint() < 31,
{
    lemma2_to64();
    assert(UMOV_asimdins_W_w(
        state.set_v(rn.uint(), Bits::<64>::new(0x0123_4567_89ab_cdef)),
        Bits::<5>::new(0b00011),
        rn,
        rd,
    ).state.x::<64>(rd.uint()) == Bits::<64>::new(0xcd)) by (compute);
}

/// `UMOV` to an `X` register reads the high doubleword at `imm5<4> = '1'`.
proof fn test_umov_asimdins_x_x(state: Machine, rn: Bits<5>, rd: Bits<5>)
    requires
        state.wf(),
        rn.wf(),
        rd.uint() < 31,
{
    lemma2_to64();
    assert(UMOV_asimdins_X_x(
        state.set_v(rn.uint(), Bits::<128>::new(0x0011_2233_4455_6677_8899_aabb_ccdd_eeff)),
        Bits::<1>::new(1),
        rn,
        rd,
    ).state.x::<64>(rd.uint()) == Bits::<64>::new(0x0011_2233_4455_6677)) by (compute);
}

/// `FMOV` copies a general-purpose register's low word to a SIMD&FP register
/// and zeroes the rest.
proof fn test_fmov_s32_float2int(state: Machine, rn: Bits<5>, rd: Bits<5>)
    requires
        state.wf(),
        rn.uint() < 31,
        rd.wf(),
{
    lemma2_to64();
    assert(FMOV_S32_float2int(
        state.set_x(rn.uint(), Bits::<64>::new(0xdead_beef_0123_4567)),
        rn,
        rd,
    ).state.v::<128>(rd.uint()) == Bits::<128>::new(0x0123_4567)) by (compute);
}

/// Register 31 is the zero register as the source and `v31` as the destination.
proof fn test_fmov_s32_float2int_at_31(state: Machine)
    requires
        state.wf(),
{
    assert(FMOV_S32_float2int(state, Bits::<5>::new(31), Bits::<5>::new(31)).state.v::<128>(31)
        == Bits::<128>::new(0)) by (compute);
}

/// A pair store at `D` writes `Rt` as the low half and `Rt2` as the high half.
proof fn test_stp_d_ldstpair_pre(state: Machine, imm7: Bits<7>, rt2: Bits<5>, rt: Bits<5>) {
    let offset = Bits::<64>::concat::<61, 3>(
        imm7.sign_extend::<64>().slice::<0, 61>(),
        Bits::<3>::new(0),
    );
    let address = state.sp::<64>().add(offset);
    let data = Bits::<128>::concat::<64, 64>(state.v::<64>(rt2.uint()), state.v::<64>(rt.uint()));
    assert(STP_D_ldstpair_pre(state, imm7, rt2, Bits::<5>::new(31), rt) == Execution::retired(
        state.set_mem::<128>(address, AccessDescriptor, data).set_sp::<64>(address),
    ));
}

/// A pair load at `D` puts the low half of its read in `Rt` and the high half
/// in `Rt2`.
proof fn test_ldp_d_ldstpair_post(state: Machine, imm7: Bits<7>, rt2: Bits<5>, rt: Bits<5>)
    requires
        rt != rt2,
{
    let offset = Bits::<64>::concat::<61, 3>(
        imm7.sign_extend::<64>().slice::<0, 61>(),
        Bits::<3>::new(0),
    );
    let address = state.sp::<64>();
    let data = state.mem::<128>(address, AccessDescriptor);
    let loaded = state.set_v::<64>(rt.uint(), data.slice::<0, 64>()).set_v::<64>(
        rt2.uint(),
        data.slice::<64, 64>(),
    );
    assert(LDP_D_ldstpair_post(state, imm7, rt2, Bits::<5>::new(31), rt) == Execution::retired(
        loaded.set_sp::<64>(address.add(offset)),
    ));
}

/// A pair load into one register twice is undefined.
proof fn test_ldp_d_ldstpair_post_overlap(state: Machine, imm7: Bits<7>, rn: Bits<5>, rt: Bits<5>) {
    assert(LDP_D_ldstpair_post(state, imm7, rt, rn, rt) == Execution {
        state,
        outcome: Outcome::Undefined,
    });
}

/// A pair load retires when `Rn` is the same as `Rt`.
proof fn test_ldp_d_ldstpair_post_base(state: Machine, imm7: Bits<7>, rt2: Bits<5>, rt: Bits<5>)
    requires
        rt != rt2,
{
    assert(LDP_D_ldstpair_post(state, imm7, rt2, rt, rt).outcome == Outcome::Retired);
}

} // verus!
