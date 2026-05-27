#![cfg(feature = "llvm")]

use asm::types::{
    Add64AddsubImm, Add64AddsubShift, AddAddsubImmOp, AddAddsubShiftOp, Adds64AddsubShift,
    AddsAddsubShiftOp, And32LogShift, AndLogShiftOp, Gpr, GprSp,
};
use asm::{Inst, Mapping};
use extasm::Assembler;
use extasm::llvm::LlvmMc;

const DIFF_CASES: &[Inst] = &[
    Inst::Add64AddsubShift(Add64AddsubShift {
        xd: Gpr { index: 1 },
        xn: Gpr { index: 2 },
        xm: Gpr { index: 31 },
        shift: AddAddsubShiftOp::Lsr,
        amount: 1,
    }),
    Inst::Adds64AddsubShift(Adds64AddsubShift {
        xd: Gpr { index: 1 },
        xn: Gpr { index: 2 },
        xm: Gpr { index: 31 },
        shift: AddsAddsubShiftOp::Lsr,
        amount: 1,
    }),
    Inst::And32LogShift(And32LogShift {
        wd: Gpr { index: 1 },
        wn: Gpr { index: 2 },
        wm: Gpr { index: 31 },
        shift: AndLogShiftOp::Lsr,
        amount: 1,
    }),
    Inst::Add64AddsubImm(Add64AddsubImm {
        xd: GprSp { index: 1 },
        xn: GprSp { index: 2 },
        imm: 0xabc,
        shift: AddAddsubImmOp::Lsl0,
    }),
    Inst::Add64AddsubImm(Add64AddsubImm {
        xd: GprSp { index: 3 },
        xn: GprSp { index: 31 },
        imm: 0x123,
        shift: AddAddsubImmOp::Lsl12,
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

fn xsp(r: &GprSp) -> String {
    if r.index == 31 {
        "sp".to_string()
    } else {
        format!("x{}", r.index)
    }
}

fn format(inst: &Inst) -> String {
    match inst {
        Inst::Add64AddsubShift(i) => {
            let shift = match i.shift {
                AddAddsubShiftOp::Lsl => "lsl",
                AddAddsubShiftOp::Lsr => "lsr",
                AddAddsubShiftOp::Asr => "asr",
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
                AddsAddsubShiftOp::Lsl => "lsl",
                AddsAddsubShiftOp::Lsr => "lsr",
                AddsAddsubShiftOp::Asr => "asr",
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
                AndLogShiftOp::Lsl => "lsl",
                AndLogShiftOp::Lsr => "lsr",
                AndLogShiftOp::Asr => "asr",
                AndLogShiftOp::Ror => "ror",
            };
            format!(
                "and {}, {}, {}, {shift} #{}",
                wreg(&i.wd),
                wreg(&i.wn),
                wreg(&i.wm),
                i.amount,
            )
        }
        Inst::Add64AddsubImm(i) => {
            let shift = match i.shift {
                AddAddsubImmOp::Lsl0 => 0,
                AddAddsubImmOp::Lsl12 => 12,
            };
            format!(
                "add {}, {}, #{}, lsl #{shift}",
                xsp(&i.xd),
                xsp(&i.xn),
                i.imm,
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
