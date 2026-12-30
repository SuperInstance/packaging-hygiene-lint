//! CLI entry point: `packaging-hygiene-lint --dir <path> [--package] [--pretty]`.

#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::process::ExitCode;

use packaging_hygiene_lint::{lint_crate, RunOptions};

struct Args {
    dir: PathBuf,
    package: bool,
    pretty: bool,
    output: Option<PathBuf>,
}

fn usage() -> String {
    "Usage: packaging-hygiene-lint [--dir <path>] [--package] [--pretty] [--output <file>]\n\n\
Options:\n\
  --dir <path>    crate directory to lint (default: current directory)\n\
  --package       also run the cargo package --list subprocess check\n\
  --pretty        pretty-print the JSON report\n\
  --output <file> write the JSON report to a file instead of stdout\n\
  -h, --help      show this help"
        .to_string()
}

fn parse_args() -> Result<Args, String> {
    let mut dir = PathBuf::from(".");
    let mut package = false;
    let mut pretty = false;
    let mut output = None;

    let raw: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0usize;
    while i < raw.len() {
        let arg = &raw[i];
        match arg.as_str() {
            "--dir" => {
                i += 1;
                if i >= raw.len() {
                    return Err("--dir requires a path".to_string());
                }
                dir = PathBuf::from(&raw[i]);
            }
            "--package" => package = true,
            "--pretty" => pretty = true,
            "--output" => {
                i += 1;
                if i >= raw.len() {
                    return Err("--output requires a file path".to_string());
                }
                output = Some(PathBuf::from(&raw[i]));
            }
            "-h" | "--help" => {
                println!("{}", usage());
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {}", other)),
        }
        i += 1;
    }
    Ok(Args {
        dir,
        package,
        pretty,
        output,
    })
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{}", e);
            eprintln!("{}", usage());
            return ExitCode::from(2);
        }
    };

    let options = RunOptions {
        package_check: args.package,
    };
    match lint_crate(&args.dir, &options) {
        Ok(report) => {
            let json = report.to_json(args.pretty);
            match args.output {
                Some(path) => {
                    if let Err(e) = std::fs::write(&path, json) {
                        eprintln!("error writing {}: {}", path.display(), e);
                        return ExitCode::from(1);
                    }
                }
                None => println!("{}", json),
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{{\"tool\":\"packaging-hygiene-lint\",\"error\":{:?}}}", e);
            ExitCode::from(2)
        }
    }
}
