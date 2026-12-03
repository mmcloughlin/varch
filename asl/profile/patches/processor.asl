// The target processor profile.
//
// These ASL functions are patched over the ASL pseudocode bundle from the MRA,
// expressing the machine's feature set and configuration. While this fixes
// static configuration of the machine, `EnterTargetState` in `state.asl` sets
// the runtime machine state, and `implementation.asl` determines
// implementation-defined behaviors.
//
// Our target is Armv8.1-A implementing AArch64 at EL0 and EL1, with floating
// point, Advanced SIMD and the SHA-1, SHA-256 and SHA-3 instructions.

// Which architectural features the target implements.
//
// Overrides the ASL bundle's stub, which returns FALSE for everything.
//
// The set is closed under Arm's own feature constraints, which is why it
// includes more than the target line above.
readonly func IsFeatureImplemented(f : Feature) => boolean
begin
    return f IN {FEAT_AA64EL0, FEAT_AA64EL1, FEAT_EL0, FEAT_EL1, FEAT_IVIPT,
                 FEAT_FP, FEAT_AdvSIMD, FEAT_CRC32, FEAT_LSE, FEAT_RDM, FEAT_PAN,
                 FEAT_LOR, FEAT_HPDS, FEAT_Crypto, FEAT_SHA1, FEAT_SHA256,
                 FEAT_SHA3};
end;
