//! Machine state as a single snapshot of bytes.
//!
//! Given a configuration of machine state slots, this module generates ASL
//! to serialize and deserialize the entire state as a single bitvector.
//! Differential testing needs both: a comparison starts each side from the
//! same random snapshot, and compares the snapshots they leave behind.

use std::fmt::Write as _;

use rand::Rng;

/// The location of a piece of machine state.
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
    /// A boolean global, serialized as one bit, `BranchTaken`.
    Boolean(&'static str),
    /// The low bits of one element of an array global, `_Z[[3]][127:0]`.
    Element { base: &'static str, index: u32 },
}

/// One named piece of machine state.
pub(super) struct Slot {
    name: String,
    // Width of the data stored in this state slot, in bits.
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

    /// The ASL syntax referring to this slot.
    fn place_asl(&self) -> String {
        match &self.place {
            Place::Global(name) | Place::Boolean(name) => (*name).to_string(),
            Place::Accessor {
                name,
                index: Some(index),
            } => format!("{name}{{{bits}}}({index})", bits = self.bits),
            Place::Accessor { name, index: None } => {
                format!("{name}{{{bits}}}()", bits = self.bits)
            }
            Place::Fields { base, fields } => format!("{base}.[{}]", fields.join(", ")),
            Place::Element { base, index } => {
                format!("{base}[[{index}]][{high}:0]", high = self.bits - 1)
            }
        }
    }

    /// The ASL serializing the slot to bits.
    fn serialize_to_bits_asl(&self) -> String {
        match &self.place {
            Place::Boolean(name) => format!("if {name} then '1' else '0'"),
            Place::Global(_)
            | Place::Accessor { .. }
            | Place::Fields { .. }
            | Place::Element { .. } => self.place_asl(),
        }
    }

    /// The ASL deserializing `bits` into the slot.
    fn deserialize_from_bits_asl(&self, bits: &str) -> String {
        let place = self.place_asl();
        match &self.place {
            Place::Boolean(_) => format!("{place} = {bits} == '1';"),
            Place::Global(_)
            | Place::Accessor { .. }
            | Place::Fields { .. }
            | Place::Element { .. } => format!("{place} = {bits};"),
        }
    }

    /// Bytes it occupies in a snapshot, rounding its width up.
    fn byte_width(&self) -> u32 {
        self.bits.div_ceil(8)
    }
}

/// Layout of machine state into a single snapshot bitvector.
pub(super) struct Layout {
    slots: Vec<Slot>,
}

impl Layout {
    pub(super) fn new(slots: Vec<Slot>) -> Layout {
        Layout { slots }
    }

    /// Bytes one snapshot holds.
    fn snapshot_bytes(&self) -> usize {
        self.slots
            .iter()
            .map(|slot| slot.byte_width() as usize)
            .sum()
    }

    /// A random snapshot of this layout.
    pub(super) fn random_snapshot(&self, rng: &mut impl Rng) -> Snapshot {
        let mut bytes = vec![0; self.snapshot_bytes()];
        rng.fill_bytes(&mut bytes);
        Snapshot(bytes)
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
                "type Snapshot of bits(8 * SnapshotBytes);\n",
            ),
            bytes = self.snapshot_bytes(),
            slots = self.slots.len()
        )
    }

    /// Table of state slot metadata.
    ///
    /// Returned metadata describes the state slot name and its slice within a
    /// snapshot.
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

    /// Reading the machine state into a snapshot, and writing one back.
    fn accessor_asl(&self) -> String {
        let mut out = String::new();
        out.push_str("accessor MachineState() <=> s : Snapshot\nbegin\n");

        // Getter forms the snapshot as a concatenation of the slots, each zero
        // extended to its byte width.
        out.push_str("    getter\n");
        let concatenated: Vec<String> = self
            .slots
            .iter()
            .rev()
            .map(|slot| {
                format!(
                    "ZeroExtend{{{bits}}}({value})",
                    bits = 8 * slot.byte_width(),
                    value = slot.serialize_to_bits_asl()
                )
            })
            .collect();
        writeln!(
            out,
            "        return\n            {};",
            concatenated.join(" ::\n            ")
        )
        .expect("writing to a string");
        out.push_str("    end;\n\n");

        // Setter reads slots as slices of the snapshot.
        out.push_str("    setter\n");
        out.push_str("        ResetMachine();\n");
        for (offset, slot) in self.placed() {
            let bits = format!(
                "s[{offset_bits} +: {bits}]",
                offset_bits = 8 * offset,
                bits = slot.bits
            );
            writeln!(out, "        {}", slot.deserialize_from_bits_asl(&bits))
                .expect("writing to a string");
        }
        out.push_str("    end;\nend;\n");
        out
    }
}

/// A machine state, captured as one snapshot.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Snapshot(Vec<u8>);

impl Snapshot {
    /// The snapshot as an ASL literal.
    pub(super) fn asl(&self) -> String {
        // ASL writes a literal most significant bit first, so the bytes run
        // in reverse to put the first at the low end.
        let mut out = String::with_capacity(8 * self.0.len() + 2);
        out.push('\'');
        for byte in self.0.iter().rev() {
            write!(out, "{byte:08b}").expect("writing to a string");
        }
        out.push('\'');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::{Layout, Place, Slot, Snapshot};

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
        assert_eq!(Snapshot(vec![1, 2]).asl(), "'0000001000000001'");
    }

    #[test]
    fn test_tiles_slots() {
        let layout = layout();
        let offsets: Vec<u32> = layout.placed().map(|(offset, _)| offset).collect();
        assert_eq!(offsets, [0, 8]);
        assert_eq!(layout.snapshot_bytes(), 9);
    }

    #[test]
    fn test_element_place() {
        let slot = Slot::new(
            "V3",
            128,
            Place::Element {
                base: "_Z",
                index: 3,
            },
        );
        assert_eq!(slot.place_asl(), "_Z[[3]][127:0]");
    }
}
