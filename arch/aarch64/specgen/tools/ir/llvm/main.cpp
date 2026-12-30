// Disassemble a single AArch64 instruction word and print LLVM's
// internal MCInst representation: opcode mnemonic from the AArch64
// target tablegen plus operands with registers resolved by name and
// immediates printed raw.

#include "llvm/MC/MCAsmInfo.h"
#include "llvm/MC/MCContext.h"
#include "llvm/MC/MCDisassembler/MCDisassembler.h"
#include "llvm/MC/MCInst.h"
#include "llvm/MC/MCInstPrinter.h"
#include "llvm/MC/MCInstrInfo.h"
#include "llvm/MC/MCRegisterInfo.h"
#include "llvm/MC/MCSubtargetInfo.h"
#include "llvm/MC/MCTargetOptions.h"
#include "llvm/MC/TargetRegistry.h"
#include "llvm/Support/CommandLine.h"
#include "llvm/Support/Endian.h"
#include "llvm/Support/TargetSelect.h"
#include "llvm/Support/raw_ostream.h"
#include "llvm/TargetParser/Triple.h"

#include <cassert>

using namespace llvm;

static cl::opt<std::string> HexWord(cl::Positional, cl::Required,
                                    cl::desc("<hex-word>"));

int main(int argc, char **argv) {
  cl::ParseCommandLineOptions(argc, argv,
                              "Disassemble an AArch64 instruction word.\n");

  uint32_t Word;
  if (StringRef(HexWord).getAsInteger(16, Word)) {
    errs() << "expected hex word: " << HexWord << "\n";
    return 2;
  }

  uint8_t Bytes[4];
  support::endian::write32le(Bytes, Word);

  LLVMInitializeAArch64TargetInfo();
  LLVMInitializeAArch64TargetMC();
  LLVMInitializeAArch64Disassembler();

  const Triple TheTriple("aarch64");
  std::string Err;
  const Target *T = TargetRegistry::lookupTarget(TheTriple, Err);
  if (!T) {
    errs() << "lookup target: " << Err << "\n";
    return 1;
  }

  MCTargetOptions Opts;
  std::unique_ptr<MCRegisterInfo> MRI(T->createMCRegInfo(TheTriple));
  assert(MRI && "Unable to create target register info");
  std::unique_ptr<MCAsmInfo> MAI(T->createMCAsmInfo(*MRI, TheTriple, Opts));
  assert(MAI && "Unable to create target asm info");
  std::unique_ptr<MCSubtargetInfo> STI(
      T->createMCSubtargetInfo(TheTriple, "", ""));
  assert(STI && "Unable to create target subtarget info");
  std::unique_ptr<MCInstrInfo> MII(T->createMCInstrInfo());
  assert(MII && "Unable to create target instr info");

  MCContext Ctx(TheTriple, MAI.get(), MRI.get(), STI.get());
  std::unique_ptr<MCDisassembler> DisAsm(T->createMCDisassembler(*STI, Ctx));
  assert(DisAsm && "Unable to create target disassembler");
  std::unique_ptr<MCInstPrinter> IP(
      T->createMCInstPrinter(TheTriple, 0, *MAI, *MII, *MRI));
  assert(IP && "Unable to create target instr printer");

  MCInst Inst;
  uint64_t Size = 0;
  auto Status = DisAsm->getInstruction(Inst, Size, ArrayRef<uint8_t>(Bytes, 4),
                                       0, nulls());
  if (Status != MCDisassembler::Success || Size != 4) {
    errs() << "decode failed\n";
    return 1;
  }

  Inst.dump_pretty(outs(), IP.get(), " ", &Ctx);
  outs() << "\n";

  return 0;
}
