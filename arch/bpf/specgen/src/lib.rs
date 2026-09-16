//! Derives the BPF instruction table from the IANA registry and RFC 9669.
//!
//! The registry says which instructions exist and which fields each pins;
//! the document's tables say what each is called. What stays hand-written is
//! `layout`, where each field sits in the word, because a wrong position
//! there is wrong for every entry at once and no proof downstream would
//! catch it.

pub mod layout;
pub mod name;
pub mod spec;
