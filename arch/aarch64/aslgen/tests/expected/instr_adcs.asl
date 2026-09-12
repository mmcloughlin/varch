func instr_adcs(sf : bits(1), op : bits(1), S : bits(1), Rm : bits(5), Rn : bits(5), Rd : bits(5))
begin
    // beginning of decode section
    let d : integer{} = UInt(Rd);
    let n : integer{} = UInt(Rn);
    let m : integer{} = UInt(Rm);
    let datasize : integer{} = 32 << UInt(sf);
    // end of decode section

    // beginning of execute section
    let operand1 : bits(datasize) = X{}(n);
    let operand2 : bits(datasize) = X{}(m);
    var result : bits(datasize);
    var nzcv : bits(4);

    (result, nzcv) = AddWithCarry{datasize}(operand1, operand2, PSTATE.C);

    X{datasize}(d) = result;
    PSTATE.[N,Z,C,V] = nzcv;
    // end of execute section
end;
