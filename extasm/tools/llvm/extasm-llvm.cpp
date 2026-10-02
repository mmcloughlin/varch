// A machine-readable interface to LLVM's assembler and disassembler.
//
// Usage: extasm-llvm (assemble | disassemble) --triple=<triple>
//                    [--mattr=<features>]
//
// Reads one input a line from stdin and writes one JSON record per input to
// stdout.  An assembly input is a line of assembly text, and a disassembly
// input an instruction's bytes in hexadecimal, in memory order. Each input is
// assembled or disassembled on its own, so no state carries from one input to
// the next.

#include "llvm/ADT/ArrayRef.h"
#include "llvm/ADT/SmallVector.h"
#include "llvm/ADT/StringExtras.h"
#include "llvm/ADT/StringRef.h"
#include "llvm/MC/MCAsmInfo.h"
#include "llvm/MC/MCCodeEmitter.h"
#include "llvm/MC/MCContext.h"
#include "llvm/MC/MCDisassembler/MCDisassembler.h"
#include "llvm/MC/MCFixup.h"
#include "llvm/MC/MCInst.h"
#include "llvm/MC/MCInstPrinter.h"
#include "llvm/MC/MCInstrInfo.h"
#include "llvm/MC/MCObjectFileInfo.h"
#include "llvm/MC/MCParser/MCAsmParser.h"
#include "llvm/MC/MCParser/MCTargetAsmParser.h"
#include "llvm/MC/MCRegisterInfo.h"
#include "llvm/MC/MCStreamer.h"
#include "llvm/MC/MCSubtargetInfo.h"
#include "llvm/MC/MCTargetOptions.h"
#include "llvm/MC/TargetRegistry.h"
#include "llvm/Support/CommandLine.h"
#include "llvm/Support/Error.h"
#include "llvm/Support/InitLLVM.h"
#include "llvm/Support/JSON.h"
#include "llvm/Support/LineIterator.h"
#include "llvm/Support/MemoryBuffer.h"
#include "llvm/Support/SourceMgr.h"
#include "llvm/Support/TargetSelect.h"
#include "llvm/Support/WithColor.h"
#include "llvm/Support/raw_ostream.h"
#include "llvm/TargetParser/Triple.h"

#include <memory>
#include <optional>
#include <string>
#include <vector>

using namespace llvm;

static StringRef ToolName;

static cl::OptionCategory TargetCategory("Target Options");

static cl::SubCommand Assemble("assemble", "Assemble each line of stdin");
static cl::SubCommand Disassemble("disassemble",
                                  "Disassemble the bytes on each line");

static cl::opt<std::string> TripleName("triple", cl::desc("Target triple"),
                                       cl::value_desc("triple"), cl::Required,
                                       cl::cat(TargetCategory),
                                       cl::sub(cl::SubCommand::getAll()));

static cl::opt<std::string> Features("mattr", cl::desc("Target features"),
                                     cl::value_desc("features"),
                                     cl::cat(TargetCategory),
                                     cl::sub(cl::SubCommand::getAll()));

// Name a diagnostic's kind as the assembler prints it.
static StringRef kindName(SourceMgr::DiagKind Kind) {
  switch (Kind) {
  case SourceMgr::DK_Error:
    return "error";
  case SourceMgr::DK_Warning:
    return "warning";
  case SourceMgr::DK_Remark:
    return "remark";
  case SourceMgr::DK_Note:
    return "note";
  }
  llvm_unreachable("unknown diagnostic kind");
}

// Name a decoder's status as a record gives it.
static StringRef statusName(MCDisassembler::DecodeStatus Status) {
  switch (Status) {
  case MCDisassembler::Fail:
    return "fail";
  case MCDisassembler::SoftFail:
    return "soft_fail";
  case MCDisassembler::Success:
    return "success";
  }
  llvm_unreachable("unknown decode status");
}

namespace {

// An instruction as LLVM prints and encodes it.
struct PrintedInstruction {
  // The printed text, its whitespace collapsed to single spaces.
  std::string Text;

  // The encoding's bytes in hexadecimal, in memory order.
  std::string Encoding;

  // Number of fixups the encoding waits on.
  size_t Fixups;
};

// An assembler diagnostic.
struct Diagnostic {
  SourceMgr::DiagKind Kind;
  std::string Message;
};

// The result of assembling one input.
struct Assembly {
  std::string Input;
  std::vector<PrintedInstruction> Instructions;
  std::vector<Diagnostic> Diagnostics;
};

// The result of disassembling one input.
struct Disassembly {
  std::string Input;

  // Number of bytes the decoder read.
  uint64_t Size;

  MCDisassembler::DecodeStatus Status;

  // The instruction decoded, unless the decode failed.
  std::optional<PrintedInstruction> Decoded;
};

// An input the driver could not read.
struct InputError {
  std::string Input;
  std::string Message;
};

json::Value toJSON(const PrintedInstruction &Inst) {
  return json::Object{{"text", Inst.Text},
                      {"encoding", Inst.Encoding},
                      {"fixups", Inst.Fixups}};
}

json::Value toJSON(const Diagnostic &Diag) {
  return json::Object{{"kind", kindName(Diag.Kind)}, {"message", Diag.Message}};
}

json::Value toJSON(const Assembly &Result) {
  return json::Object{{"input", Result.Input},
                      {"instructions", Result.Instructions},
                      {"diagnostics", Result.Diagnostics}};
}

json::Value toJSON(const Disassembly &Result) {
  json::Object Record{{"input", Result.Input},
                      {"size", Result.Size},
                      {"status", statusName(Result.Status)}};
  if (Result.Decoded)
    Record["instruction"] = *Result.Decoded;
  return Record;
}

json::Value toJSON(const InputError &Malformed) {
  return json::Object{{"input", Malformed.Input}, {"error", Malformed.Message}};
}

} // namespace

namespace {

// A streamer that keeps the instructions a parse emits.
//
// The parser hands each instruction it matches to a streamer. LLVM's own
// streamers print it, write it to an object file or discard it, so this one
// keeps it.
class RecordingStreamer : public MCStreamer {
public:
  explicit RecordingStreamer(MCContext &Context) : MCStreamer(Context) {}

  ArrayRef<MCInst> getInstructions() const { return Instructions; }

  void emitInstruction(const MCInst &Inst, const MCSubtargetInfo &) override {
    Instructions.push_back(Inst);
  }
  bool emitSymbolAttribute(MCSymbol *, MCSymbolAttr) override { return true; }
  void emitCommonSymbol(MCSymbol *, uint64_t, Align) override {}

private:
  SmallVector<MCInst, 1> Instructions;
};

// LLVM's MC layer for one target, set up as llvm-mc sets it up.
class Machine {
public:
  // Set up the MC layer for a triple with the given features.
  static Expected<Machine> create(const Triple &TheTriple, StringRef Features);

  // Assemble one input's text.
  Assembly assemble(StringRef Text) const;

  // Disassemble one instruction's bytes, given in hexadecimal.
  //
  // Fails if the input is not a whole number of bytes in hexadecimal.
  Expected<Disassembly> disassemble(StringRef Hex) const;

private:
  Machine(const Triple &TheTriple, const Target &TheTarget, StringRef Features);

  // Print and encode an instruction.
  PrintedInstruction printAndEncode(const MCInst &Inst) const;

  Triple TheTriple;
  const Target *TheTarget;
  MCTargetOptions Options;
  std::unique_ptr<MCRegisterInfo> RegisterInfo;
  std::unique_ptr<MCAsmInfo> AsmInfo;
  std::unique_ptr<MCSubtargetInfo> SubtargetInfo;
  std::unique_ptr<MCInstrInfo> InstrInfo;
  std::unique_ptr<MCContext> Context;
  std::unique_ptr<MCInstPrinter> Printer;
  std::unique_ptr<MCCodeEmitter> Emitter;
  std::unique_ptr<MCDisassembler> Disassembler;
};

} // namespace

Expected<Machine> Machine::create(const Triple &TheTriple, StringRef Features) {
  std::string Error;
  const Target *TheTarget = TargetRegistry::lookupTarget(TheTriple, Error);
  if (!TheTarget)
    return createStringError(Error);
  return Machine(TheTriple, *TheTarget, Features);
}

Machine::Machine(const Triple &TheTriple, const Target &TheTarget,
                 StringRef Features)
    : TheTriple(TheTriple), TheTarget(&TheTarget) {
  RegisterInfo.reset(TheTarget.createMCRegInfo(TheTriple));
  AsmInfo.reset(TheTarget.createMCAsmInfo(*RegisterInfo, TheTriple, Options));
  SubtargetInfo.reset(
      TheTarget.createMCSubtargetInfo(TheTriple, /*CPU=*/"", Features));
  InstrInfo.reset(TheTarget.createMCInstrInfo());
  Context = std::make_unique<MCContext>(
      TheTriple, AsmInfo.get(), RegisterInfo.get(), SubtargetInfo.get());
  Printer.reset(TheTarget.createMCInstPrinter(
      TheTriple, /*SyntaxVariant=*/0, *AsmInfo, *InstrInfo, *RegisterInfo));
  // The printer's comments, such as a note that acquire semantics were
  // dropped, are not part of the instruction's text.
  Printer->setCommentStream(nulls());
  Emitter.reset(TheTarget.createMCCodeEmitter(*InstrInfo, *Context));
  Disassembler.reset(TheTarget.createMCDisassembler(*SubtargetInfo, *Context));
}

Assembly Machine::assemble(StringRef Text) const {
  Assembly Result{Text.str(), {}, {}};

  // Give the text a source manager that collects its diagnostics.
  SourceMgr Sources;
  Sources.setDiagHandler(
      [](const SMDiagnostic &Diag, void *Diagnostics) {
        static_cast<std::vector<Diagnostic> *>(Diagnostics)
            ->push_back({Diag.getKind(), Diag.getMessage().str()});
      },
      &Result.Diagnostics);
  Sources.AddNewSourceBuffer(MemoryBuffer::getMemBufferCopy(Text), SMLoc());

  // Parse the text with a context and parsers of its own.
  //
  // The AArch64 parser keeps a movprfx in its state for the statement after
  // it, so a parser shared between lines would let one line change the
  // verdict on the next.
  MCContext LineContext(TheTriple, AsmInfo.get(), RegisterInfo.get(),
                        SubtargetInfo.get(), &Sources, &Options);
  std::unique_ptr<MCObjectFileInfo> ObjectFileInfo(
      TheTarget->createMCObjectFileInfo(LineContext, /*PIC=*/false));
  LineContext.setObjectFileInfo(ObjectFileInfo.get());
  RecordingStreamer Streamer(LineContext);
  std::unique_ptr<MCAsmParser> Parser(
      createMCAsmParser(Sources, LineContext, Streamer, *AsmInfo));
  std::unique_ptr<MCTargetAsmParser> TargetParser(TheTarget->createMCAsmParser(
      *SubtargetInfo, *Parser, *InstrInfo, Options));
  Parser->setTargetParser(*TargetParser);
  Parser->Run(/*NoInitialTextSection=*/false);

  // Print and encode the instructions the text emitted.
  for (const MCInst &Inst : Streamer.getInstructions())
    Result.Instructions.push_back(printAndEncode(Inst));
  return Result;
}

Expected<Disassembly> Machine::disassemble(StringRef Hex) const {
  // Read the bytes.
  //
  // An odd number of digits is not a whole number of bytes, though
  // tryGetFromHex would read one with a leading zero.
  std::string Bytes;
  if (Hex.empty() || Hex.size() % 2 != 0 || !tryGetFromHex(Hex, Bytes))
    return createStringError("expected bytes in hexadecimal");

  // Decode one instruction from the start of the bytes.
  MCInst Inst;
  uint64_t Size = 0;
  MCDisassembler::DecodeStatus Status = Disassembler->getInstruction(
      Inst, Size, arrayRefFromStringRef(Bytes), /*Address=*/0, nulls());

  // Print and encode what it decoded.
  std::optional<PrintedInstruction> Decoded;
  if (Status != MCDisassembler::Fail)
    Decoded = printAndEncode(Inst);
  return Disassembly{Hex.str(), Size, Status, std::move(Decoded)};
}

PrintedInstruction Machine::printAndEncode(const MCInst &Inst) const {
  // Print the instruction, collapsing its whitespace.
  std::string Text;
  raw_string_ostream TextStream(Text);
  Printer->printInst(&Inst, /*Address=*/0, /*Annot=*/"", *SubtargetInfo,
                     TextStream);
  SmallVector<StringRef, 8> Words;
  SplitString(Text, Words);

  // Encode it, keeping the fixups its encoding waits on.
  SmallVector<char, 16> Code;
  SmallVector<MCFixup, 1> Fixups;
  Emitter->encodeInstruction(Inst, Code, Fixups, *SubtargetInfo);

  return {join(Words, " "),
          toHex(StringRef(Code.data(), Code.size()), /*LowerCase=*/true),
          Fixups.size()};
}

// Assemble each line of the input, writing a record for each.
static void assembleMain(const Machine &TheMachine, const MemoryBuffer &Input) {
  for (line_iterator Line(Input, /*SkipBlanks=*/false); !Line.is_at_eof();
       ++Line)
    outs() << json::Value(TheMachine.assemble(*Line)) << '\n';
}

// Disassemble each line of the input, writing a record for each.
static void disassembleMain(const Machine &TheMachine,
                            const MemoryBuffer &Input) {
  for (line_iterator Line(Input, /*SkipBlanks=*/false); !Line.is_at_eof();
       ++Line) {
    Expected<Disassembly> Result = TheMachine.disassemble(*Line);
    if (Result) {
      outs() << json::Value(*Result) << '\n';
    } else {
      InputError Malformed{Line->str(), toString(Result.takeError())};
      outs() << json::Value(Malformed) << '\n';
    }
  }
}

int main(int Argc, char **Argv) {
  InitLLVM X(Argc, Argv);
  ToolName = Argv[0];

  // Register the targets extasm drives.
  LLVMInitializeAArch64TargetInfo();
  LLVMInitializeAArch64TargetMC();
  LLVMInitializeAArch64AsmParser();
  LLVMInitializeAArch64Disassembler();
  LLVMInitializeBPFTargetInfo();
  LLVMInitializeBPFTargetMC();
  LLVMInitializeBPFAsmParser();
  LLVMInitializeBPFDisassembler();

  // Read the subcommand and options.
  cl::HideUnrelatedOptions(TargetCategory);
  cl::ParseCommandLineOptions(
      Argc, Argv,
      "A machine-readable interface to LLVM's assembler and disassembler\n");
  if (!Assemble && !Disassemble) {
    WithColor::error(errs(), ToolName) << "expected a subcommand\n";
    return 2;
  }

  // Set up the target and read stdin.
  ExitOnError ExitOnErr((ToolName + ": ").str());
  const Machine TheMachine = ExitOnErr(
      Machine::create(Triple(Triple::normalize(TripleName)), Features));
  std::unique_ptr<MemoryBuffer> Input =
      ExitOnErr(errorOrToExpected(MemoryBuffer::getSTDIN()));

  // Run the subcommand.
  if (Assemble)
    assembleMain(TheMachine, *Input);
  else if (Disassemble)
    disassembleMain(TheMachine, *Input);
  return 0;
}
