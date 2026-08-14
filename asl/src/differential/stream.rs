//! The event stream a run of the harness prints.
//!
//! Every type here is one half of a pair: the harness writes it in
//! `prelude.asl` and this reads it back. A change to either side is a
//! change to both, and `deny_unknown_fields` is what catches the omission.

use std::fmt;

use anyhow::{Context as _, Result, bail, ensure};
use serde::Deserialize;

/// How one side of a comparison ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Termination {
    /// It ran to completion.
    Completed,
    /// It took an exception.
    Exception,
    /// It reached a path the configured machine profile does not support.
    Unsupported,
}

/// One comparison's verdict.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Verdict {
    pub label: String,
    pub a: Termination,
    pub b: Termination,
    /// Empty on agreement.
    pub differences: Vec<Difference>,
}

impl Verdict {
    /// Reports whether the two sides ended the same way in the same state.
    pub fn agreed(&self) -> bool {
        self.a == self.b && self.differences.is_empty()
    }
}

/// A difference in machine state between the two sides of a comparison.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Difference {
    /// The slot's name, such as `X5` or `NZCV`.
    pub slot: String,
    pub a: Value,
    pub b: Value,
}

/// One side's value for a slot, least significant byte first.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct Value(Vec<u8>);

impl Value {
    /// The bytes, least significant first.
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::LowerHex for Value {
    /// Most significant byte first, prefixed under `{:#x}`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if f.alternate() {
            write!(f, "0x")?;
        }
        for byte in self.bytes().iter().rev() {
            write!(f, "{byte:02x}")?;
        }
        Ok(())
    }
}

impl fmt::Display for Value {
    /// Hex, since a slot is a bit pattern rather than a number.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:#x}")
    }
}

/// One line of the stream.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "event", rename_all = "lowercase")]
enum Event {
    /// The harness reached `main`.
    Start,
    /// The harness answered one comparison.
    Verdict(Verdict),
    /// The harness ran every comparison it was given.
    End,
}

fn parse_event_line(line: &str) -> Result<Event> {
    serde_json::from_str(line).with_context(|| format!("reading an event from {line:?}"))
}

fn parse_events(output: &str) -> Result<Vec<Event>> {
    output
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(parse_event_line)
        .collect()
}

/// What a started stream printed.
#[derive(Debug)]
pub(super) struct Stream {
    pub(super) verdicts: Vec<Verdict>,
    /// Whether the harness reached the end of its comparisons.
    pub(super) ended: bool,
}

impl Stream {
    /// Reads the stream from what a run printed.
    ///
    /// Nothing, where the run printed no opening event, which is a program
    /// that never reached `main`.
    pub(super) fn read(output: &str) -> Result<Option<Stream>> {
        let events = parse_events(output)?;
        let Some((Event::Start, rest)) = events.split_first() else {
            return Ok(None);
        };

        let mut stream = Stream {
            verdicts: Vec::new(),
            ended: false,
        };
        for event in rest {
            ensure!(!stream.ended, "an event after the stream ended");
            match event {
                Event::Verdict(verdict) => stream.verdicts.push(verdict.clone()),
                Event::End => stream.ended = true,
                Event::Start => bail!("the stream started twice"),
            }
        }
        Ok(Some(stream))
    }
}
