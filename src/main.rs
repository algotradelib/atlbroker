//! The `atlbroker` command line.

use std::process::ExitCode;

use atlbroker::diag;

const USAGE: &str = "usage: atlbroker <command> [arguments]

commands:
  check SPEC [--json]   read and check a spec; --json prints each diagnostic as one JSON object
  build SPEC [-o OUT]   write the spec's C++ header, by default NAME.hpp beside the spec
  info SPEC             print the spec's environments, demo_needs_real_market_data, count_intervals, demo_bars, login fields,
                        options, market and intervals as one JSON object
  reference [CHAPTER]   print the format reference's index, or one chapter
  guide                 print the agent skill for writing a spec from a broker's document
  --version             print atlbroker's version

SPEC is a TOML file.

build's options for tools such as cmdatl:
  --cmdatl              add cmdatl's connect
  --namespace NS        the header's C++ namespace, the spec's name by default
  --info OUT            also write what info prints, from the same read
  --source-name NAME    the file name diagnostics give";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version") if args.len() == 1 => {
            println!("atlbroker {}", atlbroker::VERSION);
            ExitCode::SUCCESS
        }
        Some(command @ ("check" | "info")) => check(command, &args[1..]),
        Some("build") => build(&args[1..]),
        Some("reference") => reference(&args[1..]),
        Some("guide") if args.len() == 1 => {
            print!("{}", atlbroker::guide::body());
            ExitCode::SUCCESS
        }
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

/// `build SPEC [options]`: exit 0 with the header written, 1 with the spec's diagnostics, 2 on a usage or file error.
fn build(args: &[String]) -> ExitCode {
    let mut options = atlbroker::emit::Options::default();
    let (mut out, mut info, mut source_name) = (None, None, None);
    let mut files = vec![];
    let mut rest = args.iter();
    while let Some(a) = rest.next() {
        let mut value = |name: &str| {
            let v = rest.next().cloned();
            if v.is_none() {
                eprintln!("atlbroker build: `{name}` needs a value");
            }
            v
        };
        match a.as_str() {
            "--cmdatl" => options.cmdatl = true,
            "-o" => match value("-o") {
                Some(v) => out = Some(v),
                None => return usage(),
            },
            "--info" => match value("--info") {
                Some(v) => info = Some(v),
                None => return usage(),
            },
            "--source-name" => match value("--source-name") {
                Some(v) => source_name = Some(v),
                None => return usage(),
            },
            "--namespace" => match value("--namespace") {
                Some(v) if atlbroker::emit::is_namespace(&v) => options.namespace = Some(v),
                Some(v) => {
                    eprintln!(
                        "atlbroker build: `{v}` is not a namespace: lowercase names apart by `::`, no C++ keyword"
                    );
                    return ExitCode::from(2);
                }
                None => return usage(),
            },
            s if s.starts_with('-') && s.len() > 1 => {
                eprintln!("atlbroker build: unknown option `{s}`");
                return usage();
            }
            s => files.push(s),
        }
    }
    let [file] = files[..] else {
        eprintln!("atlbroker build: expected one spec, got {}", files.len());
        return usage();
    };
    let source = match std::fs::read_to_string(file) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("atlbroker build: cannot read {file}: {e}");
            return ExitCode::from(2);
        }
    };
    let shown = source_name.as_deref().unwrap_or(file);
    let spec = match atlbroker::check(&source) {
        Ok(spec) => spec,
        Err(diags) => {
            for d in &diags {
                eprintln!("{}", diag::render(d, shown, &source));
            }
            return ExitCode::from(1);
        }
    };
    let out = out
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(file).with_file_name(format!("{}.hpp", spec.name)));
    let mut written = vec![(out, atlbroker::emit::generate(&spec, &options))];
    if let Some(info) = info {
        written.push((info.into(), format!("{}\n", atlbroker::info::info(&spec))));
    }
    for (path, text) in written {
        if let Err(e) = std::fs::write(&path, text) {
            eprintln!("atlbroker build: cannot write {}: {e}", path.display());
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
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
