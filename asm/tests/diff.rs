#![cfg(feature = "llvm")]

use asm::types::{Add64AddsubShift, AddAddsubShiftOp, Adds64AddsubShift, AddsAddsubShiftOp, Gpr};
use asm::{Inst, Mapping};
use extasm::Assembler;
use extasm::llvm::LlvmMc;

const DIFF_CASES: &[Inst] = &[
    Inst::Add64AddsubShift(Add64AddsubShift {
        xd: Gpr { index: 1 },
        xn: Gpr { index: 2 },
        xm: Gpr { index: 3 },
        shift: AddAddsubShiftOp::LSR,
        amount: 1,
    }),
    Inst::Adds64AddsubShift(Adds64AddsubShift {
        xd: Gpr { index: 1 },
        xn: Gpr { index: 2 },
        xm: Gpr { index: 3 },
        shift: AddsAddsubShiftOp::LSR,
        amount: 1,
    }),
];

fn format(inst: &Inst) -> String {
    match inst {
        Inst::Add64AddsubShift(i) => {
            let shift = match i.shift {
                AddAddsubShiftOp::LSL => "lsl",
                AddAddsubShiftOp::LSR => "lsr",
                AddAddsubShiftOp::ASR => "asr",
            };
            format!(
                "add x{}, x{}, x{}, {shift} #{}",
                i.xd.index, i.xn.index, i.xm.index, i.amount,
            )
        }
        Inst::Adds64AddsubShift(i) => {
            let shift = match i.shift {
                AddsAddsubShiftOp::LSL => "lsl",
                AddsAddsubShiftOp::LSR => "lsr",
                AddsAddsubShiftOp::ASR => "asr",
            };
            format!(
                "adds x{}, x{}, x{}, {shift} #{}",
                i.xd.index, i.xn.index, i.xm.index, i.amount,
            )
        }
    }
}

#[test]
fn diff_llvm() {
    let llvm = LlvmMc::new().unwrap();
    for inst in DIFF_CASES {
        let our_bits = inst.encode().unwrap();
        let text = format(inst);
        let llvm_bits = llvm.assemble(&text).unwrap();
        assert_eq!(our_bits, llvm_bits, "us and llvm-mc disagree for {text}");
    }
}
