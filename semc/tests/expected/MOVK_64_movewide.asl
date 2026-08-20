// MOVK_64_movewide from instr_movk
func MOVK_64_movewide(hw: bits(2), imm16: bits(16), Rd: bits(5))
begin
    let d : integer{0..31} = UInt{5}(Rd);
    let pos : integer{0, 16, 32, 48} = (UInt{2}(hw) << 4);
    let result : bits(64) = X{64}(d);
    X{64}(d) = ((result AND NOT LSL{64}('0000000000000000000000000000000000000000000000001111111111111111', pos)) OR LSL{64}(('000000000000000000000000000000000000000000000000' :: imm16), pos));
end;
