#![cfg(feature = "llvm")]

use aarch64_asm::Inst;
use aarch64_asm::types::{
    Add64AddsubExt, Add64AddsubImm, Add64AddsubShift, AddAddsubExtOp, AddAddsubImmOp,
    AddAddsubShiftOp, Adds64AddsubShift, AddsAddsubShiftOp, And32LogImm, And32LogShift,
    And64LogImm, AndLogShiftOp, Csel64Condsel, CselOp, Gpr, GprSp, Ldr64LdstPos, Ldrb32LdstPos,
    Ldur64LdstUnscaled, LogicalImmediate32, LogicalImmediate64, Madd64aDp3src, Umulh64Dp3src,
};
use extasm::llvm::LlvmMc;
use extasm::{Assembler, Target};
use prim::{ScaledU16InU16, SignedI16InU16, U8Max, U16Max};

/// A general-purpose register operand from a raw index.
fn gpr(index: u8) -> Gpr {
    Gpr {
        index: U8Max::new(index).expect("register index in range"),
    }
}

/// A stack-or-general register operand from a raw index.
fn gpr_sp(index: u8) -> GprSp {
    GprSp {
        index: U8Max::new(index).expect("register index in range"),
    }
}

fn diff_cases() -> Vec<Inst> {
    [data_processing_cases(), load_store_cases()].concat()
}

fn data_processing_cases() -> Vec<Inst> {
    let mut cases = vec![
        Inst::Add64AddsubShift(Add64AddsubShift {
            xd: gpr(1),
            xn: gpr(2),
            xm: gpr(31),
            shift: AddAddsubShiftOp::Lsr,
            amount: U8Max::new(1).expect("amount in range"),
        }),
        Inst::Adds64AddsubShift(Adds64AddsubShift {
            xd: gpr(1),
            xn: gpr(2),
            xm: gpr(31),
            shift: AddsAddsubShiftOp::Lsr,
            amount: U8Max::new(1).expect("amount in range"),
        }),
        Inst::And32LogShift(And32LogShift {
            wd: gpr(1),
            wn: gpr(2),
            wm: gpr(31),
            shift: AndLogShiftOp::Lsr,
            amount: U8Max::new(1).expect("in range"),
        }),
        Inst::Add64AddsubImm(Add64AddsubImm {
            xd: gpr_sp(1),
            xn: gpr_sp(2),
            imm: U16Max::new(0xabc).expect("imm12 in range"),
            shift: AddAddsubImmOp::Lsl0,
        }),
        Inst::Add64AddsubImm(Add64AddsubImm {
            xd: gpr_sp(3),
            xn: gpr_sp(31),
            imm: U16Max::new(0x123).expect("imm12 in range"),
            shift: AddAddsubImmOp::Lsl12,
        }),
        Inst::And64LogImm(And64LogImm {
            xd: gpr_sp(31),
            xn: gpr(31),
            imm: LogicalImmediate64::from_u64(0xff).expect("valid logical immediate"),
        }),
        Inst::And64LogImm(And64LogImm {
            xd: gpr_sp(5),
            xn: gpr(6),
            imm: LogicalImmediate64::from_u64(0x0f0f_0f0f_0f0f_0f0f)
                .expect("valid logical immediate"),
        }),
        Inst::And64LogImm(And64LogImm {
            xd: gpr_sp(1),
            xn: gpr(2),
            imm: LogicalImmediate64::from_u64(0xffff_ffff_ffff_fffe)
                .expect("valid logical immediate"),
        }),
        Inst::And32LogImm(And32LogImm {
            wd: gpr_sp(31),
            wn: gpr(31),
            imm: LogicalImmediate32::from_u32(0xff).expect("valid logical immediate"),
        }),
        Inst::And32LogImm(And32LogImm {
            wd: gpr_sp(5),
            wn: gpr(6),
            imm: LogicalImmediate32::from_u32(0x0f0f_0f0f).expect("valid logical immediate"),
        }),
        Inst::And32LogImm(And32LogImm {
            wd: gpr_sp(1),
            wn: gpr(2),
            imm: LogicalImmediate32::from_u32(0xffff_fffe).expect("valid logical immediate"),
        }),
        Inst::Add64AddsubExt(Add64AddsubExt {
            xd: gpr_sp(1),
            xn: gpr_sp(2),
            m: gpr(3),
            extend: AddAddsubExtOp::Uxtw,
            amount: U8Max::new(2).expect("in range"),
        }),
        Inst::Add64AddsubExt(Add64AddsubExt {
            xd: gpr_sp(5),
            xn: gpr_sp(6),
            m: gpr(7),
            extend: AddAddsubExtOp::Uxtx,
            amount: U8Max::new(3).expect("in range"),
        }),
        Inst::Add64AddsubExt(Add64AddsubExt {
            xd: gpr_sp(31),
            xn: gpr_sp(2),
            m: gpr(3),
            extend: AddAddsubExtOp::Uxtb,
            amount: U8Max::new(0).expect("in range"),
        }),
        Inst::Add64AddsubExt(Add64AddsubExt {
            xd: gpr_sp(1),
            xn: gpr_sp(31),
            m: gpr(31),
            extend: AddAddsubExtOp::Sxth,
            amount: U8Max::new(4).expect("in range"),
        }),
        Inst::Add64AddsubExt(Add64AddsubExt {
            xd: gpr_sp(1),
            xn: gpr_sp(2),
            m: gpr(3),
            extend: AddAddsubExtOp::Sxtx,
            amount: U8Max::new(1).expect("in range"),
        }),
        Inst::Umulh64Dp3src(Umulh64Dp3src {
            xd: gpr(3),
            xn: gpr(5),
            xm: gpr(7),
        }),
        Inst::Umulh64Dp3src(Umulh64Dp3src {
            xd: gpr(31),
            xn: gpr(31),
            xm: gpr(31),
        }),
        Inst::Madd64aDp3src(Madd64aDp3src {
            xd: gpr(1),
            xn: gpr(2),
            xm: gpr(3),
            xa: gpr(4),
        }),
        Inst::Madd64aDp3src(Madd64aDp3src {
            xd: gpr(0),
            xn: gpr(0),
            xm: gpr(0),
            xa: gpr(31),
        }),
        Inst::Madd64aDp3src(Madd64aDp3src {
            xd: gpr(31),
            xn: gpr(31),
            xm: gpr(31),
            xa: gpr(31),
        }),
    ];
    cases.extend(CselOp::ALL.map(|cond| {
        Inst::Csel64Condsel(Csel64Condsel {
            xd: gpr(1),
            xn: gpr(2),
            xm: gpr(31),
            cond,
        })
    }));
    cases
}

fn load_store_cases() -> Vec<Inst> {
    vec![
        Inst::Ldr64LdstPos(Ldr64LdstPos {
            xt: gpr(1),
            xn: gpr_sp(2),
            pimm: ScaledU16InU16::new(16).expect("offset in range"),
        }),
        Inst::Ldr64LdstPos(Ldr64LdstPos {
            xt: gpr(31),
            xn: gpr_sp(31),
            pimm: ScaledU16InU16::new(32760).expect("offset in range"),
        }),
        Inst::Ldr64LdstPos(Ldr64LdstPos {
            xt: gpr(0),
            xn: gpr_sp(0),
            pimm: ScaledU16InU16::new(0).expect("offset in range"),
        }),
        Inst::Ldrb32LdstPos(Ldrb32LdstPos {
            wt: gpr(1),
            xn: gpr_sp(2),
            pimm: U16Max::new(16).expect("offset in range"),
        }),
        Inst::Ldrb32LdstPos(Ldrb32LdstPos {
            wt: gpr(31),
            xn: gpr_sp(31),
            pimm: U16Max::new(4095).expect("offset in range"),
        }),
        Inst::Ldrb32LdstPos(Ldrb32LdstPos {
            wt: gpr(0),
            xn: gpr_sp(0),
            pimm: U16Max::new(0).expect("offset in range"),
        }),
        Inst::Ldur64LdstUnscaled(Ldur64LdstUnscaled {
            xt: gpr(1),
            xn: gpr_sp(2),
            simm: SignedI16InU16::new(-8).expect("offset in range"),
        }),
        Inst::Ldur64LdstUnscaled(Ldur64LdstUnscaled {
            xt: gpr(31),
            xn: gpr_sp(31),
            simm: SignedI16InU16::new(-256).expect("offset in range"),
        }),
        Inst::Ldur64LdstUnscaled(Ldur64LdstUnscaled {
            xt: gpr(0),
            xn: gpr_sp(0),
            simm: SignedI16InU16::new(255).expect("offset in range"),
        }),
        Inst::Ldur64LdstUnscaled(Ldur64LdstUnscaled {
            xt: gpr(1),
            xn: gpr_sp(2),
            simm: SignedI16InU16::new(0).expect("offset in range"),
        }),
    ]
}

fn xreg(r: Gpr) -> String {
    if r.index.value() == 31 {
        "xzr".to_string()
    } else {
        format!("x{}", r.index.value())
    }
}

fn wreg(r: Gpr) -> String {
    if r.index.value() == 31 {
        "wzr".to_string()
    } else {
        format!("w{}", r.index.value())
    }
}

fn xsp(r: GprSp) -> String {
    if r.index.value() == 31 {
        "sp".to_string()
    } else {
        format!("x{}", r.index.value())
    }
}

fn wsp(r: GprSp) -> String {
    if r.index.value() == 31 {
        "wsp".to_string()
    } else {
        format!("w{}", r.index.value())
    }
}

fn add_shift(op: AddAddsubShiftOp) -> &'static str {
    match op {
        AddAddsubShiftOp::Lsl => "lsl",
        AddAddsubShiftOp::Lsr => "lsr",
        AddAddsubShiftOp::Asr => "asr",
    }
}

fn adds_shift(op: AddsAddsubShiftOp) -> &'static str {
    match op {
        AddsAddsubShiftOp::Lsl => "lsl",
        AddsAddsubShiftOp::Lsr => "lsr",
        AddsAddsubShiftOp::Asr => "asr",
    }
}

fn and_shift(op: AndLogShiftOp) -> &'static str {
    match op {
        AndLogShiftOp::Lsl => "lsl",
        AndLogShiftOp::Lsr => "lsr",
        AndLogShiftOp::Asr => "asr",
        AndLogShiftOp::Ror => "ror",
    }
}

fn add_imm_shift(op: AddAddsubImmOp) -> u8 {
    match op {
        AddAddsubImmOp::Lsl0 => 0,
        AddAddsubImmOp::Lsl12 => 12,
    }
}

fn extend(op: AddAddsubExtOp) -> &'static str {
    match op {
        AddAddsubExtOp::Uxtb => "uxtb",
        AddAddsubExtOp::Uxth => "uxth",
        AddAddsubExtOp::Uxtw => "uxtw",
        AddAddsubExtOp::Uxtx => "uxtx",
        AddAddsubExtOp::Sxtb => "sxtb",
        AddAddsubExtOp::Sxth => "sxth",
        AddAddsubExtOp::Sxtw => "sxtw",
        AddAddsubExtOp::Sxtx => "sxtx",
    }
}

fn cond(op: CselOp) -> &'static str {
    match op {
        CselOp::Eq => "eq",
        CselOp::Ne => "ne",
        CselOp::Cs => "cs",
        CselOp::Cc => "cc",
        CselOp::Mi => "mi",
        CselOp::Pl => "pl",
        CselOp::Vs => "vs",
        CselOp::Vc => "vc",
        CselOp::Hi => "hi",
        CselOp::Ls => "ls",
        CselOp::Ge => "ge",
        CselOp::Lt => "lt",
        CselOp::Gt => "gt",
        CselOp::Le => "le",
        CselOp::Al => "al",
        CselOp::Nv => "nv",
    }
}

fn format(inst: Inst) -> Option<String> {
    Some(match inst {
        Inst::Add64AddsubShift(i) => {
            format!(
                "add {}, {}, {}, {} #{}",
                xreg(i.xd),
                xreg(i.xn),
                xreg(i.xm),
                add_shift(i.shift),
                i.amount.value(),
            )
        }
        Inst::Adds64AddsubShift(i) => {
            format!(
                "adds {}, {}, {}, {} #{}",
                xreg(i.xd),
                xreg(i.xn),
                xreg(i.xm),
                adds_shift(i.shift),
                i.amount.value(),
            )
        }
        Inst::And32LogShift(i) => {
            format!(
                "and {}, {}, {}, {} #{}",
                wreg(i.wd),
                wreg(i.wn),
                wreg(i.wm),
                and_shift(i.shift),
                i.amount.value(),
            )
        }
        Inst::Add64AddsubImm(i) => {
            format!(
                "add {}, {}, #{}, lsl #{}",
                xsp(i.xd),
                xsp(i.xn),
                i.imm.value(),
                add_imm_shift(i.shift),
            )
        }
        Inst::And64LogImm(i) => {
            format!(
                "and {}, {}, #0x{:x}",
                xsp(i.xd),
                xreg(i.xn),
                i.imm.value().expect("valid logical immediate"),
            )
        }
        Inst::And32LogImm(i) => {
            format!(
                "and {}, {}, #0x{:x}",
                wsp(i.wd),
                wreg(i.wn),
                i.imm.value().expect("valid logical immediate"),
            )
        }
        Inst::Add64AddsubExt(i) => {
            // Rm prints as X for the doubleword extends (UXTX, SXTX)
            // and as W for all others.
            let m = match i.extend {
                AddAddsubExtOp::Uxtx | AddAddsubExtOp::Sxtx => xreg(i.m),
                _ => wreg(i.m),
            };
            format!(
                "add {}, {}, {m}, {} #{}",
                xsp(i.xd),
                xsp(i.xn),
                extend(i.extend),
                i.amount.value()
            )
        }
        Inst::Umulh64Dp3src(i) => {
            format!("umulh {}, {}, {}", xreg(i.xd), xreg(i.xn), xreg(i.xm))
        }
        Inst::Madd64aDp3src(i) => {
            format!(
                "madd {}, {}, {}, {}",
                xreg(i.xd),
                xreg(i.xn),
                xreg(i.xm),
                xreg(i.xa),
            )
        }
        Inst::Csel64Condsel(i) => {
            format!(
                "csel {}, {}, {}, {}",
                xreg(i.xd),
                xreg(i.xn),
                xreg(i.xm),
                cond(i.cond),
            )
        }
        Inst::Ldr64LdstPos(i) => {
            format!("ldr {}, [{}, #{}]", xreg(i.xt), xsp(i.xn), i.pimm.value())
        }
        Inst::Ldrb32LdstPos(i) => {
            format!("ldrb {}, [{}, #{}]", wreg(i.wt), xsp(i.xn), i.pimm.value())
        }
        Inst::Ldur64LdstUnscaled(i) => {
            format!("ldur {}, [{}, #{}]", xreg(i.xt), xsp(i.xn), i.simm.value())
        }
        _ => return None,
    })
}

#[test]
fn diff_llvm() {
    let llvm = LlvmMc::new(Target::Aarch64).unwrap();
    for inst in diff_cases() {
        let our_bits = inst.encode().unwrap();
        let text = format(inst).expect("every differential case has assembly text");
        let llvm_bytes = llvm.assemble(&text).unwrap();
        assert_eq!(
            llvm_bytes,
            our_bits.to_le_bytes(),
            "us and llvm-mc disagree for {text}"
        );
    }
}
