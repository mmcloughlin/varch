import types;

mapping encdec_gpr (reg: Gpr) <-> (r: bits(5)) {
    reg <-> Gpr { index: r };
}

mapping encdec_add_addsub_shift_op (op: AddAddsubShiftOp) <-> (shift: bits(2)) {
    match op <-> shift {
        AddAddsubShiftOp::LSL <-> 0b00,
        AddAddsubShiftOp::LSR <-> 0b01,
        AddAddsubShiftOp::ASR <-> 0b10,
    }
}

mapping encdec_adds_addsub_shift_op (op: AddsAddsubShiftOp) <-> (shift: bits(2)) {
    match op <-> shift {
        AddsAddsubShiftOp::LSL <-> 0b00,
        AddsAddsubShiftOp::LSR <-> 0b01,
        AddsAddsubShiftOp::ASR <-> 0b10,
    }
}

mapping encdec_and_log_shift_op (op: AndLogShiftOp) <-> (shift: bits(2)) {
    match op <-> shift {
        AndLogShiftOp::LSL <-> 0b00,
        AndLogShiftOp::LSR <-> 0b01,
        AndLogShiftOp::ASR <-> 0b10,
        AndLogShiftOp::ROR <-> 0b11,
    }
}
