import types;
import operands;

mapping encdec_add_64_addsub_ext (asm: Add64AddsubExt) <-> (enc: EncAdd64AddsubExt) {
    asm <-> Add64AddsubExt { xd, xn, m, extend, amount };
    xd <-> encdec_gpr_sp() <-> rd;
    xn <-> encdec_gpr_sp() <-> rn;
    m <-> encdec_gpr() <-> rm;
    extend <-> encdec_add_addsub_ext_op() <-> option;
    EncAdd64AddsubExt { rm, option, imm3: amount, rn, rd } <-> enc;
}
