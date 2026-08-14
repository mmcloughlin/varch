// Reports error conditions from ASL to the harness, as exceptions it can
// catch.
//
// Applied with `--patch`, since each replaces a declaration the bundle
// already has.

// The bundle's own version raises an exception the profile cannot take, and
// fails an assertion instead.
noreturn func AArch64_Undefined()
begin
    throw UndefinedException{-};
end;

// Translating an address reads configuration the profile leaves unset.
func AArch64_TranslateAddress(va : bits(64), accdesc : AccessDescriptor,
                              aligned : boolean, size : integer) => AddressDescriptor
begin
    throw UnsupportedException{-};
end;

// Asking whether an interrupt is pending routes over exception levels the
// profile does not have.
func AArch64_InterruptPending() => boolean
begin
    throw UnsupportedException{-};
end;
