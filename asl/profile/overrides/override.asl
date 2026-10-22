// Arm pseudocode overrides.
//
// Patched over the ASL bundle after `processor.asl` in the export the
// specializer reads. Most specialize a definition to the target profile, and
// others restate one in a form friendlier to specialization. Each must leave
// every instruction that calls it behaving as Arm's original definition does
// under the machine profile. These overrides are not included in the
// reference ASL that semantics are tested against, so each is checked against
// the definition it replaces.

// Stub out the stack pointer alignment check.
//
// The target machine state pins `SCTLR_EL1.SA0` to 0, so execution in `EL0`
// does not check stack pointer alignment.
func CheckSPAlignment()
begin
    return;
end;

// Report every data access as little-endian.
//
// The target machine state pins `SCTLR_EL1.E0E` to 0, so data accesses in
// `EL0` are little-endian.
func BigEndian(acctype : AccessType) => boolean
begin
    // Without FEAT_MixedEndEL0 or FEAT_BigEndEL0, `SCTLR_EL1.E0E` is RES0. If
    // the feature set changes, these assertions will prompt a decision.
    assert !IsFeatureImplemented(FEAT_MixedEndEL0);
    assert !IsFeatureImplemented(FEAT_BigEndEL0);
    return FALSE;
end;

// Stub out the prefetch hint.
//
// Arm's `Hint_Prefetch` says "any or all prefetch hints may be treated as a
// NOP", and that a hint's "only effect on software-visible state should be on
// caches and TLBs". The architecture pseudocode does not define cache or TLB
// state, and `Hint_Prefetch` is implementation-defined with a fallback
// definition that does nothing.
func Prefetch(address : bits(64), prfop : bits(5), supports_ir : boolean)
begin
    return;
end;

// Stub out setting the exclusive monitors.
//
// The profile does not model the exclusive monitor. The architecture
// pseudocode does an alignment check, but every call is followed by a `Mem`
// access that repeats the check.
func AArch64_SetExclusiveMonitors(address : bits(64), size : integer{1, 2, 4, 8, 16, 32},
                                  accdesc : AccessDescriptor)
begin
    return;
end;

// Pass every exclusive monitor check.
//
// The profile does not model the exclusive monitor. The architecture
// pseudocode does an alignment check, but every call is followed by a `Mem`
// access that repeats the check.
func AArch64_ExclusiveMonitorsPass(address : bits(64), size : integer{1, 2, 4, 8, 16, 32},
                                   accdesc : AccessDescriptor) => boolean
begin
    return TRUE;
end;

// Decode a bitmask immediate in a form friendlier to specialization.
//
// This definition splits by element size, and within each case all bit widths
// are concrete.
func DecodeBitMasks{M}(immN : bit, imms : bits(6), immr : bits(6),
                       immediate : boolean) => (bits(M), bits(M))
begin
    // An element narrower than two bits is undefined.
    if immN::NOT(imms) == '000000x' then Undefined(); end;

    // levels = ZeroExtend{6}(Ones{len}), for len = HighestSetBitNZ(immN::NOT(imms))
    var levels : bits(6);
    if immN == '1' then levels = '111111';
    elsif imms[5] == '0' then levels = '011111';
    elsif imms[4] == '0' then levels = '001111';
    elsif imms[3] == '0' then levels = '000111';
    elsif imms[2] == '0' then levels = '000011';
    else levels = '000001'; end;

    // For logical immediates an all-ones value of s is reserved
    // since it would generate a useless all-ones result (many times)
    if immediate && (imms AND levels) == levels then Undefined(); end;

    let s : integer{} = UInt(imms AND levels);
    let r : integer{} = UInt(immr AND levels);
    let diff : integer{} = s - r;    // 6-bit subtract with borrow
    let d : bits(6) = diff[5:0] AND levels;

    // One arm per element size, writing `Ones{s + 1}` as a shift of all ones.
    var wmask : bits(M);
    var tmask : bits(M);
    if immN == '1' then
        assert M >= 64;
        let welem : bits(64) = LSR(Ones{64}, UInt(NOT(imms) AND levels));
        let telem : bits(64) = LSR(Ones{64}, UInt(NOT(d) AND levels));
        wmask = Replicate{M}(ROR(welem, r));
        tmask = Replicate{M}(telem);
    elsif imms[5] == '0' then
        assert M >= 32;
        let welem : bits(32) = LSR(Ones{32}, UInt(NOT(imms) AND levels));
        let telem : bits(32) = LSR(Ones{32}, UInt(NOT(d) AND levels));
        wmask = Replicate{M}(ROR(welem, r));
        tmask = Replicate{M}(telem);
    elsif imms[4] == '0' then
        assert M >= 16;
        let welem : bits(16) = LSR(Ones{16}, UInt(NOT(imms) AND levels));
        let telem : bits(16) = LSR(Ones{16}, UInt(NOT(d) AND levels));
        wmask = Replicate{M}(ROR(welem, r));
        tmask = Replicate{M}(telem);
    elsif imms[3] == '0' then
        assert M >= 8;
        let welem : bits(8) = LSR(Ones{8}, UInt(NOT(imms) AND levels));
        let telem : bits(8) = LSR(Ones{8}, UInt(NOT(d) AND levels));
        wmask = Replicate{M}(ROR(welem, r));
        tmask = Replicate{M}(telem);
    elsif imms[2] == '0' then
        assert M >= 4;
        let welem : bits(4) = LSR(Ones{4}, UInt(NOT(imms) AND levels));
        let telem : bits(4) = LSR(Ones{4}, UInt(NOT(d) AND levels));
        wmask = Replicate{M}(ROR(welem, r));
        tmask = Replicate{M}(telem);
    else
        assert M >= 2;
        let welem : bits(2) = LSR(Ones{2}, UInt(NOT(imms) AND levels));
        let telem : bits(2) = LSR(Ones{2}, UInt(NOT(d) AND levels));
        wmask = Replicate{M}(ROR(welem, r));
        tmask = Replicate{M}(telem);
    end;
    return (wmask, tmask);
end;
