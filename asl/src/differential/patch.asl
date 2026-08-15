// Replace subprograms that would stop the interpreter with stubs that throw
// exceptions the harness can catch.
//
// The target profile is the slice of the architecture we support. These
// subprograms enter subsystems the profile excludes, or that we have not
// modelled yet.
//
// The exception a stub throws decides the termination recorded: a path we
// do not support is its own outcome, and anything else is an exception the
// pseudocode reached.
//
// Applied with `--patch`, since each replaces a declaration the ASL
// architecture bundle already has.

noreturn func AArch64_Undefined()
begin
    throw UndefinedException{-};
end;

func AArch64_TranslateAddress(va : bits(64), accdesc : AccessDescriptor,
                              aligned : boolean, size : integer) => AddressDescriptor
begin
    throw UnsupportedException{-};
end;

func AArch64_InterruptPending() => boolean
begin
    throw UnsupportedException{-};
end;
