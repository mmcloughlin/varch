enum ShiftType {
    Lsl,
    Lsr,
    Asr,
}

mapping encdec_shift (op: ShiftType) <-> (shift: bits(2)) {
    ShiftType::Lsl <-> 0b00,
    ShiftType::Lsr <-> 0b01,
    ShiftType::Asr <-> 0b10,
}
