---
paths:
  - "**/*"
---

# Prose

## General

- **Don't cite what a reader cannot open.**
  Describe the idea directly rather than pointing at a document, an
  identifier scheme or a discussion they do not have.
- **Code and file references in backticks.**
  Inline `identifiers`, paths, commands and config keys so they stand
  out in flowing prose.
- **Plain characters; markup as you like.**
  Rustdoc and markdown formatting are fine. Emoji, non-ASCII characters
  and typographic punctuation are not: write `-`, `'`, `"`, `...` and
  `->` rather than em dashes, smart quotes, the ellipsis character or
  arrows. No exclamation marks.

## Comments and documentation

Describe the code as it is. The rest of this section is that idea
applied.

- **Write for someone who was not in the conversation.**
  They have never seen another version of the code. So no rejected
  alternative, no earlier version, and no defect that prompted the
  change.
- **Reasons are welcome when they rest on something checkable.**
  "ASL has no empty block, so an empty arm is left out" states a fact a
  reader can verify. "One type rather than two integers, because passing
  them the wrong way round gives a wrong answer" asks them to hold a
  design that was never written.
- **Name the purpose, not the mechanism.**
  "Prints semantics as ASL", not "writes statements to a sink, tracking
  how deep they are". Say what the item is for, from outside, and don't
  restate what the signature already shows.
- **The summary names the item.**
  Echoing a good identifier is not restatement; restatement is narrating
  types, as in "returns a vector of `Param`". A summary describing where
  a value came from rather than what it is - "the class's named diagram
  boxes", for a function's parameter list - has named the wrong thing.
- **Use the vocabulary the code uses.**
  One word per thing, and it is the word in the identifiers. If the
  variant is `Yield`, write yields rather than hands back; if the type
  is `Segment`, do not call it a run.
- **State what holds, not what does not.**
  Say the property the code is meant to have. A caveat is worth writing
  where a caller could be caught by something the types do not enforce.
  An apology is not.
- **One line is the default.**
  A second paragraph needs a reason: something a reader would otherwise
  get wrong. Absent that, cut it.
