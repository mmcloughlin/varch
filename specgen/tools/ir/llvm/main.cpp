// Disassemble a single AArch64 instruction word and print LLVM's
// internal representation: the opcode mnemonic from the AArch64
// target tablegen plus the operand list with registers resolved by
// name and immediates printed raw.

#include "llvm/ADT/StringRef.h"
#include "llvm/MC/MCAsmInfo.h"
#include "llvm/MC/MCContext.h"
#include "llvm/MC/MCDisassembler/MCDisassembler.h"
#include "llvm/MC/MCInst.h"
#include "llvm/MC/MCInstrInfo.h"
#include "llvm/MC/MCRegisterInfo.h"
#include "llvm/MC/MCSubtargetInfo.h"
#include "llvm/MC/MCTargetOptions.h"
#include "llvm/MC/TargetRegistry.h"
#include "llvm/Support/Endian.h"
#include "llvm/Support/TargetSelect.h"

#include <cstdint>
#include <iostream>

int main(int argc, char** argv) {
    if (argc != 2) {
        std::cerr << "usage: " << argv[0] << " <hex-word>\n";
        std::cerr << "  hex-word is 8 hex digits (e.g. 8b020020 for ADD X0, X1, X2)\n";
        return 2;
    }

    uint32_t word;
    if (llvm::StringRef(argv[1]).getAsInteger(16, word)) {
        std::cerr << "expected hex word: " << argv[1] << "\n";
        return 2;
    }

    uint8_t bytes[4];
    llvm::support::endian::write32le(bytes, word);

    LLVMInitializeAArch64TargetInfo();
    LLVMInitializeAArch64TargetMC();
    LLVMInitializeAArch64Disassembler();

    const std::string triple = "aarch64";
    std::string err;
    const llvm::Target* target = llvm::TargetRegistry::lookupTarget(triple, err);
    if (!target) {
        std::cerr << "lookup target: " << err << "\n";
        return 1;
    }

    llvm::MCTargetOptions opts;
    std::unique_ptr<llvm::MCRegisterInfo> mri(target->createMCRegInfo(triple));
    std::unique_ptr<llvm::MCAsmInfo> mai(target->createMCAsmInfo(*mri, triple, opts));
    std::unique_ptr<llvm::MCSubtargetInfo> sti(target->createMCSubtargetInfo(triple, "", ""));
    std::unique_ptr<llvm::MCInstrInfo> mii(target->createMCInstrInfo());

    llvm::MCContext ctx(llvm::Triple(triple), mai.get(), mri.get(), sti.get());
    std::unique_ptr<llvm::MCDisassembler> dis(target->createMCDisassembler(*sti, ctx));
    if (!dis) {
        std::cerr << "createMCDisassembler failed\n";
        return 1;
    }

    llvm::MCInst inst;
    uint64_t size = 0;
    auto status = dis->getInstruction(inst, size, llvm::ArrayRef<uint8_t>(bytes, 4), 0, llvm::nulls());
    if (status != llvm::MCDisassembler::Success || size != 4) {
        std::cerr << "decode failed\n";
        return 1;
    }

    std::cout << "opcode " << mii->getName(inst.getOpcode()).str() << "\n";
    for (unsigned i = 0; i < inst.getNumOperands(); ++i) {
        const auto& op = inst.getOperand(i);
        std::cout << "operand[" << i << "] ";
        if (op.isReg()) {
            std::cout << "reg " << mri->getName(op.getReg()) << "\n";
        } else if (op.isImm()) {
            std::cout << "imm " << op.getImm() << "\n";
        } else {
            std::cout << "other\n";
        }
    }

    return 0;
}
