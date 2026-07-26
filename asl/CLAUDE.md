# ASL

Arm's Architecture Specification Language (ASL) library.

## Layout

- `aslexport/` - OCaml tool exporting the reference's typed AST as JSON.

## Rules

- **The reference implementation defines correct behavior.**
  herdtools7 asllib is authoritative for what parses and what the tree
  means. Resolve questions by testing `aslref`, not by judgement.
