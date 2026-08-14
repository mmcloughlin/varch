//! Machine state as a single snapshot of bytes.
//!
//! A caller names the state to cover as a table of slots. From that table
//! we generate the ASL that installs a snapshot, captures one back, and
//! names a slot in a verdict.

use std::fmt::Write as _;

use rand::Rng as _;
use rand::rngs::StdRng;
use rand_seeder::Seeder;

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

    /// The bytes a comparison starts from, drawn for it alone.
    ///
    /// Its label is what decides them, so a comparison draws the same state
    /// whatever it was batched with, and a disagreement reproduces from a
    /// suite holding only itself.
    pub(super) fn snapshot_literal(&self, seed: u64, label: &str) -> String {
        let mut rng: StdRng = Seeder::from((seed, label)).into_rng();
        let mut bytes = vec![0; self.snapshot_bytes()];
        rng.fill(&mut bytes[..]);
        packed(&bytes)
    }

    fn constants_asl(&self) -> String {
        format!(
            concat!(
                "// The state a comparison starts from and compares.\n",
                "constant SnapshotBytes : integer{{}} = {bytes};\n",
                "constant SlotCount : integer = {slots};\n",
                "\n",
                "type Snapshot of bits(8 * SnapshotBytes);\n",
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
    /// way out and read back at its own width, so installing a snapshot
    /// drops its spare bits. Both sides of a comparison drop the same ones.
    fn accessor_asl(&self) -> String {
        let mut out = String::from("accessor MachineState() <=> s : Snapshot\nbegin\n    getter\n");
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
            "        return\n            {};",
            concatenated.join(" ::\n            ")
        )
        .expect("writing to a string");
        out.push_str("    end;\n\n    setter\n");
        out.push_str("        ResetMachine();\n");
        for (offset, slot) in self.placed() {
            writeln!(
                out,
                "        {} = s[{} +: {}];",
                slot.place_asl(),
                8 * offset,
                slot.bits
            )
            .expect("writing to a string");
        }
        out.push_str("    end;\nend;\n");
        out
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
    use super::{Layout, Place, Slot, packed};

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

    /// The seed and the label together decide a comparison's state, so
    /// either one alone reproduces it and neither alone shares it.
    #[test]
    fn test_seed_and_label_decide_the_snapshot() {
        let layout = layout();
        assert_eq!(
            layout.snapshot_literal(7, "one"),
            layout.snapshot_literal(7, "one")
        );
        assert_ne!(
            layout.snapshot_literal(7, "one"),
            layout.snapshot_literal(7, "two")
        );
        assert_ne!(
            layout.snapshot_literal(7, "one"),
            layout.snapshot_literal(8, "one")
        );
    }
}
