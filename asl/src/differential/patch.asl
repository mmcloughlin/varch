// Reports error conditions from ASL to the harness, as exceptions it can
// catch.
//
// Applied with --patch, since each replaces a declaration the bundle
// already has.

// Undefined: the profile cannot take the exception the bundle's own version
// raises, so it fails an assertion instead.
noreturn func AArch64_Undefined()
begin
    throw UndefinedException{-};
end;

// Unsupported: translating an address reads configuration the profile
// leaves unset.
func AArch64_TranslateAddress(va : bits(64), accdesc : AccessDescriptor,
                              aligned : boolean, size : integer) => AddressDescriptor
begin
    throw UnsupportedException{-};
end;

// Unsupported: asking whether an interrupt is pending routes over exception
// levels the profile does not have.
func AArch64_InterruptPending() => boolean
begin
    throw UnsupportedException{-};
end;
