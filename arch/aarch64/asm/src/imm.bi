// Declarations for the definitions in `imm.rs`.

extern type LogicalImmediate64;

extern mapping encdec_logical_immediate64 (fields: (bits(1), bits(6), bits(6))) <-> total (imm: LogicalImmediate64);

extern type LogicalImmediate32;

extern mapping encdec_logical_immediate32 (fields: (bits(6), bits(6))) <-> total (imm: LogicalImmediate32);
