//! The `atlbroker` command line.

use std::process::ExitCode;

use atlbroker::diag;

const USAGE: &str = "usage: atlbroker <command> [arguments]

commands:
  check SPEC [--json]   read and check a spec; --json prints each diagnostic as one JSON object
  info SPEC             print the spec's login fields, options, market and intervals as one JSON object
  reference [CHAPTER]   print the format reference's index, or one chapter
  --version             print atlbroker's version

SPEC is a standalone api.toml, or cmdatl's broker.toml with an [api] table.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version") if args.len() == 1 => {
            println!("atlbroker {}", atlbroker::VERSION);
            ExitCode::SUCCESS
        }
        Some(command @ ("check" | "info")) => check(command, &args[1..]),
        Some("reference") => reference(&args[1..]),
        _ => usage(),
    }
}

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
}

/// `check SPEC [--json]` and `info SPEC`: exit 0 for a valid spec, 1 with its diagnostics, 2 on a usage or file error.
fn check(command: &str, args: &[String]) -> ExitCode {
    let mut json = false;
    let mut files = vec![];
    for a in args {
        match a.as_str() {
            "--json" if command == "check" => json = true,
            s if s.starts_with('-') && s.len() > 1 => {
                eprintln!("atlbroker {command}: unknown option `{s}`");
                return usage();
            }
            s => files.push(s),
        }
    }
    let [file] = files[..] else {
        eprintln!("atlbroker {command}: expected one spec, got {}", files.len());
        return usage();
    };
    let source = match std::fs::read_to_string(file) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("atlbroker {command}: cannot read {file}: {e}");
            return ExitCode::from(2);
        }
    };
    match atlbroker::check(&source) {
        Ok(spec) => {
            if command == "info" {
                println!("{}", atlbroker::info::info(&spec));
            }
            ExitCode::SUCCESS
        }
        Err(diags) => {
            for d in &diags {
                if json {
                    println!("{}", diag::to_json(d, file, &source));
                } else {
                    eprintln!("{}", diag::render(d, file, &source));
                }
            }
            ExitCode::from(1)
        }
    }
}

/// `reference [CHAPTER]`: exit 0 with the text, 1 for a name that is not a chapter, 2 on a usage error.
fn reference(args: &[String]) -> ExitCode {
    match args {
        [] => {
            print!("{}", atlbroker::reference::INDEX);
            ExitCode::SUCCESS
        }
        [name] if !name.starts_with('-') => match atlbroker::reference::chapter(name) {
            Some(text) => {
                print!("{text}");
                ExitCode::SUCCESS
            }
            None => {
                let names: Vec<&str> = atlbroker::reference::CHAPTERS.iter().map(|(n, _)| *n).collect();
                eprintln!(
                    "atlbroker reference: no chapter `{name}`; the chapters are {}",
                    names.join(", ")
                );
                ExitCode::from(1)
            }
        },
        _ => usage(),
    }
}
