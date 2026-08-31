// The state the target machine executes in.
//
// Specializing instruction pseudocode into semantics assumes this state. The
// differential test harness runs this function before every comparison.
func EnterTargetState()
begin
    // Execution state: 0=AArch64
    PSTATE.nRW = '0';
    // Exception level: 0 (Application)
    PSTATE.EL = EL0;
    // Stack pointer select: 0=SP0
    PSTATE.SP = '0';

    // Without FEAT_BTI every instruction fetch is treated as coming from an
    // unguarded page.
    InGuardedPage = FALSE;

    // The top byte of an address is used for address match rather than ignored
    // and used as a tag, so `AArch64_BranchAddr` returns the address computed.
    TCR_EL1().TBI0 = '0';
    TCR_EL1().TBI1 = '0';
end;

// Reporting the branch type taken is implementation defined. Our target machine
// reports nothing.
implementation func Hint_Branch(hint : BranchType)
begin
    return;
end;
