//! Differential tests against LLVM's assembler and disassembler.
//!
//! We compare against LLVM's MC layer via the [`extasm::llvm::Llvm`] interface.
//! Words are sampled at random from the register diagrams of every encoding the
//! assembler covers, as taken from its [ISA specification](`isaspec::Module`).
//!
//! For every sampled word, we decode the word into an instruction and print its
//! assembly. We check for consistency with LLVM's assembler and disassembler.
//! Due to feature gaps and deliberate design choices, we also tolerate known
//! differences and do not treat them as failures.

use std::collections::BTreeSet;
use std::fmt;
use std::path::PathBuf;

use aarch64_asm::Inst;
use aarch64_asm::types::{
    And32LogImm, And64LogImm, Ands32sLogImm, Ands64sLogImm, Eor32LogImm, Eor64LogImm,
    LogicalImmediate32, LogicalImmediate64, Orr32LogImm, Orr64LogImm, PrefetchOpIr, PrfmPLdstPos,
};
use anyhow::{Context, Result, ensure};
use asmtest::EncodingSpace;
use extasm::llvm::{Instruction, Llvm};
use extasm::{Assembler, AssemblyText, Disassembler, MachineCode, Rejected, Response, Target};
use isaspec::Module;
use isaspec::store::Store;
use itertools::zip_eq;
use strum::{Display, VariantArray};

/// Number of words sampled from each encoding.
const WORDS_PER_ENCODING: usize = 1024;

/// A sampled word and the decoding results from our assembler.
#[derive(Debug)]
struct Decoding {
    /// The encoding the word was sampled from.
    encoding: String,
    word: u32,
    inst: Option<Inst>,
    /// The word we encode the instruction to.
    reencoded: Option<u32>,
    /// Our assembly text for the instruction.
    text: Option<String>,
}

impl Decoding {
    /// Decode a word sampled from an encoding.
    fn new(encoding: &str, word: u32) -> Self {
        let inst = Inst::decode(word);
        let (reencoded, text) = match inst {
            Some(inst) => (
                inst.encode(),
                inst.symbols().map(|symbols| symbols.to_string()),
            ),
            None => (None, None),
        };
        Self {
            encoding: encoding.to_string(),
            word,
            inst,
            reencoded,
            text,
        }
    }

    /// Reports whether LLVM accepted an input as the word we encode the
    /// instruction to.
    fn agrees_with(&self, response: &Response<Instruction>) -> bool {
        match response {
            Response::Accepted(accepted) => match self.reencoded {
                Some(reencoded) => accepted.value.machine_code() == reencoded.to_le_bytes(),
                None => false,
            },
            Response::Rejected(_) => false,
        }
    }
}

impl fmt::Display for Decoding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.inst.is_none() {
            return write!(f, "none");
        }
        match self.reencoded {
            Some(reencoded) => write!(f, "{reencoded:08x}")?,
            None => write!(f, "none")?,
        }
        match &self.text {
            Some(text) => write!(f, " {text:?}"),
            None => write!(f, " none"),
        }
    }
}

/// One sampled word and the results from both our assembler and LLVM.
#[derive(Debug)]
struct Case {
    decoding: Decoding,
    /// LLVM's response to our text where we print one.
    assembly: Option<Response<Instruction>>,
    /// LLVM's response to the word.
    disassembly: Response<Instruction>,
}

impl Case {
    /// The known difference the case falls in, if any.
    fn known_difference(&self) -> Option<KnownDifference> {
        // Classify by our instruction.
        if let Some(inst) = self.decoding.inst
            && let Some(difference) = KnownDifference::from_instruction(inst)
        {
            return Some(difference);
        }

        // Otherwise, by LLVM's rejection reasons.
        match &self.assembly {
            Some(Response::Rejected(rejected)) => KnownDifference::from_rejection(rejected),
            Some(Response::Accepted(_)) | None => None,
        }
    }

    /// The known difference that explains a failing check.
    fn explaining_difference(&self, check: Check) -> Option<KnownDifference> {
        let difference = self.known_difference()?;
        if difference.failed_checks().contains(&check) {
            Some(difference)
        } else {
            None
        }
    }
}

impl fmt::Display for Case {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let decoding = &self.decoding;
        let assembly = match &self.assembly {
            Some(assembly) => describe_response(assembly),
            None => "none".to_string(),
        };
        write!(f, "{} {:08x}", decoding.encoding, decoding.word)?;
        for (label, value) in [
            ("decoded:", decoding.to_string()),
            ("llvm asm:", assembly),
            ("llvm disasm:", describe_response(&self.disassembly)),
        ] {
            write!(f, "\n  {label:<12} {value}")?;
        }
        Ok(())
    }
}

/// A one-line description of LLVM's response.
fn describe_response(response: &Response<Instruction>) -> String {
    match response {
        Response::Accepted(accepted) => {
            let code = accepted.value.machine_code();
            let word = match <[u8; 4]>::try_from(code) {
                Ok(bytes) => format!("{:08x}", u32::from_le_bytes(bytes)),
                Err(_) => format!("{code:02x?}"),
            };
            let text = accepted.value.assembly_text();
            if accepted.warnings.is_empty() {
                format!("{word} {text:?}")
            } else {
                format!("{word} {text:?} warnings: {}", accepted.warnings.join("; "))
            }
        }
        Response::Rejected(rejected) => rejected.to_string(),
    }
}

/// A property checked between our assembler and LLVM.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Display, VariantArray)]
#[strum(serialize_all = "lowercase")]
enum Check {
    /// LLVM assembles our assembly text to our encoding.
    Assembles,
    /// LLVM decodes the word and re-encodes it to our encoding.
    Disassembles,
    /// When our assembler rejects the word, LLVM also does.
    Rejects,
}

impl Check {
    /// The result of the check on a case.
    fn status(self, case: &Case) -> Status {
        let decoding = &case.decoding;
        match self {
            Check::Assembles => {
                if decoding.inst.is_none() {
                    return Status::NotApplicable;
                }
                match &case.assembly {
                    Some(assembly) => Status::from(decoding.agrees_with(assembly)),
                    None => Status::Fail,
                }
            }
            Check::Disassembles => {
                if decoding.inst.is_none() {
                    return Status::NotApplicable;
                }
                Status::from(decoding.agrees_with(&case.disassembly))
            }
            Check::Rejects => {
                if decoding.inst.is_some() {
                    return Status::NotApplicable;
                }
                match case.disassembly {
                    Response::Accepted(_) => Status::Fail,
                    Response::Rejected(_) => Status::Pass,
                }
            }
        }
    }
}

/// The result of a check on a case.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    /// The check holds.
    Pass,
    /// The check does not hold.
    Fail,
    /// The check does not apply to the case.
    NotApplicable,
}

impl From<bool> for Status {
    fn from(holds: bool) -> Self {
        if holds { Status::Pass } else { Status::Fail }
    }
}

/// A known way we and LLVM differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, VariantArray)]
enum KnownDifference {
    /// A logical immediate with no value is UNDEFINED. We decode it but should
    /// not.
    UndefinedLogicalImmediate,
    /// LLVM encodes a logical immediate's value as its canonical triple. We
    /// keep the triple we decoded.
    RedundantLogicalImmediate,
    /// LLVM 22 has no name for the `ir` prefetch operation.
    UnnamedPrefetch,
    /// LLVM does not assemble some text whose registers overlap where the
    /// architecture leaves the result constrained unpredictable. It assembles
    /// the rest.
    UnpredictableOverlap,
}

impl KnownDifference {
    /// The known difference an instruction falls in, if any.
    fn from_instruction(inst: Inst) -> Option<Self> {
        match inst {
            // A 64-bit logical immediate is UNDEFINED with no value, and
            // redundant where its value has another canonical encoding.
            Inst::And64LogImm(And64LogImm { imm, .. })
            | Inst::Ands64sLogImm(Ands64sLogImm { imm, .. })
            | Inst::Eor64LogImm(Eor64LogImm { imm, .. })
            | Inst::Orr64LogImm(Orr64LogImm { imm, .. }) => match imm.value() {
                None => Some(KnownDifference::UndefinedLogicalImmediate),
                Some(value) => {
                    if LogicalImmediate64::from_u64(value) == Some(imm) {
                        None
                    } else {
                        Some(KnownDifference::RedundantLogicalImmediate)
                    }
                }
            },

            // The 32-bit forms, likewise.
            Inst::And32LogImm(And32LogImm { imm, .. })
            | Inst::Ands32sLogImm(Ands32sLogImm { imm, .. })
            | Inst::Eor32LogImm(Eor32LogImm { imm, .. })
            | Inst::Orr32LogImm(Orr32LogImm { imm, .. }) => match imm.value() {
                None => Some(KnownDifference::UndefinedLogicalImmediate),
                Some(value) => {
                    if LogicalImmediate32::from_u32(value) == Some(imm) {
                        None
                    } else {
                        Some(KnownDifference::RedundantLogicalImmediate)
                    }
                }
            },

            // The prefetch operation name LLVM 22 doesn't support.
            Inst::PrfmPLdstPos(PrfmPLdstPos {
                prfop: PrefetchOpIr::Ir,
                ..
            }) => Some(KnownDifference::UnnamedPrefetch),

            // Every other instruction should pass all checks.
            _ => None,
        }
    }

    /// The known difference behind a rejection.
    ///
    /// Multiple rejection reasons must all match the same known difference.
    fn from_rejection(rejected: &Rejected) -> Option<Self> {
        let (first, rest) = rejected.reasons.split_first()?;
        let difference = Self::from_reason(first)?;
        for reason in rest {
            if Self::from_reason(reason) != Some(difference) {
                return None;
            }
        }
        Some(difference)
    }

    /// The known difference behind one of LLVM's rejection reasons.
    fn from_reason(reason: &str) -> Option<Self> {
        // To keep tolerated differences deliberate and explicit, we match full
        // reasons exactly.
        match reason {
            // `Unpredictable_LDPOVERLAP`: a pair load into one register.
            "unpredictable LDP instruction, Rt2==Rt"
            // `Unpredictable_WBOVERLAP`: a writeback base that is also a data
            // register.
            | "unpredictable LDP instruction, writeback base is also a destination"
            | "unpredictable LDR instruction, writeback base is also a source"
            | "unpredictable STP instruction, writeback base is also a source"
            | "unpredictable STR instruction, writeback base is also a source"
            // `Unpredictable_DATAOVERLAP` and `Unpredictable_BASEOVERLAP`: an
            // exclusive store whose status register is also its data or its
            // base.
            | "unpredictable STXP instruction, status is also a source"
            | "unpredictable STXR instruction, status is also a source" => {
                Some(KnownDifference::UnpredictableOverlap)
            }
            _ => None,
        }
    }

    /// The checks that are expected to fail under this known difference.
    fn failed_checks(self) -> &'static [Check] {
        match self {
            // We print no text for it and LLVM does not decode it.
            KnownDifference::UndefinedLogicalImmediate => &[Check::Assembles, Check::Disassembles],
            KnownDifference::RedundantLogicalImmediate
            | KnownDifference::UnnamedPrefetch
            | KnownDifference::UnpredictableOverlap => &[Check::Assembles],
        }
    }
}

#[test]
fn test_diff_llvm() -> Result<()> {
    /// Maximum number of failures printed.
    const MAX_PRINTED_FAILURES: usize = 50;

    let seed = testutil::seed()?;

    // Check every case. Print each failure and record each known difference seen.
    let mut failures = 0;
    let mut seen_differences = BTreeSet::new();
    for case in run_llvm(decode_random_words(seed)?)? {
        for &check in Check::VARIANTS {
            if check.status(&case) != Status::Fail {
                continue;
            }
            if let Some(difference) = case.explaining_difference(check) {
                seen_differences.insert(difference);
                continue;
            }
            if failures < MAX_PRINTED_FAILURES {
                println!("{check} {case}");
            }
            failures += 1;
        }
    }

    // Fail on any failure.
    ensure!(
        failures == 0,
        "seed {seed}: {failures} failures ({} printed)",
        failures.min(MAX_PRINTED_FAILURES)
    );

    // Fail on any known difference not seen.
    let unseen_differences: Vec<KnownDifference> = KnownDifference::VARIANTS
        .iter()
        .copied()
        .filter(|difference| !seen_differences.contains(difference))
        .collect();
    ensure!(
        unseen_differences.is_empty(),
        "seed {seed}: unseen known differences {unseen_differences:?}"
    );
    Ok(())
}

/// Some sampled word of every encoding decodes and encodes back into the
/// encoding.
#[test]
fn test_decodes_every_encoding() -> Result<()> {
    let seed = testutil::seed()?;
    let mut missing = Vec::new();
    for space in EncodingSpace::from_module(&aarch64_module()?)? {
        let mut found = false;
        for word in space.random_words(seed).take(WORDS_PER_ENCODING) {
            let Some(inst) = Inst::decode(u32::try_from(word)?) else {
                continue;
            };
            let Some(reencoded) = inst.encode() else {
                continue;
            };
            if space.contains(reencoded.into()) {
                found = true;
                break;
            }
        }
        if !found {
            missing.push(space.name().to_string());
        }
    }
    ensure!(
        missing.is_empty(),
        "seed {seed}: no sampled word decodes into {missing:?}"
    );
    Ok(())
}

/// The specification of every encoding the assembler covers.
fn aarch64_module() -> Result<Module> {
    Store::new(path_from_env("BIASM_AARCH64_SPEC_DIR")?).module()
}

/// Sample words at random from every encoding and decode each.
fn decode_random_words(seed: u64) -> Result<Vec<Decoding>> {
    let mut decodings = Vec::new();
    for space in EncodingSpace::from_module(&aarch64_module()?)? {
        for word in space.random_words(seed).take(WORDS_PER_ENCODING) {
            decodings.push(Decoding::new(space.name(), u32::try_from(word)?));
        }
    }
    Ok(decodings)
}

/// Put every word and every text we print to LLVM in one batch each way.
fn run_llvm(decodings: Vec<Decoding>) -> Result<Vec<Case>> {
    let llvm = Llvm::new(path_from_env("BIASM_EXTASM_LLVM_PATH")?, Target::Aarch64);

    // Disassemble every word.
    let disassemblies =
        llvm.disassembly_responses(decodings.iter().map(|decoding| decoding.word.to_le_bytes()))?;
    let mut cases: Vec<Case> = zip_eq(decodings, disassemblies)
        .map(|(decoding, disassembly)| Case {
            decoding,
            assembly: None,
            disassembly,
        })
        .collect();

    // Assemble every text we print and pair each response with its case.
    let printed: Vec<&mut Case> = cases
        .iter_mut()
        .filter(|case| case.decoding.text.is_some())
        .collect();
    let assemblies = llvm.assembly_responses(
        printed
            .iter()
            .filter_map(|case| case.decoding.text.as_deref()),
    )?;
    for (case, assembly) in zip_eq(printed, assemblies) {
        case.assembly = Some(assembly);
    }
    Ok(cases)
}

/// The path set in an environment variable.
fn path_from_env(variable: &str) -> Result<PathBuf> {
    let path = std::env::var_os(variable)
        .with_context(|| format!("{variable} is not set; run the build pipeline"))?;
    Ok(path.into())
}
