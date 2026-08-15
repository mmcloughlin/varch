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
  arrows. No exclamation marks. This governs prose we write, not code,
  data, or a fixture quoting the characters of an external source.

## Comments

### Writing

- **Use the word the item is named with.**
  If the variant is `Yield`, write yields rather than hands back. Then
  say what the name cannot, teaching the reader how to think about it.
- **Don't overload a word.**
  One word for three things costs the reader the distinction the
  sentence was drawing: "support" for the profile we target, for what
  we have not built, and for the union of the two.
- **A qualifier that saves a lookup is worth its length.**
  `state snapshot` stands where `Snapshot` is the type, since a reader
  who does not yet have the file's vocabulary knows what one is.
- **Be concise by leaving detail out, not by compressing it in.**
  Two plain sentences beat one sentence carrying a subordinate clause
  for each fact.
- **A second paragraph says what the code cannot.**
  Summary first, then what a reader could not infer from the body under
  it. Where the only thing left to say is what the body does, there is
  no second paragraph. A type's detail does not enumerate its fields; a
  field that needs explaining takes a comment of its own.
- **Technical, not literary.**
  A coined phrase where an ordinary one exists, and an ordinary word
  given to something that cannot do it, both read as invention. Ask
  whether the subject of a sentence can perform its verb.
- **Sibling items get comments in the same shape.**
  Two variants, two fields, two overloads: hold the wording steady so
  the only difference between the comments is the difference between
  the items. `It ran to completion.` `It took an exception.`

### Grammar

- **A type, trait, variant or field: a noun phrase** naming what one of
  them is, which may name the type in domain words. `A structural XML
  event.` `Number of times this child was observed.`
- **A function: say what it does, or name what it returns.**
  One called for effect takes a verb in the imperative; one whose point
  is the value it computes may be named by that value, so long as the
  summary says more than the signature does. An accessor is a function,
  not a field. `Write one labelled section of a function body.` `The
  state a comparison starts from.`
- **A predicate: "reports whether"**, with no "or not", the one place
  third person stands. `Reports whether child tags always appear in
  groups.`
- **A trait method: documented on the trait, not on each impl.**
  An impl says nothing unless it makes a choice the trait cannot, such
  as the form a `Display` renders. `The encoding, then the call it
  stands for.`
- **A module or crate: what it is for**, not what it happens to hold.

### Audience

Two of them. Documentation - `///`, `//!` and each language's
equivalent - is for a developer who wants to use the code, and is often
read as rendered rustdoc with the body out of sight. An ordinary `//`
comment is for us and whoever contributes next, reading the code itself.

- **Documentation describes what the code does, not the code that does it.**
  It may say what happens; it may not point at the parts that make it
  happen - not a function the body calls, not a file it reads, not a
  private detail two parts share. `print` is the function called;
  `publishes` is what the module does, and stays true when the stream
  moves to a socket.
- **A `//` comment is under no such constraint.**
  It is written for someone reading the code it sits beside, so naming
  what that code calls is the point of it.
- **A note to a future contributor is a `//` comment, wherever it sits.**
  Importance does not promote it to documentation. The exception is a
  caveat, which is documentation where a caller could be caught by
  something the types do not enforce.
- **Purpose is established once, and from the top.**
  The module says what it is for, the type says what an instance is, and
  the public API says what a caller gets.
- **An item explained by its context and signature needs no comment.**
  What disqualifies a comment is adding nothing, not overlapping: a
  layer may restate the one above it more specifically.
- **A reason belongs in a comment when the reader can check it.**
  "ASL has no empty block, so an empty arm is left out."
- **No development commentary.**
  The rejected alternative, the earlier version, the defect that
  prompted the change, the apology for the design. The reader was not
  in the conversation and has seen no other version of the code.
- **One comment block is documentation or ordinary, never both.**

### Stanzas

- **Divide a body of several steps into stanzas.**
  Blocks separated by blank lines, each opened by a one-line comment
  saying what the next few lines do.
- **A stanza label takes a blank line before it**, unless it opens the
  block. A comment above a `match` arm is not a stanza label and stays
  where it is.
- **Label the steps, not the hard parts.**
  Read on their own the labels are the body's outline, so they cover it
  rather than picking out what was difficult.
- **A label says what the next lines do, not why they do it.**
  `Confirm binding and function argument names agree.` rather than
  `Arguments are bound by position, so the two must agree on names.`
- **A label may carry a detail paragraph, in the same shape as
  documentation.**
  Summary line, blank `//`, then what the reader could not infer from
  the code under it.

### Examples

A module walked through, not named:

```text
no    //! Walks the semantics tree, writing each statement to a sink
      //! and tracking how deeply it is nested.
yes   //! Prints an encoding's semantics as ASL.
```

A second fact crammed into the summary, when it earns its own sentence:

```text
no    /// Binds `name` to `id`, recording a clash between imports.
yes   /// Binds `name` to `id` in the current scope.
      ///
      /// A name already bound is reported as a clash.
```

A coined phrase where an ordinary one exists:

```text
no    /// A conditional whose condition an argument decides at a later point.
yes   /// A conditional whose condition is known only at runtime.
```

An ordinary word given to something that cannot do it:

```text
no    /// A comparison the interpreter died on uncatchably.
yes   /// A comparison that crashed the interpreter, leaving no verdict.
```

A summary may restate the signature. It has to add something to it, and
read more naturally than it does:

```text
no    /// The function's parameters.
no    /// Returns a vector of `Param`.
yes   /// One parameter per named field of the register diagram.
yes   /// Return the string name for the termination kind.
```

Whether to write one at all is a different question, and an item the
module, the type and its own name have already explained needs none:

```text
no    /// Returns the Rust type for `ty`.
      fn rust_type(ty: &Type, options: &Options) -> String
yes   fn rust_type(ty: &Type, options: &Options) -> String
```

Stanza labels covering a body, read on their own as its outline:

```text
// Record child attributes for the parent, if any.
...

// Record attributes of this tag.
...

// Push onto stack.
...
```

A stanza label carrying what the code under it cannot say:

```text
// Reset registers.
//
// Resetting SVE registers also covers SIMD and FP registers, since V
// registers overlap the Z register file.
```
