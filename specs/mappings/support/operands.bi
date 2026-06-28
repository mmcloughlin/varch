import types;
import primitives;

mapping encdec_gpr (reg: Gpr) <-> (r: bits(5)) {
    reg <-> Gpr { index: r };
}

mapping encdec_gpr_sp (reg: GprSp) <-> (r: bits(5)) {
    reg <-> GprSp { index: r };
}

mapping encdec_add_addsub_shift_op (op: AddAddsubShiftOp) <-> (shift: bits(2)) {
    match op <-> shift {
        AddAddsubShiftOp::Lsl <-> 0b00,
        AddAddsubShiftOp::Lsr <-> 0b01,
        AddAddsubShiftOp::Asr <-> 0b10,
    }
}

mapping encdec_adds_addsub_shift_op (op: AddsAddsubShiftOp) <-> (shift: bits(2)) {
    match op <-> shift {
        AddsAddsubShiftOp::Lsl <-> 0b00,
        AddsAddsubShiftOp::Lsr <-> 0b01,
        AddsAddsubShiftOp::Asr <-> 0b10,
    }
}

mapping encdec_and_log_shift_op (op: AndLogShiftOp) <-> (shift: bits(2)) {
    match op <-> shift {
        AndLogShiftOp::Lsl <-> 0b00,
        AndLogShiftOp::Lsr <-> 0b01,
        AndLogShiftOp::Asr <-> 0b10,
        AndLogShiftOp::Ror <-> 0b11,
    }
}

mapping encdec_add_addsub_imm_shift (op: AddAddsubImmOp) <-> (sh: bits(1)) {
    match op <-> sh {
        AddAddsubImmOp::Lsl0  <-> 0b0,
        AddAddsubImmOp::Lsl12 <-> 0b1,
    }
}

mapping encdec_add_addsub_ext_op (op: AddAddsubExtOp) <-> (option: bits(3)) {
    match op <-> option {
        AddAddsubExtOp::Uxtb <-> 0b000,
        AddAddsubExtOp::Uxth <-> 0b001,
        AddAddsubExtOp::Uxtw <-> 0b010,
        AddAddsubExtOp::Uxtx <-> 0b011,
        AddAddsubExtOp::Sxtb <-> 0b100,
        AddAddsubExtOp::Sxth <-> 0b101,
        AddAddsubExtOp::Sxtw <-> 0b110,
        AddAddsubExtOp::Sxtx <-> 0b111,
    }
}
