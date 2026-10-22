// AND_64_log_imm from instr_and_log_imm
func AND_64_log_imm(N: bits(1), immr: bits(6), imms: bits(6), Rn: bits(5), Rd: bits(5))
begin
    let d : integer{0..31} = UInt{5}(Rd);
    let n : integer{0..31} = UInt{5}(Rn);
    if (((N :: NOT imms) AND '1111110') == '0000000') then
        Undefined();
    end;
    var levels_4 : bits(6);
    if (N == '1') then
        levels_4 = '111111';
    else
        var levels_3 : bits(6);
        if (imms[5 +: 1] == '0') then
            levels_3 = '011111';
        else
            var levels_2 : bits(6);
            if (imms[4 +: 1] == '0') then
                levels_2 = '001111';
            else
                var levels_1 : bits(6);
                if (imms[3 +: 1] == '0') then
                    levels_1 = '000111';
                else
                    let levels : bits(6) = if (imms[2 +: 1] == '0') then '000011' else '000001';
                    levels_1 = levels;
                end;
                levels_2 = levels_1;
            end;
            levels_3 = levels_2;
        end;
        levels_4 = levels_3;
    end;
    if ((imms AND levels_4) == levels_4) then
        Undefined();
    end;
    let s : integer{0..63} = UInt{6}((imms AND levels_4));
    let r : integer{0..63} = UInt{6}((immr AND levels_4));
    let diff : integer{-63..63} = (s - r);
    let d_1 : bits(6) = (diff[0 +: 6] AND levels_4);
    var tmask_10 : bits(64);
    var wmask_10 : bits(64);
    if (N == '1') then
        let welem : bits(64) = LSR{64}('1111111111111111111111111111111111111111111111111111111111111111', UInt{6}((NOT imms AND levels_4)));
        let telem : bits(64) = LSR{64}('1111111111111111111111111111111111111111111111111111111111111111', UInt{6}((NOT d_1 AND levels_4)));
        let wmask : bits(64) = Replicate{64, 64}(ROR{64}(welem, r));
        let tmask : bits(64) = Replicate{64, 64}(telem);
        tmask_10 = tmask;
        wmask_10 = wmask;
    else
        var tmask_9 : bits(64);
        var wmask_9 : bits(64);
        if (imms[5 +: 1] == '0') then
            let welem_1 : bits(32) = LSR{32}('11111111111111111111111111111111', UInt{6}((NOT imms AND levels_4)));
            let telem_1 : bits(32) = LSR{32}('11111111111111111111111111111111', UInt{6}((NOT d_1 AND levels_4)));
            let wmask_1 : bits(64) = Replicate{64, 32}(ROR{32}(welem_1, r));
            let tmask_1 : bits(64) = Replicate{64, 32}(telem_1);
            tmask_9 = tmask_1;
            wmask_9 = wmask_1;
        else
            var tmask_8 : bits(64);
            var wmask_8 : bits(64);
            if (imms[4 +: 1] == '0') then
                let welem_2 : bits(16) = LSR{16}('1111111111111111', UInt{6}((NOT imms AND levels_4)));
                let telem_2 : bits(16) = LSR{16}('1111111111111111', UInt{6}((NOT d_1 AND levels_4)));
                let wmask_2 : bits(64) = Replicate{64, 16}(ROR{16}(welem_2, r));
                let tmask_2 : bits(64) = Replicate{64, 16}(telem_2);
                tmask_8 = tmask_2;
                wmask_8 = wmask_2;
            else
                var tmask_7 : bits(64);
                var wmask_7 : bits(64);
                if (imms[3 +: 1] == '0') then
                    let welem_3 : bits(8) = LSR{8}('11111111', UInt{6}((NOT imms AND levels_4)));
                    let telem_3 : bits(8) = LSR{8}('11111111', UInt{6}((NOT d_1 AND levels_4)));
                    let wmask_3 : bits(64) = Replicate{64, 8}(ROR{8}(welem_3, r));
                    let tmask_3 : bits(64) = Replicate{64, 8}(telem_3);
                    tmask_7 = tmask_3;
                    wmask_7 = wmask_3;
                else
                    var tmask_6 : bits(64);
                    var wmask_6 : bits(64);
                    if (imms[2 +: 1] == '0') then
                        let welem_4 : bits(4) = LSR{4}('1111', UInt{6}((NOT imms AND levels_4)));
                        let telem_4 : bits(4) = LSR{4}('1111', UInt{6}((NOT d_1 AND levels_4)));
                        let wmask_4 : bits(64) = Replicate{64, 4}(ROR{4}(welem_4, r));
                        let tmask_4 : bits(64) = Replicate{64, 4}(telem_4);
                        tmask_6 = tmask_4;
                        wmask_6 = wmask_4;
                    else
                        let welem_5 : bits(2) = LSR{2}('11', UInt{6}((NOT imms AND levels_4)));
                        let telem_5 : bits(2) = LSR{2}('11', UInt{6}((NOT d_1 AND levels_4)));
                        let wmask_5 : bits(64) = Replicate{64, 2}(ROR{2}(welem_5, r));
                        let tmask_5 : bits(64) = Replicate{64, 2}(telem_5);
                        tmask_6 = tmask_5;
                        wmask_6 = wmask_5;
                    end;
                    tmask_7 = tmask_6;
                    wmask_7 = wmask_6;
                end;
                tmask_8 = tmask_7;
                wmask_8 = wmask_7;
            end;
            tmask_9 = tmask_8;
            wmask_9 = wmask_8;
        end;
        tmask_10 = tmask_9;
        wmask_10 = wmask_9;
    end;
    let operand1 : bits(64) = X{64}(n);
    let result : bits(64) = (operand1 AND wmask_10);
    if (d == 31) then
        SP{64}() = result;
    else
        X{64}(d) = result;
    end;
end;
