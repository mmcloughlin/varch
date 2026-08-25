// RBIT_64_dp_1src from instr_rbit_int
func RBIT_64_dp_1src(Rn: bits(5), Rd: bits(5))
begin
    let d : integer{0..31} = UInt{5}(Rd);
    let n : integer{0..31} = UInt{5}(Rn);
    let operand : bits(64) = X{64}(n);
    X{64}(d) = (operand[0 +: 1] :: operand[1 +: 1] :: operand[2 +: 1] :: operand[3 +: 1] :: operand[4 +: 1] :: operand[5 +: 1] :: operand[6 +: 1] :: operand[7 +: 1] :: operand[8 +: 1] :: operand[9 +: 1] :: operand[10 +: 1] :: operand[11 +: 1] :: operand[12 +: 1] :: operand[13 +: 1] :: operand[14 +: 1] :: operand[15 +: 1] :: operand[16 +: 1] :: operand[17 +: 1] :: operand[18 +: 1] :: operand[19 +: 1] :: operand[20 +: 1] :: operand[21 +: 1] :: operand[22 +: 1] :: operand[23 +: 1] :: operand[24 +: 1] :: operand[25 +: 1] :: operand[26 +: 1] :: operand[27 +: 1] :: operand[28 +: 1] :: operand[29 +: 1] :: operand[30 +: 1] :: operand[31 +: 1] :: operand[32 +: 1] :: operand[33 +: 1] :: operand[34 +: 1] :: operand[35 +: 1] :: operand[36 +: 1] :: operand[37 +: 1] :: operand[38 +: 1] :: operand[39 +: 1] :: operand[40 +: 1] :: operand[41 +: 1] :: operand[42 +: 1] :: operand[43 +: 1] :: operand[44 +: 1] :: operand[45 +: 1] :: operand[46 +: 1] :: operand[47 +: 1] :: operand[48 +: 1] :: operand[49 +: 1] :: operand[50 +: 1] :: operand[51 +: 1] :: operand[52 +: 1] :: operand[53 +: 1] :: operand[54 +: 1] :: operand[55 +: 1] :: operand[56 +: 1] :: operand[57 +: 1] :: operand[58 +: 1] :: operand[59 +: 1] :: operand[60 +: 1] :: operand[61 +: 1] :: operand[62 +: 1] :: operand[63 +: 1]);
end;
