#![cfg(feature = "llvm")]

use asm::types::{
    Add64AddsubShift, AddAddsubShiftOp, Adds64AddsubShift, AddsAddsubShiftOp, And32LogShift,
    AndLogShiftOp, Gpr,
};
use asm::{Inst, Mapping};
use extasm::Assembler;
use extasm::llvm::LlvmMc;

const DIFF_CASES: &[Inst] = &[
    Inst::Add64AddsubShift(Add64AddsubShift {
        xd: Gpr { index: 1 },
        xn: Gpr { index: 2 },
        xm: Gpr { index: 31 },
        shift: AddAddsubShiftOp::LSR,
        amount: 1,
    }),
    Inst::Adds64AddsubShift(Adds64AddsubShift {
        xd: Gpr { index: 1 },
        xn: Gpr { index: 2 },
        xm: Gpr { index: 31 },
        shift: AddsAddsubShiftOp::LSR,
        amount: 1,
    }),
    Inst::And32LogShift(And32LogShift {
        wd: Gpr { index: 1 },
        wn: Gpr { index: 2 },
        wm: Gpr { index: 31 },
        shift: AndLogShiftOp::LSR,
        amount: 1,
    }),
];

fn xreg(r: &Gpr) -> String {
    if r.index == 31 {
        "xzr".to_string()
    } else {
        format!("x{}", r.index)
    }
}

fn wreg(r: &Gpr) -> String {
    if r.index == 31 {
        "wzr".to_string()
    } else {
        format!("w{}", r.index)
    }
}

fn format(inst: &Inst) -> String {
    match inst {
        Inst::Add64AddsubShift(i) => {
            let shift = match i.shift {
                AddAddsubShiftOp::LSL => "lsl",
                AddAddsubShiftOp::LSR => "lsr",
                AddAddsubShiftOp::ASR => "asr",
            };
            format!(
                "add {}, {}, {}, {shift} #{}",
                xreg(&i.xd),
                xreg(&i.xn),
                xreg(&i.xm),
                i.amount,
            )
        }
        Inst::Adds64AddsubShift(i) => {
            let shift = match i.shift {
                AddsAddsubShiftOp::LSL => "lsl",
                AddsAddsubShiftOp::LSR => "lsr",
                AddsAddsubShiftOp::ASR => "asr",
            };
            format!(
                "adds {}, {}, {}, {shift} #{}",
                xreg(&i.xd),
                xreg(&i.xn),
                xreg(&i.xm),
                i.amount,
            )
        }
        Inst::And32LogShift(i) => {
            let shift = match i.shift {
                AndLogShiftOp::LSL => "lsl",
                AndLogShiftOp::LSR => "lsr",
                AndLogShiftOp::ASR => "asr",
                AndLogShiftOp::ROR => "ror",
            };
            format!(
                "and {}, {}, {}, {shift} #{}",
                wreg(&i.wd),
                wreg(&i.wn),
                wreg(&i.wm),
                i.amount,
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
