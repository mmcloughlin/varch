//! Conformance tests over the whole MRA pseudocode bundle.

use std::collections::HashSet;
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;

use asl::ast::{Decl, Func, GlobalDecl, Identifier, SubprogramType, Ty};
use asl::program::{Program, Resolution};
use asl::reader::{Environment, Reader};

/// Declarations the export holds. The build pipeline pins the same count.
const EXPECTED_DECLARATIONS: usize = 27_918;

/// Subprograms among those declarations.
const EXPECTED_SUBPROGRAMS: usize = 8_389;

/// Names those subprograms were written with, counting a name's overloads once.
const EXPECTED_SOURCE_NAMES: usize = 6_640;

/// Subprograms whose name ASL declares once.
const EXPECTED_PLAIN: usize = 4_908;

fn export_path() -> PathBuf {
    let path = std::env::var("BIASM_ASL_EXPORT_PATH")
        .expect("BIASM_ASL_EXPORT_PATH points at the export; run the build pipeline");
    let path = PathBuf::from(path);
    assert!(
        path.is_file(),
        "the export is missing at {}; run the build pipeline",
        path.display()
    );
    path
}

fn open() -> Reader<BufReader<File>> {
    let path = export_path();
    let file = File::open(&path).unwrap_or_else(|err| panic!("opening {}: {err}", path.display()));
    let reader = BufReader::with_capacity(1 << 20, file);
    Reader::open(reader).expect("reading the environment")
}

/// Run a test body on a thread with room for the deepest declaration.
fn on_a_deep_stack(body: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(32 << 20)
        .spawn(body)
        .expect("spawning the test thread")
        .join()
        .unwrap_or_else(|payload| std::panic::resume_unwind(payload));
}

/// Declare a test that runs with a large stack thread.
macro_rules! deep_stack_test {
    ($name:ident, $body:block) => {
        #[test]
        fn $name() {
            on_a_deep_stack(|| $body);
        }
    };
}

// Test conformance properties over the whole architecture export.
//
// Single pass checks multiple properties to avoid multiple expensive reads of
// the large export file.
deep_stack_test!(test_conforms_over_the_whole_architecture, {
    let mut reader = open();
    let environment = reader.environment().clone();
    assert_reproduces(&environment, reader.line(), 1);

    let mut declared = Declared::default();
    let mut count = 0usize;
    while let Some(declaration) = reader.next() {
        // The alternate form prints the cause too; the plain one would
        // give only the line number.
        let declaration = declaration.unwrap_or_else(|err| panic!("{err:#}"));
        count += 1;
        assert_reproduces(&declaration, reader.line(), count + 1);
        assert_declaration_is_typed(&declaration);
        declared.record(&declaration);
    }

    assert_eq!(count, EXPECTED_DECLARATIONS);
    assert_overloads_are_the_subprograms(&declared, &environment);
    assert_constants_are_declared(&declared, &environment);
});

// Indexing the whole architecture, which the streaming test above never does,
// and resolving every subprogram it declares. The counts pin how much of the
// architecture is overloaded at all.
deep_stack_test!(test_resolves_the_whole_architecture, {
    let program = Program::open(&export_path()).unwrap_or_else(|err| panic!("{err:#}"));

    let mut source_names = HashSet::new();
    let mut plain = 0usize;
    let mut count = 0usize;
    for func in program.funcs() {
        count += 1;
        let resolution = program
            .resolve(&func.name)
            .unwrap_or_else(|| panic!("the subprogram {} resolves to nothing", func.name));
        let name = match resolution {
            Resolution::Plain(name) => {
                plain += 1;
                name
            }
            Resolution::Overloaded(overload) => &overload.name,
        };
        source_names.insert(name);
    }

    assert_eq!(count, EXPECTED_SUBPROGRAMS);
    assert_eq!(source_names.len(), EXPECTED_SOURCE_NAMES);
    assert_eq!(plain, EXPECTED_PLAIN);
});

/// Re-serializing a value reproduces the line it was read from.
///
/// Enforcing this over the whole export ensures the Rust side AST faithfully
/// represents the original source.
fn assert_reproduces<T: serde::Serialize>(value: &T, line: &str, number: usize) {
    let printed = serde_json::to_string(value).expect("re-serializing");
    assert!(
        printed == line,
        "line {number} does not reproduce, differing at byte {}",
        printed
            .bytes()
            .zip(line.bytes())
            .position(|(a, b)| a != b)
            .unwrap_or_else(|| printed.len().min(line.len()))
    );
}

/// Assert that a declaration carries type information.
///
/// This is a sanity check to ensure the exported AST is type-checked.
fn assert_declaration_is_typed(declaration: &Decl) {
    match declaration {
        Decl::Func(func) => assert_subprogram_is_typed(func),
        Decl::GlobalStorage(global) => assert_global_is_typed(global),
        Decl::TypeDecl(_, _) | Decl::Pragma(_, _) => {}
    }
}

/// Assert that a subprogram carries type information.
///
/// Confirms that all parameters are typed, and the return type is present for
/// expected sub-program types (functions and getters).
fn assert_subprogram_is_typed(func: &Func) {
    for parameter in &func.parameters {
        assert!(
            parameter.ty.is_some(),
            "the parameter {} of {} carries no type",
            parameter.name,
            func.name
        );
    }
    let yields = match func.subprogram_type {
        SubprogramType::Function | SubprogramType::Getter => true,
        SubprogramType::Procedure | SubprogramType::Setter => false,
    };
    assert_eq!(
        func.return_type.is_some(),
        yields,
        "the return type of {} does not match its kind, {:?}",
        func.name,
        func.subprogram_type
    );
}

/// Assert that a global declaration carries type information.
fn assert_global_is_typed(global: &GlobalDecl) {
    assert!(
        global.ty.is_some(),
        "the global {} carries no type",
        global.name
    );
}

/// Ensure the environment's overloads are exactly the declared subprograms.
///
/// The type checker gives a name's overloads distinct names, so reading the
/// table backwards is what recovers the name a subprogram was written with.
/// That is defined for every subprogram only if each is listed under exactly
/// one name.
fn assert_overloads_are_the_subprograms(declared: &Declared, environment: &Environment) {
    let mut listed = HashSet::new();
    for name in environment.overloads.values().flatten() {
        assert!(
            declared.subprograms.contains(name),
            "the overload {name} names no subprogram"
        );
        assert!(
            listed.insert(name),
            "the overload {name} is listed under more than one name"
        );
    }
    for name in &declared.subprograms {
        assert!(
            listed.contains(name),
            "the subprogram {name} is listed as no name's overload"
        );
    }
}

/// Assert that every folded constant is declared, either as global storage or
/// as a label of an enumeration.
fn assert_constants_are_declared(declared: &Declared, environment: &Environment) {
    for name in environment.constants.keys() {
        assert!(
            declared.globals.contains(name) || declared.labels.contains(name),
            "the constant {name} is declared nowhere"
        );
    }
}

/// The names an export declares, gathered as it streams past.
#[derive(Default)]
struct Declared {
    subprograms: HashSet<Identifier>,
    globals: HashSet<Identifier>,
    labels: HashSet<Identifier>,
}

impl Declared {
    fn record(&mut self, declaration: &Decl) {
        match declaration {
            Decl::Func(func) => {
                self.subprograms.insert(func.name.clone());
            }
            Decl::GlobalStorage(global) => {
                self.globals.insert(global.name.clone());
            }
            Decl::TypeDecl(_, Ty::Enum(labels)) => self.labels.extend(labels.iter().cloned()),
            Decl::TypeDecl(_, _) | Decl::Pragma(_, _) => {}
        }
    }
}
