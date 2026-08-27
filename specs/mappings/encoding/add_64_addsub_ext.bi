import types;
import operands;
import builtins;

mapping encdec_add_64_addsub_ext (asm: Add64AddsubExt) <-> (enc: EncAdd64AddsubExt) {
    Add64AddsubExt { xd, xn, m, extend, amount }
      <-> EncAdd64AddsubExt {
              rm: encdec_gpr(m),
              option: encdec_add_addsub_ext_op(extend),
              imm3: encdec_u8max(amount),
              rn: encdec_gpr_sp(xn),
              rd: encdec_gpr_sp(xd),
          },
}
