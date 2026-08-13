// ADRP_only_pcreladdr from instr_adrp
func ADRP_only_pcreladdr(immlo: bits(2), immhi: bits(19), Rd: bits(5))
begin
    let d : integer{0..31} = UInt{5}(Rd);
    let imm : bits(64) = SignExtend{64, 33}((immhi :: immlo :: '000000000000'));
    let base : bits(64) = (PC64()[12 +: 52] :: '000000000000');
    X{64}(d) = (base + imm);
end;
