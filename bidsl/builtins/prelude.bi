// The bidsl declarations of the builtins runtime, which every program holds.
// Each mapping here is defined by src/builtins.rs rather than by clauses, so
// the two files name the same mappings.

// Reinterpret a bounded integer under a different bound, which succeeds in
// either direction when the value fits the bound it is moving to.
extern mapping encdec_u8max (x: u8(LEFT)) <-> (y: u8(RIGHT));
