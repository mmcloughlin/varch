// STP_D_ldstpair_pre from instr_stp_fpsimd_iclass_pre_index
func STP_D_ldstpair_pre(imm7: bits(7), Rt2: bits(5), Rn: bits(5), Rt: bits(5))
begin
    let t : integer{0..31} = UInt{5}(Rt);
    let t2 : integer{0..31} = UInt{5}(Rt2);
    let n : integer{0..31} = UInt{5}(Rn);
    let offset : bits(64) = (SignExtend{64, 7}(imm7)[0 +: 61] :: '000');
    let accdesc : AccessDescriptor = CreateAccDescASIMD(MemOp_STORE, FALSE, TRUE, FALSE, TRUE);
    var address_2 : bits(64);
    if (n == 31) then
        let address : bits(64) = SP{64}();
        address_2 = address;
    else
        let address_1 : bits(64) = X{64}(n);
        address_2 = address_1;
    end;
    let result : bits(64) = (address_2 + offset);
    let previous_detection : boolean = (address_2[55 +: 1] != address_2[54 +: 1]);
    let cpta_detected : boolean = ((result[56 +: 8] != address_2[56 +: 8]) || previous_detection);
    let data : bits(128) = (V{64}(t2) :: V{64}(t));
    Mem{128}(result, accdesc) = data;
    if (n == 31) then
        SP{64}() = result;
    else
        X{64}(n) = result;
    end;
end;
