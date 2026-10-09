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
