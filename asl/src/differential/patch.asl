// Replace subprograms that would stop the interpreter with stubs that throw
// exceptions the test harness can catch.
//
// The target profile is the slice of the architecture we support. These
// subprograms enter subsystems the profile excludes, or that we have not
// modelled yet.
//
// The exception a stub throws categorizes the result: a path the
// architecture leaves undefined, or a path we do not support. The test
// records the category as the side's termination.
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
