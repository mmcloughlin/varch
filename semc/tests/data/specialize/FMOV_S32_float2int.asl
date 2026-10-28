// FMOV_S32_float2int from instr_fmov_float_gen
func FMOV_S32_float2int(Rn: bits(5), Rd: bits(5))
begin
    let d : integer{0..31} = UInt{5}(Rd);
    let n : integer{0..31} = UInt{5}(Rn);
    let intval : bits(32) = X{32}(n);
    Vpart{32}(d, 0) = intval;
end;
