// UMOV_asimdins_X_x from instr_umov_advsimd
func UMOV_asimdins_X_x(imm5_4: bits(1), Rn: bits(5), Rd: bits(5))
begin
    if ((imm5_4 :: '1000') == '01000') then
        let d : integer{0..31} = UInt{5}(Rd);
        let n : integer{0..31} = UInt{5}(Rn);
        let operand : bits(64) = V{64}(n);
        X{64}(d) = operand;
    else
        let d_1 : integer{0..31} = UInt{5}(Rd);
        let n_1 : integer{0..31} = UInt{5}(Rn);
        let operand_1 : bits(128) = V{128}(n_1);
        X{64}(d_1) = operand_1[64 +: 64];
    end;
end;
