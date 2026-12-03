# Build

Shell-driven build pipeline.

## Layout

- `build.sh` - run the full build pipeline end to end.
- `ci.sh` - CI entry point invoking the pipeline.
- `doc/` - the workspace documentation site.
- `lib/` - library functions for build steps.
- `lint/` - standalone repo linters invoked from step scripts.
- `step/` - pipeline steps, grouped into phase directories.
- `tools/` - helper programs the build runs.

## Rules

- **Steps assume cwd is the repo root.**
  Entry points (`ci.sh`, `build.sh`) cd there at startup; steps inherit.
  Reference files via repo-root-relative paths.
  Don't compute a script directory.
- **Each step does one thing.**
  The name describes the operation: `mra-schema`, `fmt`.
  New operations get new files, not extra logic in existing steps.
- **Steps are ordered by phase and by number.**
  Phase and step numbers establish order: `step/N-phase/NN-name.sh`.
  `build.sh` runs `build/step/*/*.sh` in lexical order.
  - `0-setup`: bootstrap third-party tool and data dependencies
  - `1-build`: compile this workspace, derive artifacts, test and verify
  - `2-generate`: code generation and formatting
  - `3-check`: drift check, linters and quality checks on the tree
- **A step's number groups it with its role.**
  Number by what the step is rather than where it fits: consecutive
  within a role, a fresh ten for a new one, `99` to run last.
- **Steps are independently runnable from repo root.**
  `./build/step/N-phase/NN-name.sh` works standalone for development.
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
- **Write build reports to `BIASM_REPORTS_DIR`.**
  Reports describe a build rather than its outputs.
- **Tools built from source live under `${BIASM_SHARED_DIR}/tools`.**
  One directory per pinned tool, holding its source and install trees.
- **The build mutates the tree, then asserts it stays clean.**
  `generate` phase regenerates committed files and formats source in place.
  `check-clean` step then fails on any uncommitted change, covering both
  generated-file drift and formatting.
- **The `env` step verifies and reports tool versions.**
  Each required tool is invoked with `--version` (or equivalent).
  A new tool dependency adds a line here; the build doesn't install tools.
- **The build runs on Linux and macOS.**
  Written for GNU bash and GNU tools; macOS supplies them with Homebrew.
  Call tar, sha256sum and mktemp through `BIASM_<TOOL>`.
- **Auxiliary build tools pinned in `.mise.toml`.**
  Linters, formatters, and other tools the build steps invoke get a
  version-pinned entry there. The Rust toolchain is managed separately
  via `rust-toolchain.toml` and rustup.
- **Steps run unattended.**
  No prompts, no interactive tools.
