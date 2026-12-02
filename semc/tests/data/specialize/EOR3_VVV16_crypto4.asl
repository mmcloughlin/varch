// EOR3_VVV16_crypto4 from instr_eor3_advsimd
func EOR3_VVV16_crypto4(Rm: bits(5), Ra: bits(5), Rn: bits(5), Rd: bits(5))
begin
    let d : integer{0..31} = UInt{5}(Rd);
    let n : integer{0..31} = UInt{5}(Rn);
    let m : integer{0..31} = UInt{5}(Rm);
    let a : integer{0..31} = UInt{5}(Ra);
    let operand1 : bits(128) = V{128}(m);
    let operand2 : bits(128) = V{128}(n);
    let operand3 : bits(128) = V{128}(a);
    V{128}(d) = ((operand2 XOR operand1) XOR operand3);
end;
