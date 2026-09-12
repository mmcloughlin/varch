func instr_abs_advsimd_iclass_vector(Q : bits(1), U : bits(1), size : bits(2), opcode : bits(5), Rn : bits(5), Rd : bits(5))
begin
    // beginning of decode section
    if !IsFeatureImplemented(FEAT_AdvSIMD) then EndOfDecode(Decode_UNDEF); end;
    if size::Q == '110' then EndOfDecode(Decode_UNDEF); end;
    let d : integer{} = UInt(Rd);
    let n : integer{} = UInt(Rn);

    let esize : integer{} = 8 << UInt(size);
    let datasize : integer{} = 64 << UInt(Q);
    let elements : integer = datasize DIV esize;
    // end of decode section

    // beginning of execute section
    AArch64_CheckFPAdvSIMDEnabled();
    let operand : bits(datasize) = V{}(n);
    var result : bits(datasize);
    var element : integer;

    for e = 0 to elements-1 do
        element = SInt(operand[e*:esize]);
        element = Abs(element);
        result[e*:esize] = element[esize-1:0];
    end;

    V{datasize}(d) = result;
    // end of execute section
end;
