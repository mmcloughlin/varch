// EOR_asimdsame_only from instr_eor_advsimd
func EOR_asimdsame_only(Q: bits(1), Rm: bits(5), Rn: bits(5), Rd: bits(5))
begin
    if (Q == '0') then
        let d : integer{0..31} = UInt{5}(Rd);
        let n : integer{0..31} = UInt{5}(Rn);
        let m : integer{0..31} = UInt{5}(Rm);
        let operand1 : bits(64) = V{64}(m);
        let operand4 : bits(64) = V{64}(n);
        V{64}(d) = (operand1 XOR operand4);
    else
        let d_1 : integer{0..31} = UInt{5}(Rd);
        let n_1 : integer{0..31} = UInt{5}(Rn);
        let m_1 : integer{0..31} = UInt{5}(Rm);
        let operand1_1 : bits(128) = V{128}(m_1);
        let operand4_1 : bits(128) = V{128}(n_1);
        V{128}(d_1) = (operand1_1 XOR operand4_1);
    end;
end;
