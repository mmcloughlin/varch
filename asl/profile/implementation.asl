// Implementation-defined behavior.
//
// Arm marks each of these `impdef`, and an `implementation` function overrides
// it. The type checker confirms the override, so both declarations must be
// present, and patching is not an option as it is for `processor.asl`.

// Reporting the branch type taken is implementation defined. Our target machine
// reports nothing.
implementation func Hint_Branch(hint : BranchType)
begin
    return;
end;
