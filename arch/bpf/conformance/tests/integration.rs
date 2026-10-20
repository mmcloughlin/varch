use std::fs;

use bpf_conformance::Suite;
use itertools::Itertools as _;

fn path() -> String {
    std::env::var("BIASM_BPF_CONFORMANCE_PATH").expect("BIASM_BPF_CONFORMANCE_PATH")
}

fn suite() -> Suite {
    Suite::read(path()).expect("read suite")
}

#[test]
fn test_read_all_tests() {
    assert_eq!(suite().tests().len(), 313);
}

#[test]
fn test_reproduce_export() {
    let text = fs::read_to_string(path()).expect("read export");
    for (test, line) in suite().tests().iter().zip_eq(text.lines()) {
        assert_eq!(serde_json::to_string(test).expect("serialize"), line);
    }
}

#[test]
fn test_check_one_program() {
    let suite = suite();
    let test = suite.test("mul64-reg").expect("mul64-reg");
    assert_eq!(
        test.program,
        [
            0x40000001_000000b7,
            0x00000004_000001b7,
            0x00000000_0000102f,
            0x00000000_00000095
        ]
    );
    assert_eq!(test.memory.len(), 0);
    assert_eq!(test.result, 0x1_0000_0004);
}

#[test]
fn test_check_one_memory() {
    let suite = suite();
    let test = suite.test("ldxb").expect("ldxb");
    assert_eq!(test.memory, [0xaa, 0xbb, 0x11, 0xcc, 0xdd]);
    assert_eq!(test.result, 0x11);
}
