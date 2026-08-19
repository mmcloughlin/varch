---
paths:
  - "**/*.sh"
---

# Shell Scripts

- **`#!/usr/bin/env bash` shebang on executables.**
  Not `#!/bin/bash` -- bash may not live there.
  Libraries omit the shebang; the project's `.shellcheckrc` sets `shell=bash` globally.
- **`set -euo pipefail` and `shopt -s inherit_errexit` on executables.**
  Fail fast on errors, unset variables, and pipe failures, in a command
  substitution as well.
  Libraries omit them -- mutating the caller's shell options is a footgun.
- **One-sentence purpose comment at the top.**
  Describe what the script does, not how.
  Blank line above and below.
- **Comments lead with a one-line summary.**
  State what the code does in a single line, wrapped at 80 columns.
  Where that needs justifying, add a blank `#` line and a short paragraph
  for the why. Explain the reason, not the mechanics.

    ```bash
    # Expected ASL files and their digests.
    #
    # Note the digests are of the files with their lines sorted. The herdtools
    # bundler writes some files in non-deterministic order.
    ```

- **Canonical executable header.**

    ```bash
    #!/usr/bin/env bash

    # Build the project end to end.

    set -euo pipefail
    shopt -s inherit_errexit
    ```

- **Quote string literals and command substitutions.**
  `version="1.2.3"`, `dir="$(pwd)"`.
  Bare integers and value-less declarations need no quotes: `count=5`, `local result`.
- **`shopt -s nullglob` near the top of the script.**
  Without it, a glob that matches nothing leaks the literal pattern into the loop body.
- **`mktemp -d` for scratch state. Trap cleanup on EXIT.**
  All temporary files live inside the scratch directory -- no separate `mktemp` for files.

    ```bash
    workdir=$(mktemp -d)
    trap 'rm -rf "${workdir}"' EXIT
    ```

- **`jq` for JSON parsing.**
  Not `grep | cut | awk` on JSON.
- **Run `shellcheck` clean.**
  Any project-specific config lives in `.shellcheckrc` at the repo root; absent that, defaults apply.
  `# shellcheck disable=SCxxxx` directives require a one-line justification.
- **Prefer `--long-options` for non-POSIX tools.**
  `cargo --quiet`, `wget --output-document`. POSIX utilities (`rm`,
  `mkdir`, `tar`, etc.) keep short flags - their long forms are
  GNU extensions and not portable.
