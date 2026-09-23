// BPF EXIT.
//
// Every bit of the word is fixed, so neither end has a field.

struct Exit {}

struct EncExit {}

mapping encdec_exit (asm: Exit) <-> (enc: EncExit) {
    Exit {} <-> EncExit {},
}
