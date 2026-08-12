// ANDS_64_log_shift from instr_ands_log_shift
func ANDS_64_log_shift(shift: bits(2), Rm: bits(5), imm6: bits(6), Rn: bits(5), Rd: bits(5))
begin
    let d : integer{0..31} = UInt{5}(Rd);
    let n : integer{0..31} = UInt{5}(Rn);
    let m : integer{0..31} = UInt{5}(Rm);
    let shift_type : ShiftType = DecodeShift(shift);
    let shift_amount : integer{0..63} = UInt{6}(imm6);
    let operand1 : bits(64) = X{64}(n);
    let operand2 : bits(64) = ShiftReg{64}(m, shift_type, shift_amount);
    let result : bits(64) = (operand1 AND operand2);
    X{64}(d) = result;
    PSTATE.[N, Z, C, V] = (result[63 +: 1] :: IsZeroBit{64}(result) :: '00');
end;
