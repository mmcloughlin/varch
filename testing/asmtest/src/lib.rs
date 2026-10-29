//! Testing support for assemblers and disassemblers.

use std::iter;

use anyhow::{Result, ensure};
use isaspec::{Entry, Fixed, Module, WordWidth};
use rand::RngExt;
use rand::rngs::StdRng;
use rand_seeder::Seeder;

/// The space of words matching an encoding's fixed bits, less those its
/// fields' types exclude.
///
/// This covers the set of all words described by the register diagram of a
/// given encoding. This space is a good source of test cases for the encoding.
/// However, for some encodings this space is only an approximation, and some
/// words in it are not actually valid for the encoding. For instance, the
/// AArch64 "ADD (extended register)" encodings have a 3-bit `imm3` field which
/// must be in the range 0 to 4, while this space would cover all values 0 to 7.
#[derive(Debug, Clone)]
pub struct EncodingSpace {
    name: String,
    fixed: Fixed,
    /// The bits of the word the encoding leaves free.
    free: u64,
    /// For each field whose type excludes a pattern, the bits a word has where
    /// the field holds it: `Rt` at `11xxx`.
    exclusions: Vec<Fixed>,
}

impl EncodingSpace {
    /// The space of `width`-bit words matching `fixed`.
    pub fn new(name: impl Into<String>, fixed: Fixed, width: WordWidth) -> Result<Self> {
        let name = name.into();
        let stray = fixed.value & !fixed.mask;
        ensure!(
            stray == 0,
            "{name} sets value bits {stray:#x} outside its mask"
        );
        let outside = fixed.mask & !width.mask();
        ensure!(
            outside == 0,
            "{name} fixes bits {outside:#x} outside a {}-bit word",
            width.bits()
        );
        Ok(Self {
            name,
            fixed,
            free: width.mask() & !fixed.mask,
            exclusions: Vec::new(),
        })
    }

    /// The space of `width`-bit words matching an entry's fixed bits, less
    /// those whose fields hold a value the fields' types exclude.
    ///
    /// Bits the encoding leaves to a should-be value are free, since a decoder
    /// accepts either value there. A word whose field holds a value the field's
    /// type excludes belongs to another encoding, as `PRFM_P_ldst_regoff`'s
    /// with `Rt` at `11xxx` are `RPRFM`'s.
    pub fn from_entry(entry: &Entry, width: WordWidth) -> Result<Self> {
        let mut exclusions = Vec::new();
        for field in entry.encoding.fields() {
            if let Some(pattern) = field.excluded() {
                exclusions.push(Fixed::placed(pattern, field.lsb)?);
            }
        }
        Ok(Self {
            exclusions,
            ..Self::new(entry.name.clone(), entry.encoding.fixed()?, width)?
        })
    }

    /// The space of every encoding in a module.
    pub fn from_module(module: &Module) -> Result<Vec<Self>> {
        module
            .entries
            .iter()
            .map(|entry| Self::from_entry(entry, module.word_width))
            .collect()
    }

    /// The encoding's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Reports whether `word` matches the fixed bits, fits the width, and
    /// holds no value a field's type excludes.
    pub fn contains(&self, word: u64) -> bool {
        // Check the word fits the width.
        if word & !(self.fixed.mask | self.free) != 0 {
            return false;
        }

        // Check it has the fixed bits.
        if word & self.fixed.mask != self.fixed.value {
            return false;
        }

        // Check no field holds a value its type excludes.
        for excluded in &self.exclusions {
            if word & excluded.mask == excluded.value {
                return false;
            }
        }
        true
    }

    /// Words drawn at random from the space, uniformly and with replacement.
    ///
    /// The words depend only on the seed and the encoding's name, so one
    /// encoding's words replay alone, whichever other encodings are drawn.
    pub fn random_words(&self, seed: u64) -> impl Iterator<Item = u64> + '_ {
        let mut rng: StdRng = Seeder::from((seed, self.name.as_str())).into_rng();
        iter::repeat_with(move || self.word(rng.random())).filter(|&word| self.contains(word))
    }

    /// The word numbered `index`.
    ///
    /// The low bits of `index` fill the free bits, lowest first.
    fn word(&self, index: u64) -> u64 {
        self.fixed.value | deposit_bits(index, self.free)
    }
}

/// Place the low bits of `value` at the set bits of `mask`, lowest first.
///
/// Bits of `value` past the number set in `mask` are dropped.  Equivalent to
/// the standard library [`u64::deposit_bits`] method, which is unstable.
fn deposit_bits(value: u64, mask: u64) -> u64 {
    let mut deposited = 0;
    let mut remaining = mask;
    let mut value = value;
    while remaining != 0 {
        let lowest = remaining.isolate_lowest_one();
        if value & 1 == 1 {
            deposited |= lowest;
        }
        value >>= 1;
        remaining ^= lowest;
    }
    deposited
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 32-bit encoding fixing the top byte and bit 15.
    fn space(name: &str) -> EncodingSpace {
        let fixed = Fixed {
            mask: 0xff00_8000,
            value: 0x1200_8000,
        };
        EncodingSpace::new(name, fixed, WordWidth::new(32).unwrap()).unwrap()
    }

    #[test]
    fn test_deposit_bits() {
        // The examples `u64::deposit_bits` documents.
        assert_eq!(deposit_bits(0b1010_1101, 0b0101_0101), 0b0101_0001);
        assert_eq!(deposit_bits(0b1010_1101, 0xF0), 0b1101_0000);

        assert_eq!(deposit_bits(u64::MAX, 0), 0);
        assert_eq!(
            deposit_bits(0x0123_4567_89ab_cdef, u64::MAX),
            0x0123_4567_89ab_cdef
        );
    }

    #[test]
    fn test_contains() {
        let space = space("a");
        assert!(space.contains(0x1200_8000));
        assert!(space.contains(0x12ab_cdef));
        assert!(!space.contains(0x1300_8000));
        assert!(!space.contains(0x1200_0000));
        assert!(!space.contains(0x1_1200_8000));
    }

    #[test]
    fn test_omits_excluded_values() {
        // A field at bits 1 and 0 that excludes `11`.
        let space = EncodingSpace {
            exclusions: vec![Fixed {
                mask: 0b11,
                value: 0b11,
            }],
            ..space("a")
        };
        assert!(space.contains(0x1200_8002));
        assert!(!space.contains(0x1200_8003));
        assert!(
            space
                .random_words(1)
                .take(64)
                .all(|word| word & 0b11 != 0b11)
        );
    }

    #[test]
    fn test_rejects_fixed_bits_past_width() {
        let fixed = Fixed {
            mask: 0xff00_8000,
            value: 0x1200_8000,
        };
        assert!(EncodingSpace::new("a", fixed, WordWidth::new(16).unwrap()).is_err());
    }

    #[test]
    fn test_rejects_value_outside_mask() {
        let fixed = Fixed {
            mask: 0xff00_0000,
            value: 0x1200_0001,
        };
        assert!(EncodingSpace::new("a", fixed, WordWidth::new(32).unwrap()).is_err());
    }

    #[test]
    fn test_random_words_cover_free_bits() {
        let space = space("a");
        let words: Vec<u64> = space.random_words(1).take(64).collect();
        assert!(words.iter().all(|&word| space.contains(word)));

        // Every free bit is set in some word and clear in another.
        let set = words.iter().fold(0, |bits, &word| bits | word);
        let clear = words.iter().fold(0, |bits, &word| bits | !word);
        assert_eq!(set & space.free, space.free);
        assert_eq!(clear & space.free, space.free);
    }

    #[test]
    fn test_random_words_replay() {
        let (a, b) = (space("a"), space("b"));
        assert!(a.random_words(1).take(16).eq(a.random_words(1).take(16)));
        assert!(a.random_words(1).take(16).ne(b.random_words(1).take(16)));
    }
}
