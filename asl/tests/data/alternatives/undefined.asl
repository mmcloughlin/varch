// A patch making an undefined path throw an exception the check can catch.

noreturn func AArch64_Undefined()
begin
    throw UndefinedException{-};
end;
