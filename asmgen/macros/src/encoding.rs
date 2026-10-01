//! Encoding and decoding over the whole instruction set.

/// Define the `encoding` module from the instruction table.
#[doc(hidden)]
#[macro_export]
macro_rules! encoding_module {
    () => {
        /// Encoding and decoding over the whole instruction set.
        pub mod encoding {
            use crate::Uint;
            use crate::decode::unpack;
            #[cfg(verus_keep_ghost)]
            use crate::decode::{lemma_unpacks_to, spec_unpack};
            use crate::generated::types;
            use $crate::__private::{
                bidir::{
                    LandsLeft, LandsRight, Mapping, RoundTripLeft, RoundTripRight, SpecMapping,
                    WellFormed,
                },
                paste::paste,
                vstd::prelude::*,
            };

            $crate::word_impl!();
            crate::generated::table::for_each_inst!($crate::fields_impl);
            crate::generated::table::for_each_inst!($crate::inst_impl);
            crate::generated::table::for_each_inst!($crate::encoding_impl);
        }
    };
}

/// Build the `Word` newtype.
#[doc(hidden)]
#[macro_export]
macro_rules! word_impl {
    () => {
        verus! {
            /// An instruction word.
            #[derive(Debug)]
            pub struct Word(pub Uint);

            impl WellFormed for Word {

            }
        }
    };
}

/// Implement opaque well-formedness for a sum over the encodings.
///
/// Each variant has a lemma unfolding it at that variant.
#[doc(hidden)]
#[macro_export]
macro_rules! sum_wf_impl {
    ( $sum:ident { $( $variant:ident $payload:ident $lemma:ident ; )+ } ) => {
        verus! {
            impl WellFormed for $sum {
                /// Reports whether the value this variant holds is
                /// well-formed.
                ///
                /// Well-formedness is defined as a match over all variants,
                /// which risks case explosion in proofs. It is therefore
                /// declared opaque, so proofs that need it must unfold the
                /// large match explicitly.
                #[verifier::opaque]
                open spec fn wf(self) -> bool {
                    match self {
                        $( Self::$variant(x) => x.wf(), )+
                    }
                }
            }

            impl $sum {
                $(
                    /// A variant is well-formed exactly when the value it
                    /// holds is.
                    proof fn $lemma(x: types::$payload)
                        ensures
                            Self::$variant(x).wf() == x.wf(),
                    {
                        reveal(<$sum as WellFormed>::wf);
                    }
                )+
            }
        }
    };
}

/// Build the `Fields` sum over the encodings.
#[doc(hidden)]
#[macro_export]
macro_rules! fields_impl {
    ( $( $ir:ident $stem:ident ; )+ ) => {
        verus! {
            /// The bit fields of any supported instruction, tagged by encoding.
            ///
            /// A decoding stage between the raw word and the IR: the decode
            /// tree reads a word into the matching variant, and the `Inst`
            /// layer lifts a variant to and from its IR.
            #[derive(Debug, Clone, Copy, PartialEq, Eq)]
            pub enum Fields {
                $( $ir(paste!(types::[< Enc $ir >])), )+
            }

            impl Fields {
                /// Reports whether every should-be field carries the value the
                /// architecture recommends.
                ///
                /// Since this is a large match over all variants, it is
                /// declared opaque so that only proofs that need it reveal the
                /// match explicitly.
                #[verifier::opaque]
                pub open spec fn spec_is_recommended(self) -> bool {
                    match self {
                        $( Self::$ir(e) => e.spec_is_recommended(), )+
                    }
                }

                /// A variant is recommended exactly when the encoding it holds
                /// is.
                proof fn lemma_is_recommended(f: Fields)
                    ensures
                        f.spec_is_recommended() == match f {
                            $( Fields::$ir(e) => e.spec_is_recommended(), )+
                        },
                {
                    reveal(Fields::spec_is_recommended);
                }
            }
        }

        paste! {
            $crate::sum_wf_impl!(Fields { $( $ir [< Enc $ir >] [< lemma_wf_ $stem >] ; )+ });
        }
    };
}

/// Build the `Inst` sum over the encodings.
#[doc(hidden)]
#[macro_export]
macro_rules! inst_impl {
    ( $( $name:ident $stem:ident ; )+ ) => {
        verus! {
            /// An assembled instruction in its IR form.
            #[derive(Debug, Clone, Copy, PartialEq, Eq)]
            pub enum Inst {
                $( $name(types::$name), )+
            }

            impl Inst {
                pub open spec fn spec_encode(self) -> Option<Uint> {
                    match Encoding::spec_forward(self) {
                        Some(w) => Some(w.0),
                        None => None,
                    }
                }

                /// Encode this instruction to its word.
                pub fn encode(self) -> Option<Uint>
                    returns
                        self.spec_encode(),
                {
                    Some(Encoding::forward(self)?.0)
                }

                /// Decode a word into an instruction.
                pub fn decode(bits: Uint) -> Option<Self>
                    returns
                        Encoding::spec_back(Word(bits)),
                {
                    Encoding::back(Word(bits))
                }
            }
        }

        paste! {
            $crate::sum_wf_impl!(Inst { $( $name $name [< lemma_wf_ $stem >] ; )+ });
        }
    };
}

/// Implement the two layer mappings over the instruction and fields sums,
/// from the instruction table.
///
/// `Embedding` maps `Inst` to `Fields`, and `Packing` maps `Fields` to
/// `Word`. Each direction is a match over the sum dispatching to that
/// encoding's own mapping, and each law is a match citing what that
/// mapping already proves. `Encoding` is the two composed.
#[doc(hidden)]
#[macro_export]
macro_rules! encoding_impl {
    (
        @build
        $(
            $ir:ident $stem:ident $encdec:ident $packing:ident $recommended:ident $wf:ident ;
        )+
    ) => {
        verus! {

        /// The mapping between an instruction and the fields of its word.
        #[derive(Debug)]
        pub struct Embedding;

        impl SpecMapping for Embedding {
            type Left = Inst;

            type Right = Fields;

            #[verifier::opaque]
            open spec fn spec_forward(inst: Inst) -> Option<Fields> {
                match inst {
                    $(
                        Inst::$ir(x) => match crate::generated::encodings::$stem::$encdec::spec_forward(x) {
                            Some(e) => Some(Fields::$ir(e)),
                            None => None,
                        },
                    )+
                }
            }

            #[verifier::opaque]
            open spec fn spec_back(f: Fields) -> Option<Inst> {
                match f {
                    $(
                        Fields::$ir(e) => match crate::generated::encodings::$stem::$encdec::spec_back(e) {
                            Some(x) => Some(Inst::$ir(x)),
                            None => None,
                        },
                    )+
                }
            }

            open spec fn preferred_right(f: Fields) -> bool {
                f.spec_is_recommended()
            }
        }

        impl Embedding {
            /// An instruction maps forward by its encoding's own mapping.
            proof fn lemma_forward(inst: Inst)
                ensures
                    <Embedding as SpecMapping>::spec_forward(inst) == match inst {
                        $(
                            Inst::$ir(x) => match crate::generated::encodings::$stem::$encdec::spec_forward(x) {
                                Some(e) => Some(Fields::$ir(e)),
                                None => None,
                            },
                        )+
                    },
            {
                reveal(<Embedding as SpecMapping>::spec_forward);
            }

            /// Fields map back by their encoding's own mapping.
            proof fn lemma_back(f: Fields)
                ensures
                    <Embedding as SpecMapping>::spec_back(f) == match f {
                        $(
                            Fields::$ir(e) => match crate::generated::encodings::$stem::$encdec::spec_back(e) {
                                Some(x) => Some(Inst::$ir(x)),
                                None => None,
                            },
                        )+
                    },
            {
                reveal(<Embedding as SpecMapping>::spec_back);
            }
        }

        impl Mapping for Embedding {
            fn forward(inst: Inst) -> Option<Fields> {
                proof {
                    reveal(<Embedding as SpecMapping>::spec_forward);
                }
                match inst {
                    $(
                        Inst::$ir(x) => Some(
                            Fields::$ir(crate::generated::encodings::$stem::$encdec::forward(x)?),
                        ),
                    )+
                }
            }

            fn back(f: Fields) -> Option<Inst> {
                proof {
                    reveal(<Embedding as SpecMapping>::spec_back);
                }
                match f {
                    $(
                        Fields::$ir(e) => Some(
                            Inst::$ir(crate::generated::encodings::$stem::$encdec::back(e)?),
                        ),
                    )+
                }
            }
        }

        impl RoundTripLeft for Embedding {
            proof fn round_trip_left(inst: Inst) {
                match inst {
                    $(
                        Inst::$ir(x) => {
                            Inst::$wf(x);
                            Embedding::lemma_forward(Inst::$ir(x));
                            crate::generated::encodings::$stem::$encdec::round_trip_left(x);
                            match crate::generated::encodings::$stem::$encdec::spec_forward(x) {
                                Some(e) => Embedding::lemma_back(Fields::$ir(e)),
                                None => {},
                            }
                        },
                    )+
                }
            }
        }

        impl RoundTripRight for Embedding {
            proof fn round_trip_right(f: Fields) {
                reveal(<Fields as WellFormed>::wf);
                match f {
                    $(
                        Fields::$ir(e) => {
                            Fields::lemma_is_recommended(Fields::$ir(e));
                            crate::recommended::$recommended(e);
                            crate::generated::encodings::$stem::$encdec::round_trip_right(e);
                            Embedding::lemma_back(Fields::$ir(e));
                            match crate::generated::encodings::$stem::$encdec::spec_back(e) {
                                Some(x) => Embedding::lemma_forward(Inst::$ir(x)),
                                None => {},
                            }
                        },
                    )+
                }
            }
        }

        impl LandsRight for Embedding {
            proof fn lands_right(inst: Inst) {
                match inst {
                    $(
                        Inst::$ir(x) => {
                            Inst::$wf(x);
                            Embedding::lemma_forward(Inst::$ir(x));
                            crate::generated::encodings::$stem::$encdec::lands_right(x);
                            match crate::generated::encodings::$stem::$encdec::spec_forward(x) {
                                Some(e) => {
                                    crate::recommended::$recommended(e);
                                    Fields::lemma_is_recommended(Fields::$ir(e));
                                    Fields::$wf(e);
                                },
                                None => {},
                            }
                        },
                    )+
                }
            }
        }

        impl LandsLeft for Embedding {
            proof fn lands_left(f: Fields) {
                reveal(<Fields as WellFormed>::wf);
                match f {
                    $(
                        Fields::$ir(e) => {
                            Embedding::lemma_back(Fields::$ir(e));
                            crate::generated::encodings::$stem::$encdec::lands_left(e);
                            match crate::generated::encodings::$stem::$encdec::spec_back(e) {
                                Some(x) => Inst::$wf(x),
                                None => {},
                            }
                        },
                    )+
                }
            }
        }

        /// The mapping between an instruction word's fields and the word.
        #[derive(Debug)]
        pub struct Packing;

        impl SpecMapping for Packing {
            type Left = Fields;

            type Right = Word;

            open spec fn spec_forward(f: Fields) -> Option<Word> {
                match f {
                    $( Fields::$ir(e) => crate::packing::$packing::spec_forward(e), )+
                }
            }

            closed spec fn spec_back(w: Word) -> Option<Fields> {
                spec_unpack(w.0)
            }
        }

        impl Mapping for Packing {
            fn forward(f: Fields) -> Option<Word> {
                match f {
                    $( Fields::$ir(e) => crate::packing::$packing::forward(e), )+
                }
            }

            fn back(w: Word) -> Option<Fields> {
                unpack(w.0)
            }
        }

        impl RoundTripLeft for Packing {
            proof fn round_trip_left(f: Fields) {
                reveal(<Fields as WellFormed>::wf);
                match f {
                    $(
                        Fields::$ir(e) => {
                            crate::packing::$packing::lemma_fixed_bits(e);
                            crate::packing::$packing::round_trip_left(e);
                            match crate::packing::$packing::spec_forward(e) {
                                Some(w) => paste!(crate::decode::[< lemma_route_ $stem >])(w.0),
                                None => {},
                            }
                        },
                    )+
                }
            }
        }

        impl RoundTripRight for Packing {
            proof fn round_trip_right(w: Word) {
                lemma_unpacks_to(w.0);
                match spec_unpack(w.0) {
                    Some(f) => match f {
                        $( Fields::$ir(e) => crate::packing::$packing::round_trip_right(w), )+
                    },
                    None => {},
                }
            }
        }

        impl LandsRight for Packing {
            proof fn lands_right(f: Fields) {
            }
        }

        impl LandsLeft for Packing {
            proof fn lands_left(w: Word) {
                reveal(<Fields as WellFormed>::wf);
                lemma_unpacks_to(w.0);
                match spec_unpack(w.0) {
                    Some(f) => match f {
                        $( Fields::$ir(e) => crate::packing::$packing::lands_left(w), )+
                    },
                    None => {},
                }
            }
        }

        /// The mapping between an instruction and its word, through its fields.
        #[derive(Debug)]
        pub struct Encoding;

        impl SpecMapping for Encoding {
            type Left = Inst;

            type Right = Word;

            open spec fn spec_forward(inst: Inst) -> Option<Word> {
                match Embedding::spec_forward(inst) {
                    Some(f) => Packing::spec_forward(f),
                    None => None,
                }
            }

            open spec fn spec_back(w: Word) -> Option<Inst> {
                match Packing::spec_back(w) {
                    Some(f) => Embedding::spec_back(f),
                    None => None,
                }
            }

            open spec fn preferred_right(w: Word) -> bool {
                Packing::spec_back(w) matches Some(f) ==> f.spec_is_recommended()
            }
        }

        impl Mapping for Encoding {
            fn forward(inst: Inst) -> Option<Word> {
                Packing::forward(Embedding::forward(inst)?)
            }

            fn back(w: Word) -> Option<Inst> {
                Embedding::back(Packing::back(w)?)
            }
        }

        impl RoundTripLeft for Encoding {
            proof fn round_trip_left(inst: Inst) {
                Embedding::round_trip_left(inst);
                Embedding::lands_right(inst);
                match Embedding::spec_forward(inst) {
                    Some(f) => Packing::round_trip_left(f),
                    None => {},
                }
            }
        }

        impl RoundTripRight for Encoding {
            proof fn round_trip_right(w: Word) {
                Packing::round_trip_right(w);
                Packing::lands_left(w);
                match Packing::spec_back(w) {
                    Some(f) => Embedding::round_trip_right(f),
                    None => {},
                }
            }
        }

        impl LandsRight for Encoding {
            proof fn lands_right(inst: Inst) {
                Embedding::lands_right(inst);
                match Embedding::spec_forward(inst) {
                    Some(f) => Packing::round_trip_left(f),
                    None => {},
                }
            }
        }

        impl LandsLeft for Encoding {
            proof fn lands_left(w: Word) {
                Packing::lands_left(w);
                match Packing::spec_back(w) {
                    Some(f) => Embedding::lands_left(f),
                    None => {},
                }
            }
        }

        } // verus!
    };
    ( $( $ir:ident $stem:ident ; )+ ) => {
        // Paste the mapping type and lemma names so the core of the macro can
        // refer to them as plain identifiers.
        paste! {
            $crate::encoding_impl!(
                @build
                $(
                    $ir $stem [< Encdec $ir >] [< Packing $ir >]
                        [< lemma_recommended_ $stem >] [< lemma_wf_ $stem >] ;
                )+
            );
        }
    };
}
