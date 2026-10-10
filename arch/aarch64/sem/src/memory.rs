//! The machine's memory representation.
use vstd::prelude::*;

verus! {

#[cfg(verus_keep_ghost)]
use aslstd::bits::Bits;
#[cfg(verus_keep_ghost)]
use vstd::arithmetic::power2::{lemma2_to64, lemma_pow2_adds, pow2};

/// Reports whether `w` is a valid memory access width.
#[verifier::inline]
pub open spec fn is_access_width(w: u64) -> bool {
    w == 8 || w == 16 || w == 32 || w == 64 || w == 128 || w == 256
}

/// Representation of machine memory.
///
/// Implements the state that Arm's `Mem` accessor reads and writes. The
/// representation is simplified to a single-threaded view of a 64-bit address
/// space. Address translation, memory protection, and faults are not modeled.
/// Multi-byte values are stored little-endian.
pub ghost struct Memory {
    #[cfg(verus_keep_ghost)]
    bytes: spec_fn(Bits<64>) -> u8,
}

impl Memory {
    /// Read the byte at `address`.
    spec fn read_byte(self, address: Bits<64>) -> u8 {
        (self.bytes)(address)
    }

    /// Write byte `b` at `address`.
    spec fn write_byte(self, address: Bits<64>, b: u8) -> Memory {
        Memory {
            bytes: |a: Bits<64>|
                if a == address {
                    b
                } else {
                    (self.bytes)(a)
                },
        }
    }

    /// Read the `n` bytes at `address` as a little-endian value.
    spec fn read_le_bytes(self, address: Bits<64>, n: nat) -> nat
        decreases n,
    {
        if n == 0 {
            0
        } else {
            self.read_byte(address) as nat + 256 * self.read_le_bytes(
                address.add_int(1),
                (n - 1) as nat,
            )
        }
    }

    /// Write `v` to the `n` bytes at `address` as a little-endian value.
    spec fn write_le_bytes(self, address: Bits<64>, n: nat, v: nat) -> Memory
        decreases n,
    {
        if n == 0 {
            self
        } else {
            self.write_byte(address, (v % 256) as u8).write_le_bytes(
                address.add_int(1),
                (n - 1) as nat,
                v / 256,
            )
        }
    }

    /// Read `W` bits at `address` (`Mem{W}`).
    pub closed spec fn read<const W: u64>(self, address: Bits<64>) -> Bits<W>
        recommends
            is_access_width(W),
            address.wf(),
    {
        Bits::new(self.read_le_bytes(address, (W / 8) as nat))
    }

    /// Write `W` bits at `address` (`Mem{W} = v`).
    pub closed spec fn write<const W: u64>(self, address: Bits<64>, v: Bits<W>) -> Memory
        recommends
            is_access_width(W),
            address.wf(),
            v.wf(),
    {
        self.write_le_bytes(address, (W / 8) as nat, v.uint())
    }

    /// A read is well formed.
    pub proof fn lemma_read_wf<const W: u64>(self, address: Bits<64>)
        requires
            is_access_width(W),
        ensures
            self.read::<W>(address).wf(),
    {
        self.lemma_read_le_bytes_bound(address, (W / 8) as nat);
    }

    /// The `n` bytes at `address` hold a value of `n` bytes.
    proof fn lemma_read_le_bytes_bound(self, address: Bits<64>, n: nat)
        ensures
            self.read_le_bytes(address, n) < pow2(8 * n),
        decreases n,
    {
        lemma2_to64();
        if n > 0 {
            self.lemma_read_le_bytes_bound(address.add_int(1), (n - 1) as nat);
            lemma_pow2_adds(8, (8 * (n - 1)) as nat);
            assert(8 + 8 * (n - 1) == 8 * n);
        }
    }
}

/// The details of a memory access (`AccessDescriptor`).
///
/// Arm's descriptor holds "Memory access or translation invocation details that
/// steer architectural behavior". The descriptor's fields are not read in our
/// target profile. The memory representation [`Memory`] does not depend on it.
/// This stub type is still required to conform to the `Mem` accessor API.
pub ghost struct AccessDescriptor;

#[cfg(verus_keep_ghost)]
mod spec_tests {
    use super::*;

    /// A multi-byte value is stored little-endian.
    proof fn test_byte_order(m: Memory) {
        lemma2_to64();
        reveal_with_fuel(Memory::read_le_bytes, 5);
        reveal_with_fuel(Memory::write_le_bytes, 5);
        let a = Bits::<64>::new(0x1000);
        let w = m.write::<32>(a, Bits::<32>::new(0x0102_0304));
        assert(w.read::<8>(a).uint() == 0x04);
        assert(w.read::<8>(Bits::<64>::new(0x1003)).uint() == 0x01);
        assert(w.read::<16>(Bits::<64>::new(0x1001)).uint() == 0x0203);
    }

    /// A write followed by a read returns the written value.
    proof fn test_read_after_write(m: Memory) {
        lemma2_to64();
        reveal_with_fuel(Memory::read_le_bytes, 5);
        reveal_with_fuel(Memory::write_le_bytes, 5);
        let a = Bits::<64>::new(0x1000);
        let v = Bits::<32>::new(0x0102_0304);
        assert(m.write::<32>(a, v).read::<32>(a) == v);
    }

}

} // verus!
