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
    /// Write generated Verus output (<output>.rs)
    #[arg(long)]
    verus: bool,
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

    if args.uni {
        let uni_program = bidsl::linearize::linearize(&program);
        let mut src = String::new();
        bidsl::print::Printer::new(&mut src)
            .print_uni_program(&uni_program)
            .unwrap();
        std::fs::write(format!("{base}.uni"), src).unwrap();
    }

    if args.verus {
        let mut src = String::new();
        bidsl::generate::Generator::new(&mut src)
            .generate(&program)
            .unwrap();
        std::fs::write(format!("{base}.rs"), src).unwrap();
    }
}
