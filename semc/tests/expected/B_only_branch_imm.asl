// B_only_branch_imm from instr_b_uncond
func B_only_branch_imm(imm26: bits(26))
begin
    let offset : bits(64) = SignExtend{64, 28}((imm26 :: '00'));
    Branchtypetaken = BranchType_DIR;
    let aarch32 : boolean = (PSTATE.[nRW] == '1');
    assert !aarch32;
    assert !aarch32;
    let target_vaddress : bits(64) = AArch64_BranchAddr((PC64() + offset), PSTATE.[EL]);
    _PC = target_vaddress;
end;
