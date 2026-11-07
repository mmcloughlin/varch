// ADDV_asimdall_only from instr_addv_advsimd
func ADDV_asimdall_only(Q: bits(1), size: bits(2), Rn: bits(5), Rd: bits(5))
begin
    if (Q == '0') then
        if (size == '00') then
            let d : integer{0..31} = UInt{5}(Rd);
            let n : integer{0..31} = UInt{5}(Rn);
            let operand : bits(64) = V{64}(n);
            let hi : bits(8) = operand[32 +: 32][16 +: 16][8 +: 8];
            let lo : bits(8) = operand[32 +: 32][16 +: 16][0 +: 8];
            let result : bits(8) = (lo + hi);
            let hi_1 : bits(8) = operand[32 +: 32][0 +: 16][8 +: 8];
            let lo_1 : bits(8) = operand[32 +: 32][0 +: 16][0 +: 8];
            let result_1 : bits(8) = (lo_1 + hi_1);
            let result_2 : bits(8) = (result_1 + result);
            let hi_2 : bits(8) = operand[0 +: 32][16 +: 16][8 +: 8];
            let lo_2 : bits(8) = operand[0 +: 32][16 +: 16][0 +: 8];
            let result_3 : bits(8) = (lo_2 + hi_2);
            let hi_3 : bits(8) = operand[0 +: 32][0 +: 16][8 +: 8];
            let lo_3 : bits(8) = operand[0 +: 32][0 +: 16][0 +: 8];
            let result_4 : bits(8) = (lo_3 + hi_3);
            let result_5 : bits(8) = (result_4 + result_3);
            let result_6 : bits(8) = (result_5 + result_2);
            V{8}(d) = result_6;
        else
            if (size == '01') then
                let d_1 : integer{0..31} = UInt{5}(Rd);
                let n_1 : integer{0..31} = UInt{5}(Rn);
                let operand_1 : bits(64) = V{64}(n_1);
                let hi_4 : bits(16) = operand_1[32 +: 32][16 +: 16];
                let lo_4 : bits(16) = operand_1[32 +: 32][0 +: 16];
                let result_7 : bits(16) = (lo_4 + hi_4);
                let hi_5 : bits(16) = operand_1[0 +: 32][16 +: 16];
                let lo_5 : bits(16) = operand_1[0 +: 32][0 +: 16];
                let result_8 : bits(16) = (lo_5 + hi_5);
                let result_9 : bits(16) = (result_8 + result_7);
                V{16}(d_1) = result_9;
            else
                if (size == '10') then
                    Undefined();
                else
                    Undefined();
                end;
            end;
        end;
    else
        if (size == '00') then
            let d_2 : integer{0..31} = UInt{5}(Rd);
            let n_2 : integer{0..31} = UInt{5}(Rn);
            let operand_2 : bits(128) = V{128}(n_2);
            let hi_6 : bits(8) = operand_2[64 +: 64][32 +: 32][16 +: 16][8 +: 8];
            let lo_6 : bits(8) = operand_2[64 +: 64][32 +: 32][16 +: 16][0 +: 8];
            let result_10 : bits(8) = (lo_6 + hi_6);
            let hi_7 : bits(8) = operand_2[64 +: 64][32 +: 32][0 +: 16][8 +: 8];
            let lo_7 : bits(8) = operand_2[64 +: 64][32 +: 32][0 +: 16][0 +: 8];
            let result_11 : bits(8) = (lo_7 + hi_7);
            let result_12 : bits(8) = (result_11 + result_10);
            let hi_8 : bits(8) = operand_2[64 +: 64][0 +: 32][16 +: 16][8 +: 8];
            let lo_8 : bits(8) = operand_2[64 +: 64][0 +: 32][16 +: 16][0 +: 8];
            let result_13 : bits(8) = (lo_8 + hi_8);
            let hi_9 : bits(8) = operand_2[64 +: 64][0 +: 32][0 +: 16][8 +: 8];
            let lo_9 : bits(8) = operand_2[64 +: 64][0 +: 32][0 +: 16][0 +: 8];
            let result_14 : bits(8) = (lo_9 + hi_9);
            let result_15 : bits(8) = (result_14 + result_13);
            let result_16 : bits(8) = (result_15 + result_12);
            let hi_10 : bits(8) = operand_2[0 +: 64][32 +: 32][16 +: 16][8 +: 8];
            let lo_10 : bits(8) = operand_2[0 +: 64][32 +: 32][16 +: 16][0 +: 8];
            let result_17 : bits(8) = (lo_10 + hi_10);
            let hi_11 : bits(8) = operand_2[0 +: 64][32 +: 32][0 +: 16][8 +: 8];
            let lo_11 : bits(8) = operand_2[0 +: 64][32 +: 32][0 +: 16][0 +: 8];
            let result_18 : bits(8) = (lo_11 + hi_11);
            let result_19 : bits(8) = (result_18 + result_17);
            let hi_12 : bits(8) = operand_2[0 +: 64][0 +: 32][16 +: 16][8 +: 8];
            let lo_12 : bits(8) = operand_2[0 +: 64][0 +: 32][16 +: 16][0 +: 8];
            let result_20 : bits(8) = (lo_12 + hi_12);
            let hi_13 : bits(8) = operand_2[0 +: 64][0 +: 32][0 +: 16][8 +: 8];
            let lo_13 : bits(8) = operand_2[0 +: 64][0 +: 32][0 +: 16][0 +: 8];
            let result_21 : bits(8) = (lo_13 + hi_13);
            let result_22 : bits(8) = (result_21 + result_20);
            let result_23 : bits(8) = (result_22 + result_19);
            let result_24 : bits(8) = (result_23 + result_16);
            V{8}(d_2) = result_24;
        else
            if (size == '01') then
                let d_3 : integer{0..31} = UInt{5}(Rd);
                let n_3 : integer{0..31} = UInt{5}(Rn);
                let operand_3 : bits(128) = V{128}(n_3);
                let hi_14 : bits(16) = operand_3[64 +: 64][32 +: 32][16 +: 16];
                let lo_14 : bits(16) = operand_3[64 +: 64][32 +: 32][0 +: 16];
                let result_25 : bits(16) = (lo_14 + hi_14);
                let hi_15 : bits(16) = operand_3[64 +: 64][0 +: 32][16 +: 16];
                let lo_15 : bits(16) = operand_3[64 +: 64][0 +: 32][0 +: 16];
                let result_26 : bits(16) = (lo_15 + hi_15);
                let result_27 : bits(16) = (result_26 + result_25);
                let hi_16 : bits(16) = operand_3[0 +: 64][32 +: 32][16 +: 16];
                let lo_16 : bits(16) = operand_3[0 +: 64][32 +: 32][0 +: 16];
                let result_28 : bits(16) = (lo_16 + hi_16);
                let hi_17 : bits(16) = operand_3[0 +: 64][0 +: 32][16 +: 16];
                let lo_17 : bits(16) = operand_3[0 +: 64][0 +: 32][0 +: 16];
                let result_29 : bits(16) = (lo_17 + hi_17);
                let result_30 : bits(16) = (result_29 + result_28);
                let result_31 : bits(16) = (result_30 + result_27);
                V{16}(d_3) = result_31;
            else
                if (size == '10') then
                    let d_4 : integer{0..31} = UInt{5}(Rd);
                    let n_4 : integer{0..31} = UInt{5}(Rn);
                    let operand_4 : bits(128) = V{128}(n_4);
                    let hi_18 : bits(32) = operand_4[64 +: 64][32 +: 32];
                    let lo_18 : bits(32) = operand_4[64 +: 64][0 +: 32];
                    let result_32 : bits(32) = (lo_18 + hi_18);
                    let hi_19 : bits(32) = operand_4[0 +: 64][32 +: 32];
                    let lo_19 : bits(32) = operand_4[0 +: 64][0 +: 32];
                    let result_33 : bits(32) = (lo_19 + hi_19);
                    let result_34 : bits(32) = (result_33 + result_32);
                    V{32}(d_4) = result_34;
                else
                    Undefined();
                end;
            end;
        end;
    end;
end;
