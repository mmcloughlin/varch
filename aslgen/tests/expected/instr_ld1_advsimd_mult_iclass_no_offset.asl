func instr_ld1_advsimd_mult_iclass_no_offset(Q : bits(1), L : bits(1), opcode : bits(4), size : bits(2), Rn : bits(5), Rt : bits(5))
begin
    // beginning of decode section
    if !IsFeatureImplemented(FEAT_AdvSIMD) then EndOfDecode(Decode_UNDEF); end;
    let t : integer = UInt(Rt);
    let n : integer = UInt(Rn);
    let m : integer = ARBITRARY : integer;
    let wback : boolean = FALSE;
    let nontemporal : boolean = FALSE;
    let tagchecked : boolean = wback || n != 31;
    // end of decode section

    // beginning of post decode section
    let datasize : integer{} = 64 << UInt(Q);
    let esize : integer{} = 8 << UInt(size);
    let elements : integer = datasize DIV esize;

    var rpt : integer;                // number of iterations
    let selem : integer = 1; // structure elements

    case opcode of
        when '0010' => rpt = 4;    // LD/ST1 (4 registers)
        when '0110' => rpt = 3;    // LD/ST1 (3 registers)
        when '1010' => rpt = 2;    // LD/ST1 (2 registers)
        when '0111' => rpt = 1;    // LD/ST1 (1 register)
        otherwise => EndOfDecode(Decode_UNDEF);
    end;
    // end of post decode section

    // beginning of execute section
    AArch64_CheckFPAdvSIMDEnabled();

    var address : bits(64);
    var eaddr : bits(64);
    var rval : bits(datasize);
    var tt : integer;
    var offs : bits(64) = Zeros{64};
    let ebytes : integer{} = esize DIV 8;

    let privileged : boolean = PSTATE.EL != EL0;
    let accdesc : AccessDescriptor = CreateAccDescASIMD(MemOp_LOAD, nontemporal, tagchecked,
                                                           privileged);
    if n == 31 then
        CheckSPAlignment();
        address = SP{64}();
    else
        address = X{64}(n);
    end;

    for r = 0 to rpt-1 do
        for e = 0 to elements-1 do
            tt = (t + r) MOD 32;
            for s = 0 to selem-1 do
                rval = V{datasize}(tt);
                eaddr = AddressIncrement(address, offs, accdesc);
                rval[e*:esize] = Mem{esize}(eaddr, accdesc);
                V{datasize}(tt) = rval;
                offs = offs + ebytes;
                tt = (tt + 1) MOD 32;
            end;
        end;
    end;
    if wback then
        if m != 31 then
            offs = X{64}(m);
        end;
        address = AddressAdd(address, offs, accdesc);
        if n == 31 then
            SP{64}() = address;
        else
            X{64}(n) = address;
        end;
    end;
    // end of execute section
end;
