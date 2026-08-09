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
- **Character rules cover prose, not code or data.**
  They govern what we write as prose: comments, assert messages, log
  messages, documents. Code keeps its own syntax, and a fixture
  quoting an external source keeps the characters that source uses.

## Comments

A comment answers one question about the item it sits on. Find the
question, and answer it in the words its reader would use. The summary
answers that one question; a further fact needs its own reason, and
its own sentence.

### Grammar

- **A type, trait or variant: a noun phrase** naming what one of them
  is. `A structural XML event.`
- **A field: a noun phrase**, which may name the type in domain words.
  `Number of times this child was observed.`
- **A function: third person**, saying what it returns, or what it does
  when called for effect. An accessor is a function, not a field.
  `Resolves a character reference to its replacement text.`
- **A predicate: "reports whether"**, with no "or not". `Reports
  whether child tags always appear in groups.`
- **A trait method: usually nothing.** The trait's own documentation
  covers it. Say something only where the implementation makes a
  choice the trait cannot, such as the form a `Display` renders. `The
  encoding, then the call it stands for.`
- **A module or crate: what it is for**, not what it happens to hold.
- **A stanza: a short verb phrase** saying what the next few lines do.

One word per thing, and it is the word the identifiers use: if the
variant is `Yield`, write yields rather than hands back. Sibling items
take parallel wording, so that what differs between two comments is
what differs between the items.

### Placement

Documentation - `///`, `//!` and each language's equivalent - is read
by someone deciding whether to call the thing, so it has to make sense
with the body hidden. A caveat belongs here where a caller could be
caught by something the types do not enforce.

Purpose is established once, and from the top: the module says what it
is for, the type says what an instance is, and the public API says
what a caller gets. An item whose role follows from those and from its
own name and signature is documented already, and saying it again
spreads the explanation thinner rather than adding to it.

An ordinary `//` comment is read by whoever edits the code next. A
shape awkward enough to want a concrete example, and rationale a
caller does not need, both go here.

A body that runs to several steps reads better divided into stanzas:
blocks separated by blank lines, each opened by a one-line comment
naming what it does. Label the steps, not every statement. The labels
cover the body rather than picking out its hard parts, so that read on
their own they are its outline, and saying what the next lines do is
the point of them.

One comment block is documentation or ordinary, never both.

### Rationale

A reason belongs in a comment when the reader can check it - "ASL has
no empty block, so an empty arm is left out". It goes where its reader
is: in the documentation if a caller needs it, beside the code if
checking it means reading the body. A rejected alternative, an earlier
version, the defect that prompted the change, or an apology for the
design belongs in neither: the reader was not in the conversation and
has seen no other version of the code.

### Examples

A function summarised as a value, not an action:

```text
no    /// The function's parameters.
yes   /// Returns one parameter per named field of the register diagram.
```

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

Naming what the code names is not restatement. Narrating its types is:

```text
no    /// Returns a vector of `Param`.
yes   /// Returns the declaration `name` names in `file`.
yes   /// Number of times this child was observed.
```

An item the module, the type and its own name have already explained:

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
