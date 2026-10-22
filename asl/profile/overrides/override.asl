// Arm pseudocode overrides.
//
// Patched over the ASL bundle after `processor.asl` in the export the
// specializer reads. Most specialize a definition to the target profile, and
// others substitute an alternative friendlier to specialization. Each must
// leave every instruction that calls it behaving as Arm's original definition
// does under the machine profile. These overrides are not included in the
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

// Decode a bitmask immediate with its alternative.
func DecodeBitMasks{M}(immN : bit, imms : bits(6), immr : bits(6),
                       immediate : boolean) => (bits(M), bits(M))
begin
    return DecodeBitMasksBySize{M}(immN, imms, immr, immediate);
end;
