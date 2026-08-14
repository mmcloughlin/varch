//! Machine state as a single snapshot of bytes.
//!
//! A caller names the state to cover as a table of slots. From that table
//! we generate the ASL that installs a snapshot, captures one back, and
//! names a slot in a verdict.

use std::fmt::Write as _;

use rand::rngs::StdRng;
use rand::{Rng as _, SeedableRng as _};

/// Where a piece of machine state lives.
///
/// ASL spells a read and a write of storage the same way, so one of these
/// serves both directions.
pub(super) enum Place {
    /// Global storage, `_PC`.
    Global(&'static str),
    /// An accessor taking its width as a parameter, `X{64}(3)`.
    Accessor {
        name: &'static str,
        index: Option<u32>,
    },
    /// Named fields of a register, `PSTATE.[N, Z, C, V]`.
    Fields {
        base: &'static str,
        fields: &'static [&'static str],
    },
}

/// One piece of machine state, as a verdict names it.
pub(super) struct Slot {
    name: String,
    /// Width of what it holds, which may be narrower than the bytes it
    /// occupies.
    bits: u32,
    place: Place,
}

impl Slot {
    pub(super) fn new(name: impl Into<String>, bits: u32, place: Place) -> Slot {
        Slot {
            name: name.into(),
            bits,
            place,
        }
    }

    /// The ASL naming its storage.
    fn place_asl(&self) -> String {
        match &self.place {
            Place::Global(name) => (*name).to_string(),
            Place::Accessor {
                name,
                index: Some(index),
            } => format!("{name}{{{}}}({index})", self.bits),
            Place::Accessor { name, index: None } => format!("{name}{{{}}}()", self.bits),
            Place::Fields { base, fields } => format!("{base}.[{}]", fields.join(", ")),
        }
    }

    /// Bytes it occupies in a snapshot, rounding its width up.
    fn byte_width(&self) -> u32 {
        self.bits.div_ceil(8)
    }
}

/// The state a comparison covers, and where each piece of it sits.
///
/// Slots tile a snapshot in the order they are given, so where each sits
/// follows from the ones before it.
pub(super) struct Layout {
    slots: Vec<Slot>,
}

impl Layout {
    pub(super) fn new(slots: Vec<Slot>) -> Layout {
        Layout { slots }
    }

    /// Bytes one snapshot holds.
    pub(super) fn snapshot_bytes(&self) -> usize {
        self.slots
            .iter()
            .map(|slot| slot.byte_width() as usize)
            .sum()
    }

    /// Each slot with the offset it starts at.
    fn placed(&self) -> impl Iterator<Item = (u32, &Slot)> {
        self.slots.iter().scan(0, |offset, slot| {
            let start = *offset;
            *offset += slot.byte_width();
            Some((start, slot))
        })
    }

    /// The declarations describing this state and moving it.
    pub(super) fn declarations_asl(&self) -> String {
        [self.constants_asl(), self.table_asl(), self.accessor_asl()].join("\n")
    }

    fn constants_asl(&self) -> String {
        format!(
            concat!(
                "// The state a comparison starts from and compares.\n",
                "constant SnapshotBytes : integer{{}} = {bytes};\n",
                "constant SlotCount : integer = {slots};\n",
                "\n",
                "type Snapshot of array[[SnapshotBytes]] of bits(8);\n",
            ),
            bytes = self.snapshot_bytes(),
            slots = self.slots.len()
        )
    }

    /// Where each slot sits and what a verdict calls it.
    fn table_asl(&self) -> String {
        let mut out = String::from("func SlotAt(k : integer) => SlotInfo\nbegin\n    case k of\n");
        for (index, (offset, slot)) in self.placed().enumerate() {
            writeln!(
                out,
                concat!(
                    "        when {index} => return SlotInfo{{",
                    "offset = {offset}, length = {length}, name = \"{name}\"}};",
                ),
                index = index,
                offset = offset,
                length = slot.byte_width(),
                name = slot.name
            )
            .expect("writing to a string");
        }
        // Every caller walks the slots, so no other index reaches here.
        out.push_str("        otherwise => unreachable;\n    end;\nend;\n");
        out
    }

    /// Reading the machine into a snapshot, and writing one back.
    ///
    /// A slot narrower than the bytes it occupies is zero extended on the
    /// way out and truncated on the way in, so installing a snapshot drops
    /// its spare bits. Both sides of a comparison drop the same ones.
    fn accessor_asl(&self) -> String {
        let mut out = String::from("accessor MachineState() <=> s : Snapshot\nbegin\n    getter\n");
        out.push_str("        var out : Snapshot;\n");
        // Concatenation writes the first slot at the low end last, so the
        // slots run in reverse.
        let concatenated: Vec<String> = self
            .slots
            .iter()
            .rev()
            .map(|slot| {
                format!(
                    "ZeroExtend{{{}}}({})",
                    8 * slot.byte_width(),
                    slot.place_asl()
                )
            })
            .collect();
        writeln!(
            out,
            concat!(
                "        let all : bits({bits}) =\n",
                "            {concatenated};\n",
                "        for j = 0 to SnapshotBytes - 1 do out[[j]] = all[8 * j +: 8]; end;",
            ),
            bits = 8 * self.snapshot_bytes(),
            concatenated = concatenated.join(" ::\n            ")
        )
        .expect("writing to a string");
        out.push_str("        return out;\n    end;\n\n    setter\n");
        out.push_str("        ResetMachine();\n");
        for (offset, slot) in self.placed() {
            let bits = 8 * slot.byte_width();
            let value = format!("ValueAt{{{bits}}}(s, {offset})");
            let narrowed = if slot.bits == bits {
                value
            } else {
                format!("{value}[0 +: {}]", slot.bits)
            };
            writeln!(out, "        {} = {narrowed};", slot.place_asl())
                .expect("writing to a string");
        }
        out.push_str("    end;\nend;\n");
        out
    }
}

/// The bytes a run draws its machine states from.
pub(super) struct Randomness {
    bytes: Vec<u8>,
    /// Distance between the offsets of consecutive states.
    stride: usize,
}

impl Randomness {
    /// How many machine states a run draws from.
    ///
    /// A fixed count rather than one per comparison, so that which state a
    /// comparison runs from does not depend on the suite it was given in.
    pub(super) const STATES: u64 = 1024;

    /// Draws enough randomness for every state.
    ///
    /// Sized so that no two states share a byte, and rounded up to a power
    /// of two.
    pub(super) fn new(layout: &Layout, seed: u64) -> Randomness {
        // A snapshot's width rounded up to odd, so that consecutive states
        // are disjoint and the stride is coprime with a power of two.
        let stride = layout.snapshot_bytes() | 1;
        let mut bytes = vec![0; (stride * Self::states()).next_power_of_two()];
        StdRng::seed_from_u64(seed).fill(&mut bytes[..]);
        Randomness { bytes, stride }
    }

    /// Where the state a key draws reads its bytes from.
    pub(super) fn offset(&self, key: u64) -> usize {
        let state = usize::try_from(key % Self::STATES).expect("a remainder below the count");
        state * self.stride % self.bytes.len()
    }

    fn states() -> usize {
        usize::try_from(Self::STATES).expect("a state count that fits an index")
    }

    /// The bytes, and how a snapshot is drawn from them.
    ///
    /// ASL has no array literal, so the bytes are one bitvector constant.
    pub(super) fn declarations_asl(&self) -> String {
        format!(
            concat!(
                "constant RandomBytes : integer = {bytes};\n",
                "constant RandomBits : bits({bits}) = '{literal}';\n",
                "\n",
                "func SnapshotAt(off : integer) => Snapshot\n",
                "begin\n",
                "    var s : Snapshot;\n",
                "    for j = 0 to SnapshotBytes - 1 do\n",
                "        s[[j]] = RandomBits[8 * ((off + j) MOD RandomBytes) +: 8];\n",
                "    end;\n",
                "    return s;\n",
                "end;\n",
            ),
            bytes = self.bytes.len(),
            bits = 8 * self.bytes.len(),
            literal = packed(&self.bytes)
        )
    }
}

/// Bytes packed into one bitvector literal, the first at its low end.
///
/// ASL writes a literal most significant bit first, so the byte a slice at
/// `8 * k` reads is the one written `k` places from the right.
fn packed(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(8 * bytes.len());
    for byte in bytes.iter().rev() {
        write!(out, "{byte:08b}").expect("writing to a string");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Layout, Place, Randomness, Slot, packed};

    fn layout() -> Layout {
        Layout::new(vec![
            Slot::new(
                "X0",
                64,
                Place::Accessor {
                    name: "X",
                    index: Some(0),
                },
            ),
            Slot::new(
                "NZCV",
                4,
                Place::Fields {
                    base: "PSTATE",
                    fields: &["N", "Z", "C", "V"],
                },
            ),
        ])
    }

    #[test]
    fn test_packs_first_byte_low() {
        assert_eq!(packed(&[1, 2]), "0000001000000001");
    }

    #[test]
    fn test_slots_tile_the_snapshot() {
        let layout = layout();
        let offsets: Vec<u32> = layout.placed().map(|(offset, _)| offset).collect();
        assert_eq!(offsets, [0, 8]);
        assert_eq!(layout.snapshot_bytes(), 9);
    }

    /// Every state fits in the buffer without reusing a byte.
    #[test]
    fn test_randomness_holds_every_state() {
        let layout = layout();
        let randomness = Randomness::new(&layout, 1);
        assert!(randomness.stride >= layout.snapshot_bytes());
        assert!(randomness.bytes.len() >= Randomness::states() * randomness.stride);
        assert!(randomness.bytes.len().is_power_of_two());
    }

    /// Distinct states start at distinct offsets, a stride apart.
    #[test]
    fn test_states_do_not_overlap() {
        let randomness = Randomness::new(&layout(), 1);
        let offsets: std::collections::HashSet<usize> = (0..Randomness::STATES)
            .map(|state| randomness.offset(state))
            .collect();
        assert_eq!(offsets.len(), Randomness::states());
    }

    /// A key beyond the states available wraps onto one of them.
    #[test]
    fn test_keys_wrap_onto_a_state() {
        let randomness = Randomness::new(&layout(), 1);
        assert_eq!(
            randomness.offset(Randomness::STATES + 3),
            randomness.offset(3)
        );
    }

    #[test]
    fn test_seed_decides_the_bytes() {
        let layout = layout();
        assert_eq!(
            Randomness::new(&layout, 7).bytes,
            Randomness::new(&layout, 7).bytes
        );
        assert_ne!(
            Randomness::new(&layout, 7).bytes,
            Randomness::new(&layout, 8).bytes
        );
    }
}
