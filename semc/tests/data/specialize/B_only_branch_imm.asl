// B_only_branch_imm from instr_b_uncond
func B_only_branch_imm(imm26: bits(26))
begin
    let offset : bits(64) = SignExtend{64, 28}((imm26 :: '00'));
    BranchTaken = TRUE;
    let target_vaddress : bits(64) = (_PC + offset);
    _PC = target_vaddress;
end;
