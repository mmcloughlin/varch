# Build

Shell-driven build pipeline.

## Layout

- `build.sh` - run the full build pipeline end to end.
- `ci.sh` - CI entry point invoking the pipeline.
- `lib/` - library functions for build steps.
- `lint/` - standalone repo linters invoked from step scripts.
- `step/` - numbered pipeline steps run in lexical order.

## Rules

- **Steps assume cwd is the repo root.**
  Entry points (`ci.sh`, `build.sh`) cd there at startup; steps inherit.
  Reference files via repo-root-relative paths.
  Don't compute a script directory.
- **Each step does one thing.**
  The filename describes the operation: `20-mra-schema.sh`, `26-fmt.sh`.
  New operations get new files, not extra logic in existing steps.
- **Step numbering encodes order.**
  `build.sh` runs `build/step/*.sh` in lexical order.
  Cluster phases use leading-digit groups: `0X` external data and
  tools, `1X` build and test, `2X` code generation and formatting,
  `3X` lint and clean check.
  A step that runs a binary from this workspace belongs in `1X` or later.
  Leave gaps so steps can be inserted between existing ones.
- **Steps are independently runnable from repo root.**
  `./build/step/NN-name.sh` works standalone for development.
  Steps don't share shell state.
- **Library files live in `build/lib/`.**
  `config.sh` declares and exports configuration variables;
  `lib.sh` defines helpers.
  Steps source the file they need explicitly.
- **Configuration comes from the environment.**
  `BIASM_SHARED_DIR`, `BIASM_BUILD_DIR` and any future build config is
  read from env.
  No hardcoded workspace paths.
- **Shared inputs and per-checkout output have separate roots.**
  `BIASM_SHARED_DIR` holds what checkouts on one machine can share:
  `cache/`, `data/` and `tools/`. `BIASM_BUILD_DIR` holds what a
  checkout derives, `asl/` and `tmp/`, and defaults to a directory
  named for the checkout so worktrees don't overwrite each other.
  Both are declared with their subdirectories in `lib/config.sh`;
  `BIASM_SHARED_DIR` defaults to `${XDG_CACHE_HOME:-${HOME}/.cache}/biasm`.
  A new directory belongs under the shared root only if its contents
  are a function of the pins alone.
- **Tools built from source live under `${BIASM_SHARED_DIR}/tools`.**
  One directory per pinned tool, holding its source and install trees.
  The opam root is keyed by the opam pin: its `config` records a root
  format that an upgrade can move, and an older opam refuses a root a
  newer one has upgraded.
- **`12-asl-export.sh` installs the exporter's dependencies into the
  shared opam switch.**
  It does so on every build, so changing `aslexport.opam` on a branch
  swaps packages that other checkouts then swap back. Their stamps
  catch it, making the cost a rebuild rather than a wrong answer.
- **The build mutates the tree, then asserts it stays clean.**
  Code generation (`2X`) regenerates committed files and formats
  source in place. `30-check-clean.sh` then fails on any uncommitted
  change, covering both generated-file drift and formatting.
- **`00-env.sh` verifies and reports tool versions.**
  `show_version` reports a tool's version; `require_version` also fails
  unless it is the expected one.
  A new tool dependency adds a line here; the build doesn't install tools.
- **Auxiliary build tools pinned in `.mise.toml`.**
  Linters, formatters, and other tools the build steps invoke get a
  version-pinned entry there. The Rust toolchain is managed separately
  via `rust-toolchain.toml` and rustup.
- **Steps run unattended.**
  No prompts, no interactive tools.
