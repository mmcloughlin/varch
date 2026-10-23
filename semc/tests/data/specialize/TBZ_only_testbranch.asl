// TBZ_only_testbranch from instr_tbz
func TBZ_only_testbranch(b5: bits(1), b40: bits(5), imm14: bits(14), Rt: bits(5))
begin
    if (b5 == '0') then
        let t : integer{0..31} = UInt{5}(Rt);
        let bit_pos : integer{0..63} = UInt{6}(('0' :: b40));
        let offset : bits(64) = SignExtend{64, 16}((imm14 :: '00'));
        let operand : bits(32) = X{32}(t);
        if (operand[bit_pos] == '0') then
            BranchTaken = TRUE;
            let target_vaddress : bits(64) = (_PC + offset);
            _PC = target_vaddress;
        end;
    else
        let t_1 : integer{0..31} = UInt{5}(Rt);
        let bit_pos_1 : integer{0..63} = UInt{6}(('1' :: b40));
        let offset_1 : bits(64) = SignExtend{64, 16}((imm14 :: '00'));
        let operand_1 : bits(64) = X{64}(t_1);
        if (operand_1[bit_pos_1] == '0') then
            BranchTaken = TRUE;
            let target_vaddress_1 : bits(64) = (_PC + offset_1);
            _PC = target_vaddress_1;
        end;
    end;
end;
