---
paths:
  - "**/*.rs"
  - "**/Cargo.toml"
---

# Cargo

- **Prefer well-established ecosystem crates.**
  `anyhow`, `thiserror`, `serde`, `clap`, `tokio`, `regex`,
  `itertools`, `rayon`, `indexmap`, `strum`, `tempfile` and similar
  workhorses are the default kit. Reaching past them for
  something these crates already do well is a code smell.
- **Discuss new dependencies before adding.**
  Each crate is a long-term commitment. Surface the choice -
  what it does, what alternatives you considered - before
  introducing it to the workspace.
- **Shared dependencies declared in the root `Cargo.toml`.**
  When two or more crates depend on a crate, declare it once in
  `[workspace.dependencies]` and reference with
  `{ workspace = true }`. One consumer is enough for a
  well-established workhorse that other crates can reasonably be
  expected to reach for; declaring it centrally settles the version
  before that happens. A niche or single-purpose crate stays in its
  own manifest until a second consumer arrives.
- **Crates under `testing/` are dev-dependencies only.**
  They support tests, so a crate outside `testing/` takes one only
  under `[dev-dependencies]`.
- **Cargo features are additive.**
  Enabling a feature only adds capability, never removes it.
  No `no-std` flags; have a `std` feature that defaults on.
- **Lint opt-outs live in the workspace manifest.**
  A lint that does not suit the workspace is set to `allow` in the root
  `Cargo.toml`, with the reasoning in the commit body; that beats
  `#[allow]` attributes scattered through the code. A lint the tree has
  merely not caught up with goes in the backlog block instead.
- **The manifest sets a baseline a scope may raise.**
  A module wanting a stricter lint denies it with `#![deny(...)]` at the
  top of the file, and a comment saying which convention it guards.
  Relaxing one still belongs in the manifest.
- **`cargo-deny` enforces the dependency policy.**
  Dependency licenses are restricted to a small set of permissive
  licenses configured in `deny.toml`. Multiple versions of any
  crate and wildcard versions are denied. Widen the policy only
  after deliberation, not to silence a single failing dependency.
