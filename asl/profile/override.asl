// Arm pseudocode overrides specialized to the target profile.
//
// Patched over the ASL bundle after `processor.asl` in the export the
// specializer reads. Each function must behave the same as Arm's original
// definition under the machine profile. These overrides are not included in
// the reference ASL that semantics are tested against, so that agreement with
// the original ASL is checked.

// Stub out the stack pointer alignment check.
//
// The target machine state pins `SCTLR_EL1.SA0` to 0, so execution in `EL0`
// does not check stack pointer alignment.
func CheckSPAlignment()
begin
    return;
end;
