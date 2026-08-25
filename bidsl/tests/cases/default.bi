mapping with_default (a: bits(8)) <-> (b: bits(8)) {
    a <-> Foo { x: default(b), y: b };
}
