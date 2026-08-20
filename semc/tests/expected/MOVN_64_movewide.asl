// MOVN_64_movewide from instr_movn
func MOVN_64_movewide(hw: bits(2), imm16: bits(16), Rd: bits(5))
begin
    let d : integer{0..31} = UInt{5}(Rd);
    let pos : integer{0, 16, 32, 48} = (UInt{2}(hw) << 4);
    X{64}(d) = NOT LSL{64}(('000000000000000000000000000000000000000000000000' :: imm16), pos);
end;
