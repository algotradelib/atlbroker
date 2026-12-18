//! Diagnostics as users see them: every `tests/ui/NAME.toml` is checked by the `atlbroker` binary, and its stderr and
//! its `--json` output must equal `NAME.stderr` and `NAME.json`. `BLESS=1 cargo test --test ui` writes them instead.
//! A file named after a code shows that code.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;

use atlbroker::diag::Code;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn specs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(root().join("tests/ui"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "toml"))
        .collect();
    out.sort();
    out
}

/// Runs `atlbroker` on `rel`, relative to the package, so messages name it the same on every machine.
fn run(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_atlbroker"))
        .current_dir(root())
        .args(args)
        .output()
        .expect("atlbroker runs");
    (
        out.status.code().expect("atlbroker exits"),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

/// The value of `"key":"..."` on each line.
fn field(json: &str, key: &str) -> Vec<String> {
    let pat = format!("\"{key}\":\"");
    json.lines()
        .map(|line| {
            let start = line.find(&pat).unwrap() + pat.len();
            line[start..start + line[start..].find('"').unwrap()].to_string()
        })
        .collect()
}

/// The numbers after `"key":` in `text`, in order.
fn numbers_after(text: &str, key: &str) -> Vec<usize> {
    let pat = format!("\"{key}\":");
    text.match_indices(&pat)
        .map(|(i, _)| {
            let rest = &text[i + pat.len()..];
            rest[..rest.find(|c: char| !c.is_ascii_digit()).unwrap()]
                .parse()
                .unwrap()
        })
        .collect()
}

/// (line, column) of a byte offset, counted independently of atlbroker.
fn position(source: &str, offset: usize) -> (usize, usize) {
    let before = &source[..offset];
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    (
        before.matches('\n').count() + 1,
        before[line_start..].chars().count() + 1,
    )
}

/// A JSON diagnostic's span is a range of the source, and its lines and columns are those of its bytes.
fn span_agrees(rel: &str, line: &str, source: &str) {
    let lines = numbers_after(line, "line");
    let columns = numbers_after(line, "column");
    let (s, e) = (numbers_after(line, "byte_start")[0], numbers_after(line, "byte_end")[0]);
    assert!(s <= e && e <= source.len(), "{rel}: {line}");
    assert!(
        source.is_char_boundary(s) && source.is_char_boundary(e),
        "{rel}: {line}"
    );
    assert_eq!((lines[0], columns[0]), position(source, s), "{rel}: {line}");
    assert_eq!((lines[1], columns[1]), position(source, e), "{rel}: {line}");
}

#[test]
fn ui() {
    let bless = std::env::var_os("BLESS").is_some_and(|v| v == "1");
    let files = specs();
    assert!(files.len() > 20, "found only {} specs", files.len());
    let mut failures = vec![];
    let mut seen = BTreeSet::new();
    for path in &files {
        let rel = path.strip_prefix(root()).unwrap().to_string_lossy().replace('\\', "/");
        let (status, stdout, stderr) = run(&["check", &rel]);
        let (json_status, json, json_stderr) = run(&["check", &rel, "--json"]);
        assert!(stdout.is_empty(), "{rel}: text mode wrote to stdout");
        assert!(json_stderr.is_empty(), "{rel}: --json wrote to stderr: {json_stderr}");
        assert_eq!(
            (status, json_status),
            (1, 1),
            "{rel}: a ui spec is refused, in both modes"
        );
        let codes = field(&json, "code");
        assert!(!codes.is_empty(), "{rel}: no diagnostic");
        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        if Code::ALL.iter().any(|c| c.as_str() == stem) {
            assert!(codes.contains(&stem), "{rel}: does not show `{stem}`");
        }
        let source = std::fs::read_to_string(path).unwrap();
        for line in json.lines() {
            span_agrees(&rel, line, &source);
        }
        seen.extend(codes);
        for (ext, actual) in [("stderr", &stderr), ("json", &json)] {
            let expected_path = path.with_extension(ext);
            if bless {
                std::fs::write(&expected_path, actual).unwrap();
                continue;
            }
            let expected = std::fs::read_to_string(&expected_path)
                .unwrap_or_default()
                .replace("\r\n", "\n");
            if &expected != actual {
                failures.push(format!(
                    "{rel}: {ext} differs\n--- expected\n{expected}--- actual\n{actual}"
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{}\n(BLESS=1 cargo test --test ui rewrites the expectations)",
        failures.join("\n")
    );
    for code in Code::ALL {
        assert!(seen.contains(code.as_str()), "no ui spec shows `{}`", code.as_str());
    }
}

#[test]
fn every_expectation_has_its_spec() {
    for e in std::fs::read_dir(root().join("tests/ui")).unwrap() {
        let p = e.unwrap().path();
        let ext = p.extension().unwrap().to_string_lossy().to_string();
        assert!(["toml", "stderr", "json"].contains(&ext.as_str()), "{}", p.display());
        assert!(p.with_extension("toml").exists(), "{} has no spec", p.display());
    }
}

#[test]
fn the_reference_lists_every_code_in_order() {
    let doc = std::fs::read_to_string(root().join("docs/reference/diagnostics.md")).unwrap();
    let listed: Vec<&str> = doc
        .lines()
        .filter_map(|l| l.strip_prefix("### `").and_then(|l| l.strip_suffix('`')))
        .collect();
    let codes: Vec<&str> = Code::ALL.iter().map(|c| c.as_str()).collect();
    assert_eq!(
        listed, codes,
        "docs/reference/diagnostics.md and the codes in src/diag.rs differ"
    );
}

#[test]
fn the_sample_checks_and_informs() {
    let sample = "tests/specs/sample.toml";
    assert_eq!(run(&["check", sample]), (0, String::new(), String::new()));
    let (status, info, err) = run(&["info", sample]);
    assert_eq!((status, err.as_str()), (0, ""));
    let info: serde_json::Value = serde_json::from_str(&info).expect("info is JSON");
    assert_eq!(info["options"][1]["default"], 1.5);
}

#[test]
fn usage_errors_exit_2() {
    for args in [
        &[][..],
        &["check"],
        &["check", "a", "b"],
        &["check", "x.toml", "--bad"],
        &["info", "x.toml", "--json"],
    ] {
        assert_eq!(run(args).0, 2, "{args:?}");
    }
    assert_eq!(run(&["check", "tests/no-such-file.toml"]).0, 2);
    assert_eq!(run(&["reference", "no-such-chapter"]).0, 1);
    let (status, text, _) = run(&["reference", "calls"]);
    assert_eq!(status, 0);
    assert!(text.starts_with("# Calls"));
    assert_eq!(run(&["--version"]).1, format!("atlbroker {}\n", atlbroker::VERSION));
}
