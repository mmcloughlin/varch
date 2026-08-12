// ADCS_64_addsub_carry from instr_adcs
func ADCS_64_addsub_carry(Rm: bits(5), Rn: bits(5), Rd: bits(5))
begin
    let d : integer{0..31} = UInt{5}(Rd);
    let n : integer{0..31} = UInt{5}(Rn);
    let m : integer{0..31} = UInt{5}(Rm);
    let operand1 : bits(64) = X{64}(n);
    let operand2 : bits(64) = X{64}(m);
    let (result, nzcv) = AddWithCarry{64}(operand1, operand2, PSTATE.[C]);
    X{64}(d) = result;
    PSTATE.[N, Z, C, V] = nzcv;
end;
