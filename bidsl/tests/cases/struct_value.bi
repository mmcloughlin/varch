enum Tag {
    A,
    B,
}

struct Foo {
    tag: Tag,
    val: bits(4),
}

mapping enc_foo (f: Foo) <-> (e: bits(5)) {
    Foo { tag: Tag::A, val } <-> val,
}
