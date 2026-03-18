use clap::Parser;

#[derive(Parser)]
struct Args {
    /// Input bidirectional mapping JSON file
    input: String,
    /// Base output path (extensions are added automatically)
    output: String,
    /// Write bidirectional mapping output (<output>.bi)
    #[arg(long)]
    bi: bool,
    /// Write unidirectional function output (<output>.uni)
    #[arg(long)]
    uni: bool,
    /// Write generated Rust output (<output>.rs)
    #[arg(long)]
    rs: bool,
}

fn main() {
    let args = Args::parse();
    let base = &args.output;

    let json = std::fs::read_to_string(&args.input).unwrap();
    let program: bidsl::bi::Program = serde_json::from_str(&json).unwrap();

    if args.bi {
        let mut src = String::new();
        bidsl::print::Printer::new(&mut src)
            .print_bi_program(&program)
            .unwrap();
        std::fs::write(format!("{base}.bi"), src).unwrap();
    }

    let uni_program = bidsl::linearize::linearize(&program);
    if args.uni {
        let mut src = String::new();
        bidsl::print::Printer::new(&mut src)
            .print_uni_program(&uni_program)
            .unwrap();
        std::fs::write(format!("{base}.uni"), src).unwrap();
    }

    if args.rs {
        let mut rust_src = String::new();
        bidsl::generate::Generator::new(&mut rust_src)
            .generate(&uni_program)
            .unwrap();
        std::fs::write(format!("{base}.rs"), rust_src).unwrap();
    }
}
