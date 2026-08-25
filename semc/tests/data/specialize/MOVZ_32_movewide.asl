// MOVZ_32_movewide from instr_movz
func MOVZ_32_movewide(hw_0: bits(1), imm16: bits(16), Rd: bits(5))
begin
    let d : integer{0..31} = UInt{5}(Rd);
    let pos : integer{0, 16, 32, 48} = (UInt{2}(('0' :: hw_0)) << 4);
    X{32}(d) = LSL{32}(('0000000000000000' :: imm16), pos);
end;
