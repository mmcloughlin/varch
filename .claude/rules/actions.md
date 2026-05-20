---
paths:
  - ".github/workflows/*.{yml,yaml}"
---

# GitHub Actions Workflows

- **Step names in Title Case.**
    For example: `Install Dependencies` (not `install-deps`).
    Prefer the shortest unambiguous form: `Tests` over `Run Tests`.
- **Pin actions to major version.**
    Use the major-version tag (e.g. `@v6`) so patch updates apply automatically.
    Pin more specifically (`@v6.0.2`) only to avoid a known breaking change.
- **Use the latest major version of actions.**
    Stay on an older major only when a breaking change blocks the upgrade.
- **Drive complex work through in-repo commands.**
    Don't inline complex shell logic in workflow steps.
    Put it in a Makefile target, script, or in-repo tool and invoke that.
- **No `workflow_dispatch` trigger by default.**
    Add only when the user explicitly asks for manual invocation.
