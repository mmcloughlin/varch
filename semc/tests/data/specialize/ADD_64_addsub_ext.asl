// ADD_64_addsub_ext from instr_add_addsub_ext
func ADD_64_addsub_ext(Rm: bits(5), option: bits(3), imm3: bits(3), Rn: bits(5), Rd: bits(5))
begin
    if (((imm3 == '101') || (imm3 == '110')) || (imm3 == '111')) then
        Undefined();
    end;
    let d : integer{0..31} = UInt{5}(Rd);
    let n : integer{0..31} = UInt{5}(Rn);
    let m : integer{0..31} = UInt{5}(Rm);
    let shift : integer{0..4} = (UInt{3}(imm3) as integer{0..4});
    var DecodeRegExtend_7 : ExtendType;
    if (option == '000') then
        DecodeRegExtend_7 = ExtendType_UXTB;
    else
        var DecodeRegExtend_6 : ExtendType;
        if (option == '001') then
            DecodeRegExtend_6 = ExtendType_UXTH;
        else
            var DecodeRegExtend_5 : ExtendType;
            if (option == '010') then
                DecodeRegExtend_5 = ExtendType_UXTW;
            else
                var DecodeRegExtend_4 : ExtendType;
                if (option == '011') then
                    DecodeRegExtend_4 = ExtendType_UXTX;
                else
                    var DecodeRegExtend_3 : ExtendType;
                    if (option == '100') then
                        DecodeRegExtend_3 = ExtendType_SXTB;
                    else
                        var DecodeRegExtend_2 : ExtendType;
                        if (option == '101') then
                            DecodeRegExtend_2 = ExtendType_SXTH;
                        else
                            var DecodeRegExtend_1 : ExtendType;
                            if (option == '110') then
                                DecodeRegExtend_1 = ExtendType_SXTW;
                            else
                                var DecodeRegExtend : ExtendType;
                                if (option == '111') then
                                    DecodeRegExtend = ExtendType_SXTX;
                                else
                                    unreachable;
                                end;
                                DecodeRegExtend_1 = DecodeRegExtend;
                            end;
                            DecodeRegExtend_2 = DecodeRegExtend_1;
                        end;
                        DecodeRegExtend_3 = DecodeRegExtend_2;
                    end;
                    DecodeRegExtend_4 = DecodeRegExtend_3;
                end;
                DecodeRegExtend_5 = DecodeRegExtend_4;
            end;
            DecodeRegExtend_6 = DecodeRegExtend_5;
        end;
        DecodeRegExtend_7 = DecodeRegExtend_6;
    end;
    let chosen : bits(64) = if (n == 31) then SP{64}() else X{64}(n);
    var ExtendReg_6 : bits(64);
    if (DecodeRegExtend_7 == ExtendType_SXTB) then
        let val : bits(64) = X{64}(m);
        let extval : bits(64) = SignExtend{64, 8}(val[0 +: 8]);
        ExtendReg_6 = LSL{64}(extval, shift);
    else
        var ExtendReg_5 : bits(64);
        if (DecodeRegExtend_7 == ExtendType_SXTH) then
            let val_1 : bits(64) = X{64}(m);
            let extval_1 : bits(64) = SignExtend{64, 16}(val_1[0 +: 16]);
            ExtendReg_5 = LSL{64}(extval_1, shift);
        else
            var ExtendReg_4 : bits(64);
            if (DecodeRegExtend_7 == ExtendType_SXTW) then
                let val_2 : bits(64) = X{64}(m);
                let extval_2 : bits(64) = SignExtend{64, 32}(val_2[0 +: 32]);
                ExtendReg_4 = LSL{64}(extval_2, shift);
            else
                var ExtendReg_3 : bits(64);
                if (DecodeRegExtend_7 == ExtendType_SXTX) then
                    let val_3 : bits(64) = X{64}(m);
                    let extval_3 : bits(64) = SignExtend{64, 64}(val_3);
                    ExtendReg_3 = LSL{64}(extval_3, shift);
                else
                    var ExtendReg_2 : bits(64);
                    if (DecodeRegExtend_7 == ExtendType_UXTB) then
                        let val_4 : bits(64) = X{64}(m);
                        let extval_4 : bits(64) = ('00000000000000000000000000000000000000000000000000000000' :: val_4[0 +: 8]);
                        ExtendReg_2 = LSL{64}(extval_4, shift);
                    else
                        var ExtendReg_1 : bits(64);
                        if (DecodeRegExtend_7 == ExtendType_UXTH) then
                            let val_5 : bits(64) = X{64}(m);
                            let extval_5 : bits(64) = ('000000000000000000000000000000000000000000000000' :: val_5[0 +: 16]);
                            ExtendReg_1 = LSL{64}(extval_5, shift);
                        else
                            var ExtendReg : bits(64);
                            if (DecodeRegExtend_7 == ExtendType_UXTW) then
                                let val_6 : bits(64) = X{64}(m);
                                let extval_6 : bits(64) = ('00000000000000000000000000000000' :: val_6[0 +: 32]);
                                ExtendReg = LSL{64}(extval_6, shift);
                            else
                                let val_7 : bits(64) = X{64}(m);
                                ExtendReg = LSL{64}(val_7, shift);
                            end;
                            ExtendReg_1 = ExtendReg;
                        end;
                        ExtendReg_2 = ExtendReg_1;
                    end;
                    ExtendReg_3 = ExtendReg_2;
                end;
                ExtendReg_4 = ExtendReg_3;
            end;
            ExtendReg_5 = ExtendReg_4;
        end;
        ExtendReg_6 = ExtendReg_5;
    end;
    let unsigned_sum : integer{0..36893488147419103230} = (UInt{64}(chosen) + UInt{64}(ExtendReg_6));
    let signed_sum : integer{-18446744073709551616..18446744073709551614} = (SInt{64}(chosen) + SInt{64}(ExtendReg_6));
    let result : bits(64) = unsigned_sum[0 +: 64];
    let n_1 : bits(1) = result[63 +: 1];
    let chosen_1 : bits(1) = if IsZero{64}(result) then '1' else '0';
    let chosen_2 : bits(1) = if (UInt{64}(result) == unsigned_sum) then '0' else '1';
    let chosen_3 : bits(1) = if (SInt{64}(result) == signed_sum) then '0' else '1';
    if (d == 31) then
        SP{64}() = result;
    else
        X{64}(d) = result;
    end;
end;
