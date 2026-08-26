mapping outer (a: Outer) <-> (b: Inner) {
    Outer { x } <-> Inner { y: inner(x) },
}
