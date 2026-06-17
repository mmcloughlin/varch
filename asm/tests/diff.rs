#![cfg(feature = "llvm")]

use asm::Inst;
use asm::U8Max;
use asm::types::{
    Add64AddsubExt, Add64AddsubImm, Add64AddsubShift, AddAddsubExtOp, AddAddsubImmOp,
    AddAddsubShiftOp, Adds64AddsubShift, AddsAddsubShiftOp, And32LogImm, And32LogShift,
    And64LogImm, AndLogShiftOp, Gpr, GprSp, LogicalImmediate32, LogicalImmediate64, Umulh64Dp3src,
};
use extasm::Assembler;
use extasm::llvm::LlvmMc;

fn diff_cases() -> Vec<Inst> {
    vec![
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
            amount: U8Max::new(1).expect("in range"),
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
        Inst::And64LogImm(And64LogImm {
            xd: GprSp { index: 31 },
            xn: Gpr { index: 31 },
            imm: LogicalImmediate64::from_u64(0xff).expect("valid logical immediate"),
        }),
        Inst::And64LogImm(And64LogImm {
            xd: GprSp { index: 5 },
            xn: Gpr { index: 6 },
            imm: LogicalImmediate64::from_u64(0x0f0f_0f0f_0f0f_0f0f)
                .expect("valid logical immediate"),
        }),
        Inst::And64LogImm(And64LogImm {
            xd: GprSp { index: 1 },
            xn: Gpr { index: 2 },
            imm: LogicalImmediate64::from_u64(0xffff_ffff_ffff_fffe)
                .expect("valid logical immediate"),
        }),
        Inst::And32LogImm(And32LogImm {
            wd: GprSp { index: 31 },
            wn: Gpr { index: 31 },
            imm: LogicalImmediate32::from_u32(0xff).expect("valid logical immediate"),
        }),
        Inst::And32LogImm(And32LogImm {
            wd: GprSp { index: 5 },
            wn: Gpr { index: 6 },
            imm: LogicalImmediate32::from_u32(0x0f0f_0f0f).expect("valid logical immediate"),
        }),
        Inst::And32LogImm(And32LogImm {
            wd: GprSp { index: 1 },
            wn: Gpr { index: 2 },
            imm: LogicalImmediate32::from_u32(0xffff_fffe).expect("valid logical immediate"),
        }),
        Inst::Add64AddsubExt(Add64AddsubExt {
            xd: GprSp { index: 1 },
            xn: GprSp { index: 2 },
            m: Gpr { index: 3 },
            extend: AddAddsubExtOp::Uxtw,
            amount: U8Max::new(2).expect("in range"),
        }),
        Inst::Add64AddsubExt(Add64AddsubExt {
            xd: GprSp { index: 5 },
            xn: GprSp { index: 6 },
            m: Gpr { index: 7 },
            extend: AddAddsubExtOp::Uxtx,
            amount: U8Max::new(3).expect("in range"),
        }),
        Inst::Add64AddsubExt(Add64AddsubExt {
            xd: GprSp { index: 31 },
            xn: GprSp { index: 2 },
            m: Gpr { index: 3 },
            extend: AddAddsubExtOp::Uxtb,
            amount: U8Max::new(0).expect("in range"),
        }),
        Inst::Add64AddsubExt(Add64AddsubExt {
            xd: GprSp { index: 1 },
            xn: GprSp { index: 31 },
            m: Gpr { index: 31 },
            extend: AddAddsubExtOp::Sxth,
            amount: U8Max::new(4).expect("in range"),
        }),
        Inst::Add64AddsubExt(Add64AddsubExt {
            xd: GprSp { index: 1 },
            xn: GprSp { index: 2 },
            m: Gpr { index: 3 },
            extend: AddAddsubExtOp::Sxtx,
            amount: U8Max::new(1).expect("in range"),
        }),
        Inst::Umulh64Dp3src(Umulh64Dp3src {
            xd: Gpr { index: 3 },
            xn: Gpr { index: 5 },
            xm: Gpr { index: 7 },
        }),
        Inst::Umulh64Dp3src(Umulh64Dp3src {
            xd: Gpr { index: 31 },
            xn: Gpr { index: 31 },
            xm: Gpr { index: 31 },
        }),
    ]
}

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

fn wsp(r: &GprSp) -> String {
    if r.index == 31 {
        "wsp".to_string()
    } else {
        format!("w{}", r.index)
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
                i.amount.value(),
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
        Inst::And64LogImm(i) => {
            format!(
                "and {}, {}, #0x{:x}",
                xsp(&i.xd),
                xreg(&i.xn),
                i.imm.value().expect("valid logical immediate"),
            )
        }
        Inst::And32LogImm(i) => {
            format!(
                "and {}, {}, #0x{:x}",
                wsp(&i.wd),
                wreg(&i.wn),
                i.imm.value().expect("valid logical immediate"),
            )
        }
        Inst::Add64AddsubExt(i) => {
            let extend = match i.extend {
                AddAddsubExtOp::Uxtb => "uxtb",
                AddAddsubExtOp::Uxth => "uxth",
                AddAddsubExtOp::Uxtw => "uxtw",
                AddAddsubExtOp::Uxtx => "uxtx",
                AddAddsubExtOp::Sxtb => "sxtb",
                AddAddsubExtOp::Sxth => "sxth",
                AddAddsubExtOp::Sxtw => "sxtw",
                AddAddsubExtOp::Sxtx => "sxtx",
            };
            // Rm prints as X for the doubleword extends (UXTX, SXTX)
            // and as W for all others.
            let m = match i.extend {
                AddAddsubExtOp::Uxtx | AddAddsubExtOp::Sxtx => xreg(&i.m),
                _ => wreg(&i.m),
            };
            format!(
                "add {}, {}, {m}, {extend} #{}",
                xsp(&i.xd),
                xsp(&i.xn),
                i.amount.value()
            )
        }
        Inst::Umulh64Dp3src(i) => {
            format!("umulh {}, {}, {}", xreg(&i.xd), xreg(&i.xn), xreg(&i.xm))
        }
    }
}

#[test]
fn diff_llvm() {
    let llvm = LlvmMc::new().unwrap();
    for inst in &diff_cases() {
        let our_bits = inst.clone().encode().unwrap();
        let text = format(inst);
        let llvm_bits = llvm.assemble(&text).unwrap();
        assert_eq!(our_bits, llvm_bits, "us and llvm-mc disagree for {text}");
    }
}
