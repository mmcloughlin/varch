// Implementation-defined behavior and the state of the instruction step.
//
// Arm marks each of these `impdef`, and an `implementation` function overrides
// it. The type checker confirms the override, so both declarations must be
// present, and patching is not an option as it is for `processor.asl`.
//
// The architecture pseudocode only defines per-instruction behavior. It does
// not define the full instruction cycle logic. Therefore we provide additional
// state to model the instruction step, and implementations updating it.

// Set when the current instruction branches.
//
// To advance the program counter, the instruction step needs to know whether
// the executed instruction branched. When `BranchTaken` is set, the program
// counter is left alone, since the branching instruction updated it. When
// clear, the step advances the program counter to the next instruction. The
// step clears it before and after each instruction.
var BranchTaken : boolean;

// Reporting the branch type taken is implementation defined. Our target
// machine sets `BranchTaken` and ignores the type.
//
// `BranchTo` and `BranchToAddr` are the only writers of the program counter,
// and both call this before writing it.
implementation func Hint_Branch(hint : BranchType)
begin
    BranchTaken = TRUE;
    return;
end;

// The outcomes of CONSTRAINED UNPREDICTABLE behaviors are left implementation
// defined by the architecture. This function determines which permitted
// outcome the implementation adopts.
//
// The target profile provides a choice for the behaviors its instructions
// reach. Any other instance encountered causes an assertion failure.
readonly implementation func ConstrainUnpredictable(which : Unpredictable) => Constraint
begin
    case which of
        // Behavior when two register operands overlap.
        when Unpredictable_LDPOVERLAP, Unpredictable_DATAOVERLAP,
             Unpredictable_BASEOVERLAP, Unpredictable_WBOVERLAPLD,
             Unpredictable_WBOVERLAPST =>
            // Every overlap permits UNDEFINED. Of the permitted outcomes, it is
            // the only one that does not retire.
            return Constraint_UNDEF;

        // Whether Checked Pointer Arithmetic (CPA) applies to an address
        // increment.
        when Unpredictable_CPACHECK =>
            // The target profile does not implement FEAT_CPA2. Therefore this
            // choice does not make any difference. If the feature set changes,
            // this assertion will prompt a decision.
            assert !IsFeatureImplemented(FEAT_CPA2);
            return Constraint_FALSE;

        // Whether a write to a SIMD&FP register zeroes the bits of the Z
        // register above it.
        when Unpredictable_SVEZEROUPPER =>
            // The target profile implements neither SVE nor SME, so nothing
            // reads those bits. If the feature set changes, these assertions
            // will prompt a decision.
            assert !IsFeatureImplemented(FEAT_SVE);
            assert !IsFeatureImplemented(FEAT_SME);
            return Constraint_TRUE;

        // Any other case fails loudly. Each new instance of CONSTRAINED
        // UNPREDICTABLE behavior then needs a deliberate choice.
        otherwise =>
            assert FALSE;
            unreachable;
    end;
end;

// Whether the local exclusive monitor covers an address region is
// implementation defined.
//
// The profile does not model the exclusive monitor, and makes a simplifying
// assumption that every store-exclusive succeeds.
implementation func IsExclusiveLocal(paddress : FullAddress, processorid : integer,
                                     size : integer) => boolean
begin
    return TRUE;
end;
