---
paths:
  - "**/*.rs"
  - "**/Cargo.toml"
---

# Cargo

- **Prefer well-established ecosystem crates.**
  `anyhow`, `thiserror`, `serde`, `clap`, `tokio`, `regex`,
  `itertools`, `rayon`, `indexmap`, `tempfile` and similar
  workhorses are the default kit. Reaching past them for
  something these crates already do well is a code smell.
- **Discuss new dependencies before adding.**
  Each crate is a long-term commitment. Surface the choice -
  what it does, what alternatives you considered - before
  introducing it to the workspace.
- **Shared dependencies declared in the root `Cargo.toml`.**
  When two or more crates depend on a crate, declare it once in
  `[workspace.dependencies]` and reference with
  `{ workspace = true }`. Single-consumer crates stay in their
  own manifest.
- **Cargo features are additive.**
  Enabling a feature only adds capability, never removes it.
  No `no-std` flags; have a `std` feature that defaults on.
- **`cargo-deny` enforces the dependency policy.**
  Dependency licenses are restricted to a small set of permissive
  licenses configured in `deny.toml`. Multiple versions of any
  crate and wildcard versions are denied. Widen the policy only
  after deliberation, not to silence a single failing dependency.
