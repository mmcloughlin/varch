// Declarations for the definitions in `ordered.rs`.

extern type Ordered;

extern mapping encdec_ordered (fields: (bits(2), bits(2))) <-> total (o: Ordered);
