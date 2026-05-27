import types;
import operands;

mapping encdec_add_64_addsub_imm (asm: Add64AddsubImm) <-> (enc: EncAdd64AddsubImm) {
    asm <-> Add64AddsubImm { xd, xn, imm, shift };
    xd <-> encdec_gpr_sp() <-> rd;
    xn <-> encdec_gpr_sp() <-> rn;
    shift <-> encdec_add_addsub_imm_shift() <-> sh;
    EncAdd64AddsubImm { sh, imm12: imm, rn, rd } <-> enc;
}
