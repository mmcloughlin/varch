use std::path::PathBuf;

use clap::Parser;

#[derive(Parser)]
struct Args {
    /// Input file (.bi or .bi.json)
    #[arg(long)]
    input: PathBuf,
    /// Output file (.bi, .uni, or .rs)
    #[arg(long)]
    output: PathBuf,
}

fn main() {
    let args = Args::parse();

    let input_text = std::fs::read_to_string(&args.input).unwrap();
    let program = match args.input.extension() {
        Some(ext) if ext == "json" => bidsl::bi::Program::from_json(&input_text).unwrap(),
        _ => bidsl::parse::Parser::new().parse(&input_text).unwrap(),
    };

    let output = match args.output.extension() {
        Some(ext) if ext == "bi" => {
            let mut src = String::new();
            bidsl::print::Printer::new(&mut src)
                .print_bi_program(&program)
                .unwrap();
            src
        }
        Some(ext) if ext == "uni" => {
            let uni_program = bidsl::linearize::linearize(&program);
            let mut src = String::new();
            bidsl::print::Printer::new(&mut src)
                .print_uni_program(&uni_program)
                .unwrap();
            src
        }
        Some(ext) if ext == "json" => program.to_json().unwrap(),
        Some(ext) if ext == "rs" => {
            let mut src = String::new();
            bidsl::generate::Generator::new(&mut src)
                .generate(&program)
                .unwrap();
            src
        }
        _ => {
            eprintln!("Unknown output extension: {}", args.output.display());
            std::process::exit(1);
        }
    };

    std::fs::write(args.output, output).unwrap();
}
