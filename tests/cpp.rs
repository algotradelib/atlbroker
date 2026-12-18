//! The C++ tests, against an installed algotradelib: every header generated from `tests/specs/` and its variants
//! compiled with warnings as errors, and the sample's rules run in `tests/generated/test-sample.cpp`.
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
    let mut names = vec![];
    for entry in std::fs::read_dir(&specs).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "toml") {
            names.push(path.file_stem().unwrap().to_string_lossy().into_owned());
        }
    }
    names.sort();
    for name in &names {
        let text = std::fs::read_to_string(specs.join(format!("{name}.toml"))).unwrap();
        generate(&out, name, &text, &[]);
    }
    let sample = std::fs::read_to_string(specs.join("sample.toml")).unwrap();
    let mut variant = edit(&sample, "name = \"sample\"", "name = \"variant\"");
    variant = edit(
        &variant,
        "ord_type = { LMT = \"limit\", MKT = \"market\" }",
        "ord_type = { LMT = \"limit\" }",
    );
    variant = edit(
        &variant,
        "side = { BUY = \"buy\", SELL = \"sell\" }",
        "side = { BUY = \"buy\" }",
    );
    variant = edit(&variant, "sellable = \"whole holding\"\n", "");
    variant = edit(&variant, "sellable = \"sellable\", ", "");
    variant = section(
        &variant,
        "order_history",
        "[order_history]\nincomplete = \"the variant cannot list its history\"\n\n",
    );
    generate(&out, "variant", &variant, &[]);
    let forms = std::fs::read_to_string(specs.join("forms.toml")).unwrap();
    let keyed = edit(
        &forms,
        "[login]\nkey = {}\n",
        "[login]\nkey = {}\nsecret = { secret = true }\n",
    );
    let mut ed = edit(&keyed, "name = \"forms\"", "name = \"edsign\"");
    ed = edit(&ed, "code = \"code\"\n", "code = \"msg [2000]({}:*)\"\n");
    ed = edit(
        &ed,
        "[place]\nmethod = \"POST\"\n",
        "[place]\nmethod = \"POST\"\nbody = \"form\"\n",
    );
    ed = edit(
        &ed,
        "carry = { until = \"last.t\" }\n",
        "before = \"oldest - 1s same day\"\nalways = true\n",
    );
    ed.push_str("\n[signing]\nscheme = \"ed25519\"\nkey = \"{login.secret}\"\n");
    generate(&out, "edsign", &ed, &[]);
    let mut jwt = edit(&keyed, "name = \"forms\"", "name = \"jwt\"");
    jwt = edit(&jwt, "[quote]\n", "[quote]\nsigned = false\n");
    jwt = edit(&jwt, "body = \"empty\"", "body = \"any\"");
    jwt = edit(
        &jwt,
        "carry = { until = \"last.t\" }\n",
        "carry = { until = \"next\" }\nends = \"partial\"\nalways = true\n",
    );
    jwt.push_str("\n[signing]\nscheme = \"jwt-hs512\"\nkey = \"{login.secret}\"\naccess = \"{login.key}\"\n");
    generate(&out, "jwt", &jwt, &[]);
    // Replies checked against the request.
    let mut strict = edit(&forms, "name = \"forms\"", "name = \"strict\"");
    strict = edit(
        &strict,
        "response = { id = \"order_id\" }\n",
        "response = { id = \"order_id\" }\necho = { code = \"code\", qty = \"qty\", price = \"price\", venue = \"venue or absent\" }\n",
    );
    strict = edit(
        &strict,
        "request = { id = \"{order_id}\" }\nok = { status = 204, body = \"empty\" }\n",
        "request = { id = \"{order_id}\", left = \"{quantity}\" }\necho = { id = \"id\" }\n",
    );
    strict = edit(
        &strict,
        "o = \"open unless m=Y\"",
        "o = \"open unsigned optional\", s = \"symbol required\", cur = \"currency\"",
    );
    strict = edit(
        &strict,
        "last = \"price unsigned\"",
        "last = \"price unsigned unless 0\", cur = \"currency\"",
    );
    strict = edit(
        &strict,
        "no_match = \"zero\"\n",
        "no_match = \"zero\"\ncurrencies = [\"USD\", \"KRW\"]\n",
    );
    strict = edit(
        &strict,
        "retry_after = \"headers.Retry-After\"",
        "retry_at = \"headers.X-RateLimit-Reset\"",
    );
    strict = edit(
        &strict,
        "demo = \"https://demo.forms.test\" }",
        "demo = \"https://demo.forms.test\", budget = { per_second = 20, burst = 1, reserve = 0 } }",
    );
    strict = edit(
        &strict,
        "locked = \"quantity\" }\n",
        "locked = \"quantity\" }\nskip = { asset = \"KRW\" }\nunique = \"symbol\"\n",
    );
    strict = edit(
        &strict,
        "qty = \"quantity\", at = \"ordered_at epoch ms\" }\n",
        "qty = \"quantity or filled\", amt = \"amount when ord=00\", done = \"filled\", left = \"remaining\", cx = \"status\", hm = \"time HHmmss\" }\nkeep = { st = \"done\" }\nrows = \"optional\"\nmax_days = 1\nstatus = [{ cx = \"X\", is = \"cancel rejected\" }, { read = \"cx\" }, { compare = \"filled > 0, remaining = 0\", is = \"filled\" }, { compare = \"filled > 0\", is = \"partially filled\" }, { is = \"open\" }]\n",
    );
    strict = edit(&strict, "[values]\n", "[values]\ncx = { C = \"canceled\" }\n");
    strict = edit(
        &strict,
        "carry = { until = \"last.t\" }\n",
        "before = \"oldest - 1ms\"\npage_size = 3\n",
    );
    strict = edit(&strict, "order = \"newest first\"\n", "max_count = 5\n");
    strict = edit(&strict, "paging = \"back\"\n", "paging = \"pages\"\n");
    strict = edit(
        &strict,
        "[paging.back]\n",
        "[paging.pages]\nrequest = { page = { first = \"1\", next = \"+1\" } }\npage_size = 6\n\n[paging.back]\n",
    );
    strict = edit(
        &strict,
        "intervals = [\"1m\", \"1d\"]\n",
        "intervals = [\"1m\", \"1d\"]\nsymbol = { characters = \"A-Z-\", length = [1, 8] }\nlot = \"1\"\nprice_rule = \"us equity\"\n",
    );
    strict = edit(
        &strict,
        "key = {}\n",
        "key = {}\npin = { optional = true, digits = 4 }\n",
    );
    strict = edit(
        &strict,
        "confirm = \"{confirm_high_value?}\" }",
        "confirm = \"{confirm_high_value?}\", pin = \"{login.pin?}\" }",
    );
    strict = edit(
        &strict,
        "unknown = { code = [\"U1\"] }\n",
        "unknown = { code = [\"U1\"] }\ndecimals = { quantity = 0 }\non_tick = true\ntotal = [\"10\", \"100000\"]\nrefuse = { real = [\"market buy\", \"NXT\"] }\n",
    );
    strict = edit(
        &strict,
        "unique = \"symbol\"\n",
        "unique = \"symbol\"\nkeep = { symbol = \"valid\" }\n",
    );
    strict = edit(
        &strict,
        "keep = { symbol = \"valid\" }\n",
        "keep = { symbol = \"valid\", compare = \"quantity > 0\" }\nrequire = { asset = { is = \"text\" } }\nfail = { asset = \"SHRT\" }\n",
    );
    strict = edit(
        &strict,
        "free = [\"sellable\", \"quantity\"], locked = \"quantity\" }",
        "free = [\"sellable required\", \"quantity\"], locked = \"quantity\", avg = \"average_price when unit=KRW\" }",
    );
    strict = edit(
        &strict,
        "keep = { st = \"done\" }\n",
        "keep = { st = \"done\" }\nunique = \"reference\"\nrequire = [{ st = { is = \"text\" } }, { id = \"0\" }]\n",
    );
    strict = edit(
        &strict,
        "status = [{ cx = \"X\"",
        "status = [{ status = \"R\", is = \"rejected\" }, { cx = \"X\"",
    );
    strict = edit(&strict, "code = \"code\"\n", "code = [\"code\", \"err\"]\n");
    strict = edit(
        &strict,
        "opposite = { status = 409, opposing = true }\n",
        "opposite = { status = 409, opposing = true }\nbusy = { status = 200, rc = \"2\", as = \"rate limit\" }\n",
    );
    strict = edit(
        &strict,
        "{ status = 429 }]",
        "{ status = 429 }, { rc = \"2\", wait = 4 }]",
    );
    strict = edit(
        &strict,
        "ok = { status = \"2xx\" }\n",
        "ok = { status = \"2xx\", rc = [\"0\", { is = \"absent\" }] }\n",
    );
    generate(&out, "strict", &strict, &[]);
    // Reads before placing.
    let mut ahead = edit(&forms, "name = \"forms\"", "name = \"ahead\"");
    ahead = edit(
        &ahead,
        "[cancel]\n",
        "[place.before.asset]\nmethod = \"GET\"\npath = \"/assets/{code}\"\nrequest = { code = \"{symbol}\" }\nmissing = \"instrument_not_listed\"\nrequire = { symbol = \"{symbol}\", tradable = true, exchange = [\"NYSE\", \"NASDAQ\"] }\n\n\
         [place.before.position]\nmethod = \"GET\"\nside = \"sell\"\npath = \"/positions/{code}\"\nrequest = { code = \"{symbol}\" }\nmissing = \"no_position\"\nrequire = { side = \"long\", qty = \">= {quantity}\" }\n\n\
         [place.before.clock]\nmethod = \"GET\"\npath = \"/clock\"\nrequest = { markets = \"XNYS\" }\nrequire = { \"clocks[market.mic=XNYS].phase\" = \"core\" }\nas = \"cancelled\"\n\n[cancel]\n",
    );
    ahead = edit(&ahead, "max_pages = 3\n", "max_pages = 3\npage_size = 2\n");
    generate(&out, "ahead", &ahead, &[]);
    // The words the library's types hold, on a KR market.
    let mut words = edit(&forms, "name = \"forms\"", "name = \"words\"");
    words = edit(
        &words,
        "country = \"US\"\nvenue = \"unspecified\"\ncurrency = \"USD\"\n",
        "country = \"KR\"\nvenue = \"COMBINED\"\ncurrency = \"KRW\"\nprice_rule = \"krx\"\ncountries = { USD = \"US\" }\n",
    );
    words = edit(
        &words,
        "vol = \"volume unless 0\" }",
        "vol = \"volume unless 0\", bid = \"bid\", ask = \"ask\", bq = \"bid_quantity\", aq = \"ask_quantity\" }",
    );
    words = edit(
        &words,
        "response.rows = { asset = \"symbol KRW-{}\", free = [\"sellable\", \"quantity\"], locked = \"quantity\" }\n",
        "response.rows = { asset = \"symbol\", free = [\"sellable\", \"quantity\"], avg = \"average_price\", rt = \"return percent\", ctry = \"country\", cur = \"currency\" }\n\
         totals = { KRW = { purchase_value = \"sum.p\", market_value = \"sum.m\", profit_loss = \"sum.l\" }, USD = { purchase_value = \"usd.p\", market_value = \"usd.m\", profit_loss = \"usd.l\" } }\n",
    );
    words = edit(
        &words,
        "{ ticker = \"symbol\", name = \"name\" }",
        "{ ticker = \"symbol\", name = \"name\", en = \"english_name\", isin = \"isin\", mkt = \"segment\", kind = \"security_type\", st = \"listing\" }",
    );
    words = edit(
        &words,
        "ord = \"order_type\", tif = \"time_in_force\", qty = \"quantity\", at = \"ordered_at epoch ms\" }\n",
        "ord = [\"order_type\", \"time_in_force\", \"session\"], qty = \"quantity\", at = \"ordered_at epoch ms\", trig = \"trigger_price\", cx = \"canceled_at epoch ms\", fx = \"filled_at epoch ms\", fee = \"commission\", tax = \"tax\", amt = \"filled_amount\", done = \"filled\", ctry = \"country\" }\n\
         constant = { venue = \"KRX\" }\naverage = 2\n",
    );
    words = edit(
        &words,
        "\"02\" = \"market ioc\" }",
        "\"02\" = \"market ioc\", \"07\" = { read = \"limit day, after hours auction\" } }\nmkt = { STK = \"KOSPI\" }\nkind = { EF = \"etf\" }\nst = { L = \"active\" }",
    );
    generate(&out, "words", &words, &[]);
    let bare = section(
        &edit(&sample, "name = \"sample\"", "name = \"bare\""),
        "buying_power",
        "",
    );
    generate(&out, "bare", &bare, &[]);
    let mut edge = edit(&sample, "name = \"sample\"", "name = \"edge\"");
    edge = edit(
        &edge,
        "last = { \"data.more\" = [\"N\"] }\n",
        "last = { \"data.more\" = [\"N\"] }\nabsent = \"last\"\n",
    );
    edge = edit(&edge, "qty = \"0\" }\n", "qty = \"0\" }\nok = { status = \"2xx\" }\n");
    edge = edit(&edge, "too_late = { status = 200,", "too_late = { status = 409,");
    edge = edit(
        &edge,
        "account = \"{login.account_number}\", from = ",
        "account = \"{login.account_number}\", cursor = \"\", from = ",
    );
    edge = edit(
        &edge,
        "expires_in = \"expires_in\" }",
        "expires_in = \"expires_in\", expires_at = \"expires_at epoch s required\" }",
    );
    generate(&out, "edge", &edge, &[]);
    let omitted = edit(&sample, "name = \"sample\"", "name = \"omitted\"");
    let omitted = edit(
        &omitted,
        "tif = \"{time_in_force}\"",
        "tif = \"{time_in_force}{option.memo?}\"",
    );
    let omitted = edit(
        &omitted,
        "last = { \"headers.cont-yn\" = [\"N\"] }\nabsent = \"last\"\n",
        "last = \"other\"\n",
    );
    generate(&out, "omitted", &omitted, &[]);
    let mut sideless = edit(&sample, "name = \"sample\"", "name = \"sideless\"");
    sideless = edit(&sideless, "side = \"{side}\", ", "");
    sideless = edit(&sideless, "side = { BUY = \"buy\", SELL = \"sell\" }\n", "");
    sideless = edit(
        &sideless,
        "buy = \"TB01\", sell = \"TS01\"",
        "buy = \"TB01{option.memo?}\", sell = \"TS01{option.memo?}\"",
    );
    generate(&out, "sideless", &sideless, &[]);
    generate(
        &out,
        "sample_cmdatl",
        &sample,
        &["--cmdatl", "--namespace", "sample_cmdatl"],
    );
    cmake("generated", &root().join("tests/generated"), &out, &prefix);
}
