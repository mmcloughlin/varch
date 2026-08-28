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
  The filename describes the operation: `20-mra-schema.sh`, `28-fmt.sh`.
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
- **`BIASM_SHARED_DIR` and `BIASM_BUILD_DIR` locate the working
  directories.**
  Their subdirectories are declared together in `lib/config.sh`.
  A new one belongs under the shared root only if its contents are a
  function of the pins alone; otherwise it is derived, and private to
  the checkout.
- **Tools built from source live under `${BIASM_SHARED_DIR}/tools`.**
  One directory per pinned tool, holding its source and install trees.
- **The build mutates the tree, then asserts it stays clean.**
  Code generation (`2X`) regenerates committed files and formats
  source in place. `30-check-clean.sh` then fails on any uncommitted
  change, covering both generated-file drift and formatting.
- **`00-env.sh` verifies and reports tool versions.**
  Each required tool is invoked with `--version` (or equivalent).
  A new tool dependency adds a line here; the build doesn't install tools.
- **Auxiliary build tools pinned in `.mise.toml`.**
  Linters, formatters, and other tools the build steps invoke get a
  version-pinned entry there. The Rust toolchain is managed separately
  via `rust-toolchain.toml` and rustup.
- **Steps run unattended.**
  No prompts, no interactive tools.
