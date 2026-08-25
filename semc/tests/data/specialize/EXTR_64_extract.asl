// EXTR_64_extract from instr_extr
func EXTR_64_extract(Rm: bits(5), imms: bits(6), Rn: bits(5), Rd: bits(5))
begin
    let d : integer{0..31} = UInt{5}(Rd);
    let n : integer{0..31} = UInt{5}(Rn);
    let m : integer{0..31} = UInt{5}(Rm);
    let lsb : integer{0..63} = UInt{6}(imms);
    let operand1 : bits(64) = X{64}(n);
    let operand2 : bits(64) = X{64}(m);
    let concat : bits(128) = (operand1 :: operand2);
    let result : bits(64) = LSR{128}(concat, lsb)[0 +: 64];
    X{64}(d) = result;
end;
