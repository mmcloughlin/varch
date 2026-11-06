// CNT_asimdmisc_R from instr_cnt_advsimd
func CNT_asimdmisc_R(Q: bits(1), size: bits(2), Rn: bits(5), Rd: bits(5))
begin
    if (Q == '0') then
        if (size != '00') then
            Undefined();
        end;
        let d : integer{0..31} = UInt{5}(Rd);
        let n : integer{0..31} = UInt{5}(Rn);
        let operand : bits(64) = V{64}(n);
        let count : integer{0..8} = BitCount{8}(operand[0 +: 8]);
        let count_1 : integer{0..8} = BitCount{8}(operand[8 +: 8]);
        let count_2 : integer{0..8} = BitCount{8}(operand[16 +: 8]);
        let count_3 : integer{0..8} = BitCount{8}(operand[24 +: 8]);
        let count_4 : integer{0..8} = BitCount{8}(operand[32 +: 8]);
        let count_5 : integer{0..8} = BitCount{8}(operand[40 +: 8]);
        let count_6 : integer{0..8} = BitCount{8}(operand[48 +: 8]);
        let count_7 : integer{0..8} = BitCount{8}(operand[56 +: 8]);
        V{64}(d) = (count_7[0 +: 8] :: count_6[0 +: 8] :: count_5[0 +: 8] :: count_4[0 +: 8] :: count_3[0 +: 8] :: count_2[0 +: 8] :: count_1[0 +: 8] :: count[0 +: 8]);
    else
        if (size != '00') then
            Undefined();
        end;
        let d_1 : integer{0..31} = UInt{5}(Rd);
        let n_1 : integer{0..31} = UInt{5}(Rn);
        let operand_1 : bits(128) = V{128}(n_1);
        let count_8 : integer{0..8} = BitCount{8}(operand_1[0 +: 8]);
        let count_9 : integer{0..8} = BitCount{8}(operand_1[8 +: 8]);
        let count_10 : integer{0..8} = BitCount{8}(operand_1[16 +: 8]);
        let count_11 : integer{0..8} = BitCount{8}(operand_1[24 +: 8]);
        let count_12 : integer{0..8} = BitCount{8}(operand_1[32 +: 8]);
        let count_13 : integer{0..8} = BitCount{8}(operand_1[40 +: 8]);
        let count_14 : integer{0..8} = BitCount{8}(operand_1[48 +: 8]);
        let count_15 : integer{0..8} = BitCount{8}(operand_1[56 +: 8]);
        let count_16 : integer{0..8} = BitCount{8}(operand_1[64 +: 8]);
        let count_17 : integer{0..8} = BitCount{8}(operand_1[72 +: 8]);
        let count_18 : integer{0..8} = BitCount{8}(operand_1[80 +: 8]);
        let count_19 : integer{0..8} = BitCount{8}(operand_1[88 +: 8]);
        let count_20 : integer{0..8} = BitCount{8}(operand_1[96 +: 8]);
        let count_21 : integer{0..8} = BitCount{8}(operand_1[104 +: 8]);
        let count_22 : integer{0..8} = BitCount{8}(operand_1[112 +: 8]);
        let count_23 : integer{0..8} = BitCount{8}(operand_1[120 +: 8]);
        V{128}(d_1) = (count_23[0 +: 8] :: count_22[0 +: 8] :: count_21[0 +: 8] :: count_20[0 +: 8] :: count_19[0 +: 8] :: count_18[0 +: 8] :: count_17[0 +: 8] :: count_16[0 +: 8] :: count_15[0 +: 8] :: count_14[0 +: 8] :: count_13[0 +: 8] :: count_12[0 +: 8] :: count_11[0 +: 8] :: count_10[0 +: 8] :: count_9[0 +: 8] :: count_8[0 +: 8]);
    end;
end;
