//! The mappings stated over the whole instruction set.
use crate::decode::unpack;
#[cfg(verus_keep_ghost)]
use crate::decode::{lemma_unpacks_to, spec_unpack};
use crate::generated::table::for_each_inst;
use crate::{Fields, Inst, Word};
use bidir::{LandsLeft, LandsRight, Mapping, RoundTripLeft, RoundTripRight, SpecMapping};
use paste::paste;
use vstd::prelude::*;

/// Implement the two layer mappings over the instruction and fields sums,
/// from the instruction table.
///
/// `Embedding` maps `Inst` to `Fields`, and `Packing` maps `Fields` to
/// `Word`. Each direction is a match over the sum dispatching to that
/// encoding's own mapping, and each law is a match citing what that
/// mapping already proves.
macro_rules! layer_impl {
    (
        @build
        $( $ir:ident $stem:ident $encdec:ident $packing:ident $recommended:ident ; )+
    ) => {
        verus! {

        /// The mapping between an instruction and the fields of its word.
        #[derive(Debug)]
        pub struct Embedding;

        impl SpecMapping for Embedding {
            type Left = Inst;

            type Right = Fields;

            open spec fn spec_forward(inst: Inst) -> Option<Fields> {
                match inst {
                    $(
                        Inst::$ir(x) => match crate::encodings::$stem::$encdec::spec_forward(x) {
                            Some(e) => Some(Fields::$ir(e)),
                            None => None,
                        },
                    )+
                }
            }

            open spec fn spec_back(f: Fields) -> Option<Inst> {
                match f {
                    $(
                        Fields::$ir(e) => match crate::encodings::$stem::$encdec::spec_back(e) {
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

        impl Mapping for Embedding {
            fn forward(inst: Inst) -> Option<Fields> {
                match inst {
                    $(
                        Inst::$ir(x) => Some(
                            Fields::$ir(crate::encodings::$stem::$encdec::forward(x)?),
                        ),
                    )+
                }
            }

            fn back(f: Fields) -> Option<Inst> {
                match f {
                    $(
                        Fields::$ir(e) => Some(
                            Inst::$ir(crate::encodings::$stem::$encdec::back(e)?),
                        ),
                    )+
                }
            }
        }

        impl RoundTripLeft for Embedding {
            proof fn round_trip_left(inst: Inst) {
                match inst {
                    $( Inst::$ir(x) => crate::encodings::$stem::$encdec::round_trip_left(x), )+
                }
            }
        }

        impl RoundTripRight for Embedding {
            proof fn round_trip_right(f: Fields) {
                match f {
                    $(
                        Fields::$ir(e) => {
                            crate::recommended::$recommended(e);
                            crate::encodings::$stem::$encdec::round_trip_right(e);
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
                            crate::encodings::$stem::$encdec::lands_right(x);
                            match crate::encodings::$stem::$encdec::spec_forward(x) {
                                Some(e) => crate::recommended::$recommended(e),
                                None => {},
                            }
                        },
                    )+
                }
            }
        }

        impl LandsLeft for Embedding {
            proof fn lands_left(f: Fields) {
                match f {
                    $( Fields::$ir(e) => crate::encodings::$stem::$encdec::lands_left(e), )+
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
                lemma_unpacks_to(w.0);
                match spec_unpack(w.0) {
                    Some(f) => match f {
                        $( Fields::$ir(e) => crate::packing::$packing::lands_left(w), )+
                    },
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
            layer_impl!(
                @build
                $(
                    $ir $stem [< Encdec $ir >] [< Packing $ir >]
                        [< lemma_recommended_ $stem >] ;
                )+
            );
        }
    };
}

for_each_inst!(layer_impl);

verus! {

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
