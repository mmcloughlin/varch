// REV16_32_dp_1src from instr_rev16_int
func REV16_32_dp_1src(Rn: bits(5), Rd: bits(5))
begin
    let d : integer{0..31} = UInt{5}(Rd);
    let n : integer{0..31} = UInt{5}(Rn);
    let operand : bits(32) = X{32}(n);
    let container : bits(16) = operand[0 +: 16];
    let container_1 : bits(16) = operand[16 +: 16];
    X{32}(d) = (container_1[0 +: 8] :: container_1[8 +: 8] :: container[0 +: 8] :: container[8 +: 8]);
end;
