//! A spec gives the same header as `api.toml` and as `[api]` in cmdatl's `broker.toml`.

use std::path::Path;
use std::process::Command;

fn build(spec: &Path) -> Vec<u8> {
    let out = spec.with_extension("hpp");
    let status = Command::new(env!("CARGO_BIN_EXE_atlbroker"))
        .arg("build")
        .arg(spec)
        .arg("-o")
        .arg(&out)
        .status()
        .unwrap();
    assert!(status.success(), "atlbroker build {} failed", spec.display());
    std::fs::read(out).unwrap()
}

#[test]
fn api_toml_and_broker_toml_give_the_same_header() {
    let source =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/specs/sample.toml")).unwrap();
    let mut broker = String::from("adapter = \"cmdatl's own key\"\n\n[api]\n");
    for line in source.lines() {
        match line.strip_prefix('[') {
            Some(rest) => broker.push_str(&format!("[api.{rest}\n")),
            None => broker.push_str(&format!("{line}\n")),
        }
    }
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("header");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("a")).unwrap();
    std::fs::create_dir_all(dir.join("b")).unwrap();
    std::fs::write(dir.join("a/api.toml"), &source).unwrap();
    std::fs::write(dir.join("b/broker.toml"), &broker).unwrap();
    assert_eq!(build(&dir.join("a/api.toml")), build(&dir.join("b/broker.toml")));
}
