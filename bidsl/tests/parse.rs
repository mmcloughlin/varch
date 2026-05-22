use std::path::{Path, PathBuf};
use std::{fs, io};

use bidsl::bi::{Origin, Program};
use bidsl::parse::Parser;
use bidsl::print::Printer;

/// Parse a .bi source string into a Program.
fn parse(src: &str) -> Program {
    let file = Parser::new().parse(src, Origin::Unknown).unwrap();
    Program::from_file(file)
}

/// Print a Program back to .bi source.
fn print(program: &Program) -> String {
    let mut out = String::new();
    Printer::new(&mut out).print_bi_program(program).unwrap();
    out
}

/// Return sorted list of files in `dir` with the given extension.
fn list_files_with_extension(dir: &Path, ext: &str) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_some_and(|e| e == ext) {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

/// Test that parsing each .bi file produces the expected AST.
#[test]
fn expected_ast() {
    let cases = list_files_with_extension(Path::new("tests/cases"), "bi").unwrap();
    assert!(!cases.is_empty(), "No .bi test cases found");
    for path in &cases {
        let ast_path = path.with_extension("bi.json");
        assert!(
            ast_path.exists(),
            "Missing AST fixture: {}",
            ast_path.display()
        );
        let parsed = parse(&fs::read_to_string(path).unwrap());
        let expected = Program::from_json(&fs::read_to_string(&ast_path).unwrap()).unwrap();
        assert_eq!(parsed, expected, "AST mismatch for {}", path.display());
    }
}

/// Test that printing each AST to .bi source and reparsing produces the same AST.
#[test]
fn print_parse_round_trip() {
    let cases = list_files_with_extension(Path::new("tests/cases"), "json").unwrap();
    assert!(!cases.is_empty(), "No AST test cases found");
    for path in &cases {
        let ast = Program::from_json(&fs::read_to_string(path).unwrap()).unwrap();
        let printed = print(&ast);
        let reparsed = parse(&printed);
        assert_eq!(
            ast,
            reparsed,
            "Print-parse round-trip failed for {}:\n{printed}",
            path.display(),
        );
    }
}
