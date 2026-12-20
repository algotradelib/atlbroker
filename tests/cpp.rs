//! The C++ tests, against an installed algotradelib: every header generated from `tests/specs/`, its variants and
//! `examples/` compiled with warnings as errors, and the forms run in `tests/generated/test-sample.cpp`.
//!
//! They need CMake, a C++17 compiler, Catch2 3 and an algotradelib installed with its CMake package, whose prefixes
//! `ATLBROKER_TEST_PREFIX` names; without it they pass with a message and run nothing.
//! `ATLBROKER_TEST_SANITIZE=1` builds and runs them a second time with AddressSanitizer and UndefinedBehaviorSanitizer.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The prefixes, or `None` after saying the test is skipped.
fn prefix(test: &str) -> Option<String> {
    match std::env::var("ATLBROKER_TEST_PREFIX") {
        Ok(p) if !p.is_empty() => Some(p),
        _ => {
            // Straight to the terminal: the test harness captures `eprintln!` of a passing test.
            let _ = writeln!(
                std::io::stderr(),
                "\n{test}: skipped, set ATLBROKER_TEST_PREFIX to an algotradelib installation prefix to run it"
            );
            None
        }
    }
}

fn sanitize() -> bool {
    std::env::var("ATLBROKER_TEST_SANITIZE").is_ok_and(|v| v == "1")
}

/// A fresh directory for one test's files.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("cpp").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs a command, its output into `log`; panics with the log's end if it fails.
fn run(command: &mut Command, log: &Path) {
    let out = command
        .output()
        .unwrap_or_else(|e| panic!("cannot run {command:?}: {e}"));
    let mut text = out.stdout;
    text.extend_from_slice(&out.stderr);
    std::fs::write(log, &text).unwrap();
    if !out.status.success() {
        let text = String::from_utf8_lossy(&text);
        let lines: Vec<&str> = text.lines().collect();
        let tail = lines[lines.len().saturating_sub(80)..].join("\n");
        panic!(
            "{command:?} failed ({}); the log is {}:\n{tail}",
            out.status,
            log.display()
        );
    }
}

/// `atlbroker build` of `text`, by way of a copy, as `out/include/<header>.hpp`.
fn generate(out: &Path, header: &str, text: &str, args: &[&str]) {
    let copy = out.join("specs").join(format!("{header}.toml"));
    std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
    std::fs::write(&copy, text).unwrap();
    let target = out.join("include").join(format!("{header}.hpp"));
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    run(
        Command::new(env!("CARGO_BIN_EXE_atlbroker"))
            .arg("build")
            .arg(&copy)
            .arg("-o")
            .arg(&target)
            .args(args),
        &out.join(format!("{header}.log")),
    );
}

/// `text` with `from` replaced by `to`, once.
fn edit(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "no `{from}`");
    text.replacen(from, to, 1)
}

/// `text` with the section `[name]` replaced by `to`.
fn section(text: &str, name: &str, to: &str) -> String {
    let start = text.find(&format!("\n[{name}]\n")).unwrap() + 1;
    let end = text[start + 1..].find("\n[").map_or(text.len(), |i| start + 2 + i);
    format!("{}{to}{}", &text[..start], &text[end..])
}

/// Configures, builds and runs the CMake project in `source` over `out/include`, and again with the sanitizers when
/// `ATLBROKER_TEST_SANITIZE=1`.
fn cmake(name: &str, source: &Path, out: &Path, prefix: &str) {
    let jobs = std::env::var("CMAKE_BUILD_PARALLEL_LEVEL").unwrap_or_else(|_| "4".into());
    let mut builds = vec![false];
    if sanitize() {
        builds.push(true);
    }
    for sanitized in builds {
        let dir = scratch(&format!("{name}-build{}", if sanitized { "-sanitized" } else { "" }));
        // Paths with forward slashes: CMake can read a backslash as an escape.
        let include = out.join("include").display().to_string().replace('\\', "/");
        run(
            Command::new("cmake")
                .arg("-S")
                .arg(source)
                .arg("-B")
                .arg(&dir)
                .arg(format!("-DCMAKE_PREFIX_PATH={}", prefix.replace('\\', "/")))
                .arg("-DCMAKE_BUILD_TYPE=Release")
                .arg(format!("-DATLBROKER_SANITIZE={}", if sanitized { "ON" } else { "OFF" }))
                .arg(format!("-DATLBROKER_OUT={include}")),
            &dir.join("configure.log"),
        );
        run(
            Command::new("cmake")
                .arg("--build")
                .arg(&dir)
                .args(["--config", "Release", "--parallel", &jobs]),
            &dir.join("build.log"),
        );
        run(
            Command::new("ctest")
                .arg("--test-dir")
                .arg(&dir)
                .args(["-C", "Release", "--output-on-failure"]),
            &dir.join("test.log"),
        );
    }
}

#[test]
fn generated_headers() {
    let Some(prefix) = prefix("generated_headers") else {
        return;
    };
    let out = scratch("generated");
    let specs = root().join("tests/specs");
    let read = |name: &str| std::fs::read_to_string(specs.join(format!("{name}.toml"))).unwrap();
    for name in ["sample", "forms", "strict", "words"] {
        generate(&out, name, &read(name), &[]);
    }
    for entry in std::fs::read_dir(root().join("examples")).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        run(
            Command::new(env!("CARGO_BIN_EXE_atlbroker")).arg("check").arg(&path),
            &out.join(format!("{name}-check.log")),
        );
        generate(&out, &name, &std::fs::read_to_string(&path).unwrap(), &[]);
    }
    let sample = read("sample");
    generate(
        &out,
        "sample_cmdatl",
        &sample,
        &["--cmdatl", "--namespace", "sample_cmdatl"],
    );
    // What a placement takes and what a listing reads, a token reply with its own success, and replies that are objects.
    let mut variant = edit(&sample, "name = \"sample\"", "name = \"variant\"");
    for (from, to) in [
        (
            "ord_type = { LMT = \"limit\", MKT = \"market\" }",
            "ord_type = { LMT = \"limit\" }",
        ),
        ("side = { BUY = \"buy\", SELL = \"sell\" }", "side = { BUY = \"buy\" }"),
        ("tif = \"{time_in_force}\"", "tif = \"{time_in_force}{option.memo?}\""),
        ("sellable = \"whole holding\"\n", ""),
        ("sellable = \"sellable\", ", ""),
        (
            "last = { \"headers.cont-yn\" = [\"N\"] }\nabsent = \"last\"\n",
            "last = \"other\"\n",
        ),
        ("[token]\n", "[token]\nok = { error = { is = \"absent\" } }\n"),
        ("[response]\n", "[response]\nobject = true\n"),
    ] {
        variant = edit(&variant, from, to);
    }
    variant = section(
        &variant,
        "order_history",
        "[order_history]\nincomplete = \"the variant cannot list its history\"\n\n",
    );
    generate(&out, "variant", &variant, &[]);
    // A side stated only by a header the request leaves out, and no buying power or calendar.
    let mut sideless = edit(&sample, "name = \"sample\"", "name = \"sideless\"");
    sideless = edit(&sideless, "side = \"{side}\", ", "");
    sideless = edit(&sideless, "side = { BUY = \"buy\", SELL = \"sell\" }\n", "");
    sideless = edit(
        &sideless,
        "buy = \"TB01\", sell = \"TS01\"",
        "buy = \"TB01{option.memo?}\", sell = \"TS01{option.memo?}\"",
    );
    sideless = section(&sideless, "buying_power", "");
    sideless = section(&sideless, "calendar", "");
    generate(&out, "sideless", &sideless, &[]);
    let forms = read("forms");
    let keyed = edit(
        &forms,
        "[login]\nkey = {}\n",
        "[login]\nkey = {}\nsecret = { secret = true }\n",
    );
    let mut ed = edit(&keyed, "name = \"forms\"", "name = \"edsign\"");
    ed = edit(&ed, "unknown = ", "body = \"form\"\nunknown = ");
    ed.push_str("\n[signing]\nscheme = \"ed25519\"\nkey = \"{login.secret}\"\n");
    generate(&out, "edsign", &ed, &[]);
    let mut jwt = edit(&keyed, "name = \"forms\"", "name = \"jwt\"");
    jwt = edit(&jwt, "[quote]\n", "[quote]\nsigned = false\n");
    jwt = edit(&jwt, "body = \"empty\"", "body = \"any\"");
    jwt = edit(&jwt, "later = \"dropped\"", "later = \"fails after\"");
    jwt = edit(
        &jwt,
        "carry = { until = \"last.t\" }\n",
        "carry = { until = \"next\" }\nends = \"partial\"\nalways = true\n",
    );
    jwt.push_str("\n[signing]\nscheme = \"jwt-hs512\"\nkey = \"{login.secret}\"\naccess = \"{login.key}\"\n");
    generate(&out, "jwt", &jwt, &[]);
    // Reads before placing and an instrument's require, a code cut from the message, bars back to the day asked, and short pages.
    let mut ahead = edit(&forms, "name = \"forms\"", "name = \"ahead\"");
    ahead = edit(&ahead, "max_pages = 3\n", "max_pages = 3\npage_size = 2\n");
    ahead = edit(&ahead, "code = \"code\"\n", "code = \"msg [2000]({}:*)\"\n");
    // As KIS: a repeat within a page is not out of order.
    ahead = edit(&ahead, "order = \"newest first\"\n", "");
    ahead = edit(
        &ahead,
        "carry = { until = \"last.t\" }\n",
        "before = \"oldest - 1s same day\"\nalways = true\nends = \"partial\"\n",
    );
    ahead = edit(
        &ahead,
        "[cancel]\n",
        "[place.before.asset]\nmethod = \"GET\"\npath = \"/assets/{code}\"\nrequest = { code = \"{symbol}\" }\nmissing = \"instrument_not_listed\"\nrequire = { symbol = \"{symbol}\", tradable = true, exchange = [\"NYSE\", \"NASDAQ\"] }\n\n\
         [place.before.position]\nmethod = \"GET\"\nside = \"sell\"\npath = \"/positions/{code}\"\nrequest = { code = \"{symbol}\" }\nmissing = \"no_position\"\nrequire = { side = \"long\", qty = \">= {quantity}\" }\n\n\
         [place.before.clock]\nmethod = \"GET\"\npath = \"/clock\"\nrequest = { markets = \"XNYS\" }\nrequire = { \"clocks[market.mic=XNYS].phase\" = \"core\" }\nas = \"cancelled\"\n\n[cancel]\n",
    );
    ahead = section(
        &ahead,
        "instrument",
        "[instrument]\nmethod = \"GET\"\npath = \"/assets/{code}\"\nrequest = { code = \"{symbol}\" }\nresponse = { symbol = \"symbol\", name = \"name\" }\nrequire = { symbol = \"{symbol}\", tradable = true, exchange = [\"NYSE\", \"NASDAQ\"] }\n\n",
    );
    generate(&out, "ahead", &ahead, &[]);
    cmake("generated", &root().join("tests/generated"), &out, &prefix);
}
