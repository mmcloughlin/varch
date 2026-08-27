import types;
import operands;

mapping encdec_add_64_addsub_imm (asm: Add64AddsubImm) <-> (enc: EncAdd64AddsubImm) {
    Add64AddsubImm { xd, xn, imm, shift }
      <-> EncAdd64AddsubImm {
              sh: encdec_add_addsub_imm_shift(shift),
              imm12: imm,
              rn: encdec_gpr_sp(xn),
              rd: encdec_gpr_sp(xd),
          },
}
