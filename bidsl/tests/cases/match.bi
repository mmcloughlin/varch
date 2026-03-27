enum Dir {
    Left,
    Right,
}

mapping enc_dir (d: Dir) <-> (b: bits(1)) {
    match d <-> b {
        Dir::Left <-> 0b0,
        Dir::Right <-> 0b1,
    }
}
