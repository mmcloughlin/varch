//! The layout of a BPF program's compiled code.
#![expect(
    missing_debug_implementations,
    reason = "a ghost type cannot implement Debug"
)]
use vstd::prelude::*;

use aslstd::bits::Bits;

verus! {

/// The layout of a BPF program's compiled code in memory.
pub ghost struct Layout {
    /// The address the compiled code is loaded at.
    pub base: Bits<64>,
    /// Where each instruction's compiled code starts, in words from `base`.
    ///
    /// A word is one four-byte AArch64 instruction. The entry after the last
    /// instruction's is where the code ends.
    pub starts: Seq<usize>,
}

impl Layout {
    /// Reports whether instruction `i` has an entry.
    pub open spec fn contains(self, i: int) -> bool {
        0 <= i < self.starts.len()
    }

    /// The address instruction `i`'s compiled code starts at.
    pub open spec fn address(self, i: int) -> Bits<64> {
        self.base.add_int(4 * self.starts[i] as int)
    }

    /// Reports whether instruction `i`'s compiled code spans `n` words.
    pub open spec fn inst_spans(self, i: int, n: nat) -> bool {
        &&& self.contains(i)
        &&& self.contains(i + 1)
        &&& self.starts[i + 1] == self.starts[i] + n
    }

    /// The next instruction's compiled code starts past this one's.
    pub proof fn lemma_address_next(self, i: int, n: nat)
        requires
            self.inst_spans(i, n),
        ensures
            self.address(i + 1) == self.address(i).add_int(4 * n as int),
    {
        self.base.lemma_add_int_associative(4 * self.starts[i] as int, 4 * n as int);
    }
}

#[cfg(verus_keep_ghost)]
mod spec_tests {
    use super::*;

    /// An instruction's compiled code starts four bytes on for each word before
    /// it.
    proof fn test_address(base: Bits<64>) {
        let layout = Layout { base, starts: seq![0usize, 2, 3] };
        assert(layout.inst_spans(0, 2));
        assert(layout.address(1) == base.add_int(8));
        assert(layout.address(2) == base.add_int(12));
    }

}

} // verus!
